use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;
use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ,
    REG_SZ, RRF_RT_REG_SZ,
};

use crate::LaunchTarget;

const RIOT_CLIENT_EXE: &str = "RiotClientServices.exe";

pub fn get_launch_target_name(target: LaunchTarget) -> &'static str {
    match target {
        LaunchTarget::RiotClient => "Riot Client",
        LaunchTarget::Valorant => "Valorant",
        LaunchTarget::LeagueOfLegends => "League of Legends",
        LaunchTarget::TeamfightTactics => "Teamfight Tactics",
    }
}

pub fn get_launch_args(target: LaunchTarget) -> &'static str {
    match target {
        LaunchTarget::RiotClient => "",
        LaunchTarget::Valorant => "--launch-product=valorant --launch-patchline=live",
        LaunchTarget::LeagueOfLegends => "--launch-product=league_of_legends --launch-patchline=live",
        LaunchTarget::TeamfightTactics => {
            "--launch-product=league_of_legends --launch-patchline=live --launch-mode=tft"
        }
    }
}

fn push_riot_candidates(paths: &mut Vec<String>, root: &str) {
    let base = root.trim_end_matches('\\');
    paths.push(format!("{}\\Riot Games\\Riot Client\\{}", base, RIOT_CLIENT_EXE));
    paths.push(format!("{}\\Riot Client\\{}", base, RIOT_CLIENT_EXE));
    paths.push(format!("{}\\Riot Games\\League of Legends\\{}", base, RIOT_CLIENT_EXE));
    paths.push(format!(
        "{}\\Riot Games\\League of Legends\\Riot Client\\{}",
        base, RIOT_CLIENT_EXE
    ));
    paths.push(format!("{}\\Riot Games\\VALORANT\\{}", base, RIOT_CLIENT_EXE));
}

fn get_riot_client_from_manifest() -> Option<String> {
    let manifest_path = r"C:\ProgramData\Riot Games\RiotClientInstalls.json";
    let content = std::fs::read_to_string(manifest_path).ok()?;
    let json = serde_json::from_str::<serde_json::Value>(&content).ok()?;
    for key in ["rc_live", "rc_default"] {
        if let Some(raw) = json.get(key).and_then(|v| v.as_str()) {
            let normalized = raw.replace('/', "\\");
            let candidate = if normalized.ends_with(RIOT_CLIENT_EXE) {
                normalized
            } else {
                format!("{}\\{}", normalized.trim_end_matches('\\'), RIOT_CLIENT_EXE)
            };
            if Path::new(&candidate).exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn get_riot_client_from_registry() -> Option<String> {
    let hkeys = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE];
    let subkeys = [
        "Software\\Riot Games\\Riot Client\0",
        "Software\\WOW6432Node\\Riot Games\\Riot Client\0",
    ];
    let value_name = "InstallPath\0";

    for hkey in hkeys {
        for subkey in subkeys {
            unsafe {
                let mut hkey_handle = HKEY::default();
                let open_res = RegOpenKeyExW(
                    hkey,
                    PCWSTR(subkey.as_ptr() as *const u16),
                    Some(0),
                    KEY_READ,
                    &mut hkey_handle,
                );
                if open_res.is_ok() {
                    let mut buffer: Vec<u16> = vec![0; 1024];
                    let mut buffer_size = (buffer.len() * 2) as u32;
                    let mut value_type = REG_SZ;
                    let get_res = RegGetValueW(
                        hkey_handle,
                        None,
                        PCWSTR(value_name.as_ptr() as *const u16),
                        RRF_RT_REG_SZ,
                        Some(&mut value_type),
                        Some(buffer.as_mut_ptr() as *mut _),
                        Some(&mut buffer_size),
                    );
                    let _ = RegCloseKey(hkey_handle);

                    if get_res.is_ok() {
                        let path_str = String::from_utf16_lossy(&buffer[..(buffer_size as usize / 2)]);
                        let trimmed = path_str.trim_end_matches('\0').trim_end_matches('\\');
                        if !trimmed.is_empty() {
                            let client_path = format!("{}\\{}", trimmed, RIOT_CLIENT_EXE);
                            if Path::new(&client_path).exists() {
                                return Some(client_path);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn find_riot_client_deep() -> Option<String> {
    let roots = [
        std::env::var("PROGRAMFILES").ok(),
        std::env::var("PROGRAMFILES(X86)").ok(),
        std::env::var("LOCALAPPDATA").ok(),
    ];

    for root in roots.into_iter().flatten() {
        let root_path = PathBuf::from(root);
        let riot_games = root_path.join("Riot Games");
        if let Ok(entries) = std::fs::read_dir(&riot_games) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let exe = path.join(RIOT_CLIENT_EXE);
                    if exe.exists() {
                        return Some(exe.to_string_lossy().into_owned());
                    }
                    if let Ok(sub_entries) = std::fs::read_dir(&path) {
                        for sub in sub_entries.flatten() {
                            let sub_path = sub.path();
                            if sub_path.is_dir() {
                                let sub_exe = sub_path.join(RIOT_CLIENT_EXE);
                                if sub_exe.exists() {
                                    return Some(sub_exe.to_string_lossy().into_owned());
                                }
                            }
                        }
                    }
                }
            }
        }

        let direct_exe = root_path.join("Riot Client").join(RIOT_CLIENT_EXE);
        if direct_exe.exists() {
            return Some(direct_exe.to_string_lossy().into_owned());
        }
    }
    None
}

fn find_steam_riot_client() -> Option<String> {
    let steam_roots = [
        std::env::var("PROGRAMFILES(X86)").ok().map(|p| format!("{}\\Steam", p)),
        std::env::var("PROGRAMFILES").ok().map(|p| format!("{}\\Steam", p)),
    ];

    for steam_root in steam_roots.into_iter().flatten() {
        let root_path = PathBuf::from(&steam_root);
        let mut steamapps_dirs = vec![root_path.join("steamapps").join("common")];

        let vdf_path = root_path.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = std::fs::read_to_string(vdf_path) {
            for line in content.lines() {
                if line.contains("path") && line.contains('\\') {
                    if let Some(start) = line.find('"') {
                        if let Some(end) = line[start + 1..].find('"') {
                            let lib_path = line[start + 1..start + 1 + end].replace("\\\\", "\\");
                            steamapps_dirs.push(PathBuf::from(lib_path).join("steamapps").join("common"));
                        }
                    }
                }
            }
        }

        for common in steamapps_dirs {
            if !common.exists() {
                continue;
            }
            for game in ["Riot Games", "League of Legends", "VALORANT", "Riot Client"] {
                let game_path = common.join(game);
                let direct = game_path.join(RIOT_CLIENT_EXE);
                if direct.exists() {
                    return Some(direct.to_string_lossy().into_owned());
                }
                if let Ok(entries) = std::fs::read_dir(&game_path) {
                    for entry in entries.flatten() {
                        let sub = entry.path().join(RIOT_CLIENT_EXE);
                        if sub.exists() {
                            return Some(sub.to_string_lossy().into_owned());
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn get_riot_client_path(app: Option<&AppHandle>) -> Option<String> {
    if let Some(app_handle) = app {
        if let Ok(store) = app_handle.store("settings.json") {
            if let Some(custom_path) = store
                .get("custom_riot_client_path")
                .and_then(|v| serde_json::from_value::<String>(v).ok())
            {
                if Path::new(&custom_path).exists() {
                    return Some(custom_path);
                }
            }
        }
    }

    if let Some(manifest_path) = get_riot_client_from_manifest() {
        return Some(manifest_path);
    }

    let mut paths = Vec::new();
    if let Some(reg_path) = get_riot_client_from_registry() {
        paths.push(reg_path);
    }

    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        paths.push(format!("{}\\Riot Client\\{}", local, RIOT_CLIENT_EXE));
        paths.push(format!("{}\\Riot Games\\Riot Client\\{}", local, RIOT_CLIENT_EXE));
        let roaming = local.replace("Local", "Roaming");
        paths.push(format!("{}\\Riot Client\\{}", roaming, RIOT_CLIENT_EXE));
        paths.push(format!("{}\\Riot Games\\Riot Client\\{}", roaming, RIOT_CLIENT_EXE));
    }

    for env_key in ["PROGRAMFILES", "PROGRAMFILES(X86)"] {
        if let Ok(base) = std::env::var(env_key) {
            push_riot_candidates(&mut paths, &base);
        }
    }

    for drive in 'C'..='Z' {
        let base = format!("{}:\\", drive);
        if !Path::new(&base).exists() {
            continue;
        }
        push_riot_candidates(&mut paths, &base);
        if let Ok(users) = std::fs::read_dir(format!("{}Users", base)) {
            for user in users.flatten() {
                let u = user.path();
                for sub in [
                    "AppData\\Local\\Riot Client",
                    "AppData\\Local\\Riot Games\\Riot Client",
                    "AppData\\Local\\Riot Games\\League of Legends",
                    "AppData\\Local\\Riot Games\\League of Legends\\Riot Client",
                    "AppData\\Local\\Riot Games\\VALORANT",
                    "AppData\\Roaming\\Riot Client",
                    "AppData\\Roaming\\Riot Games\\Riot Client",
                ] {
                    paths.push(format!("{}\\{}\\{}", u.display(), sub, RIOT_CLIENT_EXE));
                }
            }
        }
    }

    if let Some(deep_path) = find_riot_client_deep() {
        paths.push(deep_path);
    }
    if let Some(steam_path) = find_steam_riot_client() {
        paths.push(steam_path);
    }

    paths.sort();
    paths.dedup();
    paths.into_iter().find(|p| Path::new(p).exists())
}

/// Resets `psl.authorization.riot-client` to `null` if needed so Riot Client always opens at the
/// login form, while keeping `rso-authenticator.tdid` untouched so Email OTP stays trusted.
pub fn prepare_riot_login_preserve_tdid() {
    let Ok(local_app_data) = std::env::var("LOCALAPPDATA") else {
        return;
    };
    let settings_path = format!(
        "{}\\Riot Games\\Riot Client\\Data\\RiotGamesPrivateSettings.yaml",
        local_app_data
    );
    let path = Path::new(&settings_path);
    let Ok(content) = std::fs::read_to_string(path) else {
        return;
    };

    if content.contains("riot-client: null") {
        return;
    }

    if let Some(rso_idx) = content.find("rso-authenticator:") {
        let updated = format!(
            "psl:\n    authorization:\n        riot-client: null\n{}",
            &content[rso_idx..]
        );
        if let Err(e) = std::fs::write(path, updated) {
            eprintln!("Warning: Failed to update RiotGamesPrivateSettings.yaml: {}", e);
        }
    }
}

/// Returns `true` if any process whose lowercase executable name matches `targets` is running.
pub fn any_process_running(targets: &[&str]) -> bool {
    let mut found = false;
    unsafe {
        if let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let exe = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
                    if targets.iter().any(|t| exe == t.to_lowercase()) {
                        found = true;
                        break;
                    }
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snapshot);
        }
    }
    found
}

/// Checks whether the target game process is already running.
pub fn is_game_process_running(target: LaunchTarget) -> bool {
    match target {
        LaunchTarget::RiotClient => true,
        LaunchTarget::Valorant => {
            any_process_running(&["VALORANT-Win64-Shipping.exe", "VALORANT.exe"])
        }
        LaunchTarget::LeagueOfLegends | LaunchTarget::TeamfightTactics => {
            any_process_running(&["LeagueClient.exe", "LeagueClientUx.exe"])
        }
    }
}

/// Tells the running, authenticated Riot Client to launch the selected game.
pub fn launch_game_via_riot_client(target: LaunchTarget, app: &AppHandle) -> Result<(), String> {
    let args_str = get_launch_args(target);
    if args_str.is_empty() {
        return Ok(());
    }
    let client_path =
        get_riot_client_path(Some(app)).ok_or_else(|| "Riot Client path not found".to_string())?;
    let args: Vec<&str> = args_str.split_whitespace().collect();
    std::process::Command::new(&client_path)
        .args(&args)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .spawn()
        .map_err(|e| format!("Failed to spawn Riot Client game launch: {}", e))?;
    Ok(())
}

/// Forcefully terminates existing Riot / League / Valorant processes and waits until exited.
pub fn terminate_existing_riot_processes() {
    let targets = [
        "RiotClientServices.exe",
        "RiotClientUx.exe",
        "RiotClientUxRender.exe",
        "LeagueClient.exe",
        "VALORANT.exe",
        "VALORANT-Win64-Shipping.exe",
        "RiotClientElectron.exe",
    ];

    let cmd = format!(
        "taskkill /F /T {}",
        targets.iter().map(|p| format!("/IM {}", p)).collect::<Vec<_>>().join(" ")
    );

    let _ = std::process::Command::new("cmd")
        .args(["/C", &cmd])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .output();

    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if !any_process_running(&targets) {
            break;
        }
    }
}
