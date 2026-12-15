use base64::Engine;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::{riot_client, save_accounts, write_launch_log, LaunchTarget, APP_STATE};

pub struct RiotLockfile {
    pub port: String,
    pub password: String,
    pub protocol: String,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn valorant_tier_to_name(tier: i32) -> &'static str {
    match tier {
        3..=5 => "Iron",
        6..=8 => "Bronze",
        9..=11 => "Silver",
        12..=14 => "Gold",
        15..=17 => "Platinum",
        18..=20 => "Diamond",
        21..=23 => "Ascendant",
        24..=26 => "Immortal",
        27 => "Radiant",
        _ => "Unranked",
    }
}

fn format_valorant_tier(tier: i32) -> String {
    if !(3..=27).contains(&tier) {
        return "Unranked".to_string();
    }
    if tier == 27 {
        return "Radiant".to_string();
    }
    let division = ((tier - 3) % 3) + 1;
    format!("{} {}", valorant_tier_to_name(tier), division)
}

pub fn read_riot_lockfile() -> Option<RiotLockfile> {
    let local_app_data = std::env::var("LOCALAPPDATA").ok()?;
    let lockfile_path = format!("{}\\Riot Games\\Riot Client\\Config\\lockfile", local_app_data);
    let content = std::fs::read_to_string(&lockfile_path).ok()?;
    let parts: Vec<&str> = content.trim().split(':').collect();
    if parts.len() < 5 {
        return None;
    }
    Some(RiotLockfile {
        port: parts[2].to_string(),
        password: parts[3].to_string(),
        protocol: parts[4].to_string(),
    })
}

fn map_region_to_valorant_shard(region: &str) -> &'static str {
    match region.trim().to_lowercase().as_str() {
        "eu" | "euw" | "euw1" | "eun" | "eun1" | "eune" | "tr" | "tr1" | "ru" | "mena" => "eu",
        "ap" | "oce" | "oc" | "oc1" | "sea" | "sg" | "sg2" | "hk" | "tw" | "tw2" | "jp"
        | "jp1" | "ph" | "th" | "vn" => "ap",
        "kr" => "kr",
        "pbe" => "pbe",
        _ => "na",
    }
}

fn read_valorant_log_info() -> (Option<String>, Option<String>) {
    let Ok(local_app_data) = std::env::var("LOCALAPPDATA") else {
        return (None, None);
    };
    let log_path = format!("{}\\VALORANT\\Saved\\Logs\\ShooterGame.log", local_app_data);
    let Ok(content) = std::fs::read_to_string(&log_path) else {
        return (None, None);
    };

    let mut version = None;
    let mut shard = None;

    for line in content.lines().take(250) {
        if version.is_none() {
            if let Some(idx) = line.find("CI server version:") {
                let rest = line[idx + "CI server version:".len()..].trim();
                if let Some(tok) = rest.split_whitespace().next() {
                    if !tok.is_empty() {
                        version = Some(tok.to_string());
                    }
                }
            }
        }
        if shard.is_none() {
            if let Some(idx) = line.find("https://pd.") {
                let rest = &line[idx + "https://pd.".len()..];
                if let Some(end) = rest.find(".a.pvp.net") {
                    let s = &rest[..end];
                    if matches!(s, "na" | "eu" | "ap" | "kr" | "pbe") {
                        shard = Some(s.to_string());
                    }
                }
            }
        }
        if version.is_some() && shard.is_some() {
            break;
        }
    }
    (version, shard)
}

async fn get_valorant_client_version(client: &reqwest::Client, log_version: Option<String>) -> String {
    if let Some(v) = log_version {
        return v;
    }
    if let Ok(resp) = client.get("https://valorant-api.com/v1/version").send().await {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                if let Some(v) = json
                    .get("data")
                    .and_then(|d| d.get("riotClientVersion"))
                    .and_then(|v| v.as_str())
                {
                    return v.to_string();
                }
            }
        }
    }
    "release-09.11-shipping-10-3032993".to_string()
}

async fn detect_valorant_shard(
    client: &reqwest::Client,
    base_url: &str,
    basic_auth: &str,
    log_shard: Option<String>,
) -> String {
    if let Ok(resp) = client
        .get(format!("{}/product-session/v1/external-sessions", base_url))
        .header("Authorization", basic_auth)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(text) = resp.text().await {
                if let Some(idx) = text.find("-ares-deployment=") {
                    let region: String = text[idx + "-ares-deployment=".len()..]
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                        .collect();
                    if !region.is_empty() {
                        return map_region_to_valorant_shard(&region).to_string();
                    }
                }
            }
        }
    }

    if let Ok(resp) = client
        .get(format!("{}/riotclient/region-locale", base_url))
        .header("Authorization", basic_auth)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                if let Some(region) = json.get("region").and_then(|v| v.as_str()) {
                    if !region.is_empty() {
                        return map_region_to_valorant_shard(region).to_string();
                    }
                }
            }
        }
    }

    log_shard.unwrap_or_else(|| "na".to_string())
}

pub async fn fetch_valorant_rank_via_local_api() -> Result<(i32, String), String> {
    let lockfile = read_riot_lockfile()
        .ok_or_else(|| "Riot Client lockfile not found (client not running)".to_string())?;

    let base_url = format!("{}://127.0.0.1:{}", lockfile.protocol, lockfile.port);
    let credentials =
        base64::engine::general_purpose::STANDARD.encode(format!("riot:{}", lockfile.password));
    let basic_auth = format!("Basic {}", credentials);

    let local_client = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

    let ent_resp = local_client
        .get(format!("{}/entitlements/v1/token", base_url))
        .header("Authorization", &basic_auth)
        .send()
        .await
        .map_err(|e| format!("Local entitlements request failed: {}", e))?;

    if !ent_resp.status().is_success() {
        return Err(format!("Local entitlements not ready: {}", ent_resp.status()));
    }

    let ent_json: serde_json::Value = ent_resp
        .json()
        .await
        .map_err(|e| format!("Invalid entitlements JSON: {}", e))?;

    let access_token = ent_json["accessToken"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "No accessToken in local session yet".to_string())?;
    let entitlements_jwt = ent_json["token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "No entitlements token in local session yet".to_string())?;
    let puuid = ent_json["subject"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "No subject (PUUID) in local session yet".to_string())?;

    let (log_version, log_shard) = read_valorant_log_info();
    let shard = detect_valorant_shard(&local_client, &base_url, &basic_auth, log_shard).await;
    let client_version = get_valorant_client_version(&local_client, log_version).await;

    let platform_json = r#"{"platformType":"PC","platformOS":"Windows","platformOSVersion":"10.0.19045.1.256.64bit","platformChipset":"Unknown"}"#;
    let platform_b64 = base64::engine::general_purpose::STANDARD.encode(platform_json.as_bytes());

    let mmr_url = format!("https://pd.{}.a.pvp.net/mmr/v1/players/{}", shard, puuid);
    let mmr_resp = local_client
        .get(&mmr_url)
        .header("Authorization", format!("Bearer {}", access_token))
        .header("X-Riot-Entitlements-JWT", entitlements_jwt)
        .header("X-Riot-ClientPlatform", &platform_b64)
        .header("X-Riot-ClientVersion", &client_version)
        .send()
        .await
        .map_err(|e| format!("Valorant MMR request failed: {}", e))?;

    if !mmr_resp.status().is_success() {
        return Err(format!("Valorant MMR API error ({}): {}", shard, mmr_resp.status()));
    }

    let mmr_json: serde_json::Value = mmr_resp
        .json()
        .await
        .map_err(|e| format!("Invalid MMR JSON: {}", e))?;

    let latest_update = mmr_json.get("LatestCompetitiveUpdate");
    let latest_season_id = latest_update
        .and_then(|u| u.get("SeasonID"))
        .and_then(|v| v.as_str());
    let latest_tier = latest_update
        .and_then(|u| u.get("TierAfterUpdate"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0) as i32;

    if let Some(seasonal_map) = mmr_json
        .get("QueueSkills")
        .and_then(|q| q.get("competitive"))
        .and_then(|c| c.get("SeasonalInfoBySeasonID"))
        .and_then(|m| m.as_object())
    {
        if let Some(season_id) = latest_season_id {
            if let Some(season_info) = seasonal_map.get(season_id) {
                let tier = season_info
                    .get("CompetitiveTier")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(latest_tier as i64) as i32;
                if tier >= 3 {
                    return Ok((tier, format_valorant_tier(tier)));
                }
            }
        }

        if latest_tier >= 3 {
            return Ok((latest_tier, format_valorant_tier(latest_tier)));
        }

        if let Some(max_tier) = seasonal_map
            .values()
            .filter_map(|s| s.get("CompetitiveTier").and_then(|v| v.as_i64()))
            .rfind(|t| *t >= 3)
        {
            let t = max_tier as i32;
            return Ok((t, format_valorant_tier(t)));
        }
    }

    if latest_tier >= 3 {
        return Ok((latest_tier, format_valorant_tier(latest_tier)));
    }

    Ok((0, "Unranked".to_string()))
}

fn find_running_league_dir() -> Option<PathBuf> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        let mut found_dir: Option<PathBuf> = None;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
                if exe_name == "leagueclient.exe" || exe_name == "leagueclientux.exe" {
                    if let Ok(proc_handle) =
                        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ProcessID)
                    {
                        if !proc_handle.0.is_null() {
                            let mut buf: Vec<u16> = vec![0; 4096];
                            let mut size = buf.len() as u32;
                            if QueryFullProcessImageNameW(
                                proc_handle,
                                PROCESS_NAME_FORMAT(0),
                                PWSTR(buf.as_mut_ptr()),
                                &mut size,
                            )
                            .is_ok()
                                && size > 0
                            {
                                let path_str = OsString::from_wide(&buf[..size as usize])
                                    .to_string_lossy()
                                    .into_owned();
                                if let Some(parent) = std::path::Path::new(&path_str).parent() {
                                    found_dir = Some(parent.to_path_buf());
                                }
                            }
                            let _ = CloseHandle(proc_handle);
                        }
                    }
                    if found_dir.is_some() {
                        break;
                    }
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        found_dir
    }
}

fn find_league_dir_from_metadata() -> Option<PathBuf> {
    let yaml_path = r"C:\ProgramData\Riot Games\Metadata\league_of_legends.live\league_of_legends.live.product_settings.yaml";
    let content = std::fs::read_to_string(yaml_path).ok()?;
    for line in content.lines() {
        if let Some(rest) = line.trim().strip_prefix("product_install_full_path:") {
            let cleaned = rest.trim().trim_matches('"').trim_matches('\'').replace('/', "\\");
            if !cleaned.is_empty() {
                let p = PathBuf::from(cleaned);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn read_lcu_lockfile() -> Option<RiotLockfile> {
    let mut candidate_dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = find_running_league_dir() {
        candidate_dirs.push(d);
    }
    if let Some(d) = find_league_dir_from_metadata() {
        candidate_dirs.push(d);
    }
    candidate_dirs.push(PathBuf::from(r"C:\Riot Games\League of Legends"));
    candidate_dirs.push(PathBuf::from(r"D:\Riot Games\League of Legends"));

    for dir in candidate_dirs {
        let lockfile_path = dir.join("lockfile");
        if lockfile_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&lockfile_path) {
                let parts: Vec<&str> = content.trim().split(':').collect();
                if parts.len() >= 5 {
                    return Some(RiotLockfile {
                        port: parts[2].to_string(),
                        password: parts[3].to_string(),
                        protocol: parts[4].to_string(),
                    });
                }
            }
        }
    }
    None
}

fn format_lol_queue_entry(entry: &serde_json::Value) -> Option<String> {
    let raw_tier = entry.get("tier").and_then(|v| v.as_str()).unwrap_or("").trim();
    if raw_tier.is_empty()
        || raw_tier.eq_ignore_ascii_case("NONE")
        || raw_tier.eq_ignore_ascii_case("UNRANKED")
    {
        return None;
    }

    let mut chars = raw_tier.chars();
    let first = chars.next()?;
    let tier_title = format!("{}{}", first.to_uppercase(), chars.as_str().to_lowercase());
    let lp = entry.get("leaguePoints").and_then(|v| v.as_i64()).unwrap_or(0);

    if matches!(
        raw_tier.to_uppercase().as_str(),
        "MASTER" | "GRANDMASTER" | "CHALLENGER"
    ) {
        return Some(format!("{} ({} LP)", tier_title, lp));
    }

    let division = entry.get("division").and_then(|v| v.as_str()).unwrap_or("").trim();
    if division.is_empty() || division.eq_ignore_ascii_case("NA") {
        Some(format!("{} ({} LP)", tier_title, lp))
    } else {
        Some(format!("{} {} ({} LP)", tier_title, division, lp))
    }
}

pub async fn fetch_lol_rank_via_local_api() -> Result<String, String> {
    let lockfile = read_lcu_lockfile()
        .ok_or_else(|| "League Client lockfile not found (League Client not running)".to_string())?;

    let base_url = format!("{}://127.0.0.1:{}", lockfile.protocol, lockfile.port);
    let credentials =
        base64::engine::general_purpose::STANDARD.encode(format!("riot:{}", lockfile.password));
    let basic_auth = format!("Basic {}", credentials);

    let local_client = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| format!("Failed to build LCU client: {}", e))?;

    let resp = local_client
        .get(format!("{}/lol-ranked/v1/current-ranked-stats", base_url))
        .header("Authorization", &basic_auth)
        .send()
        .await
        .map_err(|e| format!("LCU ranked stats request failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("LCU ranked stats not ready: {}", resp.status()));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid LCU ranked JSON: {}", e))?;

    if let Some(queue_map) = json.get("queueMap") {
        for queue in ["RANKED_SOLO_5x5", "RANKED_FLEX_SR"] {
            if let Some(entry) = queue_map.get(queue) {
                if let Some(formatted) = format_lol_queue_entry(entry) {
                    return Ok(formatted);
                }
            }
        }
    }

    if let Some(highest) = json.get("highestRankedEntry") {
        if let Some(formatted) = format_lol_queue_entry(highest) {
            return Ok(formatted);
        }
    }

    Ok("Unranked".to_string())
}

pub async fn is_riot_client_authenticated() -> bool {
    let Some(lockfile) = read_riot_lockfile() else {
        return false;
    };
    let base_url = format!("{}://127.0.0.1:{}", lockfile.protocol, lockfile.port);
    let credentials =
        base64::engine::general_purpose::STANDARD.encode(format!("riot:{}", lockfile.password));
    let Ok(client) = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(3))
        .build()
    else {
        return false;
    };
    let Ok(resp) = client
        .get(format!("{}/entitlements/v1/token", base_url))
        .header("Authorization", format!("Basic {}", credentials))
        .send()
        .await
    else {
        return false;
    };
    if !resp.status().is_success() {
        return false;
    }
    resp.json::<serde_json::Value>()
        .await
        .ok()
        .and_then(|j| j["accessToken"].as_str().map(|s| !s.is_empty()))
        .unwrap_or(false)
}

/// Triggers game launch via Riot Client's local product-launcher API (falling back to CLI).
async fn request_local_product_launch(target: LaunchTarget, app: &AppHandle) -> Result<(), String> {
    let (product_id, custom_args): (&str, Option<Vec<&str>>) = match target {
        LaunchTarget::RiotClient => return Ok(()),
        LaunchTarget::Valorant => ("valorant", None),
        LaunchTarget::LeagueOfLegends => ("league_of_legends", None),
        LaunchTarget::TeamfightTactics => ("league_of_legends", Some(vec!["--launch-mode=tft"])),
    };

    if let Some(lockfile) = read_riot_lockfile() {
        let base_url = format!("{}://127.0.0.1:{}", lockfile.protocol, lockfile.port);
        let credentials =
            base64::engine::general_purpose::STANDARD.encode(format!("riot:{}", lockfile.password));
        let auth_header = format!("Basic {}", credentials);

        if let Ok(client) = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(5))
            .build()
        {
            let elig_url = format!(
                "{}/product-launcher/v1/products/{}/patchlines/live/eligibility",
                base_url, product_id
            );
            let eligible = match client
                .get(&elig_url)
                .header("Authorization", &auth_header)
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    resp.json::<bool>().await.unwrap_or(false)
                }
                _ => false,
            };

            if !eligible {
                return Err(format!("Product {} not eligible for launch yet", product_id));
            }

            let ctx_url = format!("{}/rnet-lifecycle/v1/product-context", base_url);
            let _ = client
                .put(&ctx_url)
                .header("Authorization", &auth_header)
                .json(&serde_json::json!({
                    "productId": product_id,
                    "patchlineId": "live",
                    "willAutoLaunch": true
                }))
                .send()
                .await;

            let launch_url = format!(
                "{}/product-launcher/v1/products/{}/patchlines/live",
                base_url, product_id
            );
            let body = match custom_args {
                Some(args) => serde_json::json!({ "customLaunchArgs": args }),
                None => serde_json::json!({}),
            };
            match client
                .post(&launch_url)
                .header("Authorization", &auth_header)
                .json(&body)
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    let resp_text = resp.text().await.unwrap_or_default();
                    write_launch_log(&format!(
                        "Local product-launcher launched {:?} ({})",
                        target,
                        resp_text.trim()
                    ));
                    return Ok(());
                }
                Ok(resp) => {
                    let status = resp.status();
                    let err_body = resp.text().await.unwrap_or_default();
                    write_launch_log(&format!(
                        "Local product-launcher returned {} for {:?}: {}",
                        status,
                        target,
                        err_body.trim()
                    ));
                }
                Err(e) => {
                    write_launch_log(&format!(
                        "Local product-launcher request error for {:?}: {}",
                        target, e
                    ));
                }
            }
        }
    }

    riot_client::launch_game_via_riot_client(target, app)?;
    write_launch_log(&format!("Fallback CLI triggered game launch for {:?}", target));
    Ok(())
}

/// Ensures the selected game launches after Riot Client finishes authenticating,
/// in case Riot Client landed on its launcher hub instead of auto-starting the game.
pub fn spawn_post_login_game_launch(account_id: u32, target: LaunchTarget, app: AppHandle) {
    if target == LaunchTarget::RiotClient {
        return;
    }

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let mut launch_requests = 0u32;

        for _attempt in 1..=45 {
            let still_active = APP_STATE
                .accounts
                .lock()
                .ok()
                .and_then(|accs| accs.iter().find(|a| a.id == account_id).map(|a| a.active))
                .unwrap_or(false);
            if !still_active {
                return;
            }

            if riot_client::is_game_process_running(target) {
                write_launch_log(&format!(
                    "Game process running for {:?}; post-login launcher complete",
                    target
                ));
                return;
            }

            if is_riot_client_authenticated().await {
                if launch_requests == 0 {
                    tokio::time::sleep(Duration::from_millis(2000)).await;
                    if riot_client::is_game_process_running(target) {
                        return;
                    }
                }

                match request_local_product_launch(target, &app).await {
                    Ok(()) => {
                        launch_requests += 1;
                        if launch_requests >= 3 {
                            return;
                        }
                        tokio::time::sleep(Duration::from_secs(4)).await;
                        continue;
                    }
                    Err(e) => {
                        write_launch_log(&format!(
                            "Waiting to launch {:?}: {}",
                            target, e
                        ));
                    }
                }
            }

            tokio::time::sleep(Duration::from_millis(1500)).await;
        }
    });
}

pub fn spawn_post_login_rank_fetch(account_id: u32, app: AppHandle) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(4)).await;

        let mut val_done = false;
        let mut lol_done = false;

        for attempt in 1..=45 {
            if val_done && lol_done {
                return;
            }

            let still_active = APP_STATE
                .accounts
                .lock()
                .ok()
                .and_then(|accs| accs.iter().find(|a| a.id == account_id).map(|a| a.active))
                .unwrap_or(false);
            if !still_active {
                write_launch_log(&format!(
                    "Post-login rank poll stopped: account {} is no longer active",
                    account_id
                ));
                return;
            }

            let mut changed = false;

            if !val_done {
                match fetch_valorant_rank_via_local_api().await {
                    Ok((tier, rank)) => {
                        write_launch_log(&format!(
                            "Local API fetched Valorant rank for account {} on attempt {}: {} (tier {})",
                            account_id, attempt, rank, tier
                        ));
                        let now_ts = unix_now();
                        if let Ok(mut accounts) = APP_STATE.accounts.lock() {
                            if let Some(acc) = accounts.iter_mut().find(|a| a.id == account_id) {
                                acc.valorant_rank = Some(rank);
                                acc.valorant_tier = Some(tier);
                                acc.rank_updated_at = Some(now_ts);
                            }
                            let _ = save_accounts(&accounts, &app);
                        }
                        val_done = true;
                        changed = true;
                    }
                    Err(e) if attempt % 5 == 0 => {
                        write_launch_log(&format!(
                            "Post-login Valorant poll attempt {} for account {}: {}",
                            attempt, account_id, e
                        ));
                    }
                    Err(_) => {}
                }
            }

            if !lol_done {
                if let Ok(lol_rank) = fetch_lol_rank_via_local_api().await {
                    write_launch_log(&format!(
                        "LCU Local API fetched LoL rank for account {} on attempt {}: {}",
                        account_id, attempt, lol_rank
                    ));
                    let now_ts = unix_now();
                    if let Ok(mut accounts) = APP_STATE.accounts.lock() {
                        if let Some(acc) = accounts.iter_mut().find(|a| a.id == account_id) {
                            acc.lol_rank = Some(lol_rank);
                            acc.rank_updated_at = Some(now_ts);
                        }
                        let _ = save_accounts(&accounts, &app);
                    }
                    lol_done = true;
                    changed = true;
                }
            }

            if changed {
                let _ = app.emit("ranks_updated", serde_json::json!({ "accountId": account_id }));
            }

            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

pub async fn refresh_active_local_ranks(app: &AppHandle, only_if_missing: bool) {
    let active_info = APP_STATE.accounts.lock().ok().and_then(|accs| {
        accs.iter()
            .find(|a| a.active)
            .map(|a| (a.id, a.valorant_rank.is_some(), a.lol_rank.is_some(), a.rank_updated_at))
    });

    let Some((id, has_val, has_lol, last_updated)) = active_info else {
        return;
    };

    let now_ts = unix_now();
    let is_stale = last_updated.is_none_or(|t| now_ts.saturating_sub(t) > 120);

    let need_val = !only_if_missing || !has_val || is_stale;
    let need_lol = (!only_if_missing || !has_lol || is_stale) && read_lcu_lockfile().is_some();

    if !need_val && !need_lol {
        return;
    }

    let local_val = if need_val {
        fetch_valorant_rank_via_local_api().await.ok()
    } else {
        None
    };

    let local_lol = if need_lol {
        fetch_lol_rank_via_local_api().await.ok()
    } else {
        None
    };

    if local_val.is_some() || local_lol.is_some() {
        if let Ok(mut accounts) = APP_STATE.accounts.lock() {
            if let Some(acc) = accounts.iter_mut().find(|a| a.id == id) {
                if let Some((tier, ref rank)) = local_val {
                    acc.valorant_rank = Some(rank.clone());
                    acc.valorant_tier = Some(tier);
                }
                if let Some(ref lol_rank) = local_lol {
                    acc.lol_rank = Some(lol_rank.clone());
                }
                acc.rank_updated_at = Some(now_ts);
            }
            let _ = save_accounts(&accounts, app);
        }
        let _ = app.emit("ranks_updated", serde_json::json!({ "accountId": id }));
    }
}
