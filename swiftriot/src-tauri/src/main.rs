#![windows_subsystem = "windows"]

mod automation;
mod dpapi;
mod ranks;
mod riot_client;
mod tray;

use once_cell::sync::Lazy;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_store::StoreExt;
use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Default)]
pub struct Account {
    pub id: u32,
    pub label: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub password: String,
    pub active: bool,
    #[serde(default)]
    pub preferred_launch_via: Option<LaunchTarget>,
    #[serde(default)]
    pub last_used_at: Option<u64>,
    #[serde(default)]
    pub valorant_rank: Option<String>,
    #[serde(default)]
    pub valorant_tier: Option<i32>,
    #[serde(default)]
    pub lol_rank: Option<String>,
    #[serde(default)]
    pub rank_updated_at: Option<u64>,
}

#[derive(serde::Deserialize, Debug)]
struct NewAccount {
    label: String,
    username: String,
    password: String,
    #[serde(default)]
    preferred_launch_via: Option<LaunchTarget>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LaunchTarget {
    RiotClient,
    #[default]
    Valorant,
    LeagueOfLegends,
    TeamfightTactics,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LaunchMode {
    #[default]
    Game,
    Launcher,
}

#[derive(serde::Serialize, serde::Deserialize, Debug)]
struct StoredAccount {
    id: u32,
    label: String,
    username: String,
    #[serde(default)]
    encrypted_password: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preferred_launch_via: Option<LaunchTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_used_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    valorant_rank: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    valorant_tier: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lol_rank: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rank_updated_at: Option<u64>,
    active: bool,
}

#[derive(serde::Serialize)]
struct LocalApiStatus {
    riot_client_connected: bool,
    league_client_connected: bool,
}

pub struct AppState {
    pub accounts: Arc<Mutex<Vec<Account>>>,
    pub next_id: Arc<Mutex<u32>>,
    pub last_shown: Arc<Mutex<Option<std::time::Instant>>>,
    pub launch_target: Arc<Mutex<LaunchTarget>>,
    pub launch_mode: Arc<Mutex<LaunchMode>>,
    pub last_tray_click: Arc<Mutex<Option<std::time::Instant>>>,
    pub last_outside_click_hide: Arc<Mutex<Option<std::time::Instant>>>,
    pub is_launching: Arc<Mutex<bool>>,
    pub last_launch_completed: Arc<Mutex<Option<std::time::Instant>>>,
    pub last_logical_height: Arc<Mutex<f64>>,
}

pub static APP_STATE: Lazy<AppState> = Lazy::new(|| AppState {
    accounts: Arc::new(Mutex::new(Vec::new())),
    next_id: Arc::new(Mutex::new(1)),
    last_shown: Arc::new(Mutex::new(None)),
    launch_target: Arc::new(Mutex::new(LaunchTarget::Valorant)),
    launch_mode: Arc::new(Mutex::new(LaunchMode::Game)),
    last_tray_click: Arc::new(Mutex::new(None)),
    last_outside_click_hide: Arc::new(Mutex::new(None)),
    is_launching: Arc::new(Mutex::new(false)),
    last_launch_completed: Arc::new(Mutex::new(None)),
    last_logical_height: Arc::new(Mutex::new(360.0)),
});

pub fn write_launch_log(message: &str) {
    let Ok(local_app_data) = std::env::var("LOCALAPPDATA") else {
        return;
    };
    let log_dir = format!("{}\\SwiftRiot", local_app_data);
    if std::fs::create_dir_all(&log_dir).is_err() {
        return;
    }
    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
    let entry = format!("[{}] {}\n", timestamp, message);
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("{}\\launch.log", log_dir))
        .and_then(|mut f| std::io::Write::write_all(&mut f, entry.as_bytes()));
}

fn hide_console_window() {
    unsafe {
        let hwnd = windows::Win32::System::Console::GetConsoleWindow();
        if !hwnd.0.is_null() {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn save_accounts(accounts: &[Account], app: &AppHandle) -> Result<(), String> {
    let store = app
        .store("accounts.json")
        .map_err(|e| format!("Failed to open store: {}", e))?;
    let stored: Vec<StoredAccount> = accounts
        .iter()
        .map(|a| StoredAccount {
            id: a.id,
            label: a.label.clone(),
            username: a.username.clone(),
            encrypted_password: dpapi::encrypt(&a.password).unwrap_or_default(),
            preferred_launch_via: a.preferred_launch_via,
            last_used_at: a.last_used_at,
            valorant_rank: a.valorant_rank.clone(),
            valorant_tier: a.valorant_tier,
            lol_rank: a.lol_rank.clone(),
            rank_updated_at: a.rank_updated_at,
            active: a.active,
        })
        .collect();
    let json_value =
        serde_json::to_value(stored).map_err(|e| format!("Failed to serialize: {}", e))?;
    store.set("accounts", json_value);
    store.save().map_err(|e| format!("Failed to save store: {}", e))
}

#[tauri::command]
async fn load_accounts(app: AppHandle) -> Result<(), String> {
    let store = app
        .store("accounts.json")
        .map_err(|e| format!("Failed to open store: {}", e))?;

    if let Some(json_value) = store.get("accounts") {
        let stored_raw: Vec<serde_json::Value> = serde_json::from_value(json_value)
            .map_err(|e| format!("Failed to parse accounts: {}", e))?;

        let mut loaded = Vec::new();
        let mut needs_resave = false;

        for raw in stored_raw {
            let id = raw.get("id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let label = raw.get("label").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let username = raw.get("username").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let active = raw.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
            let preferred_launch_via = raw
                .get("preferred_launch_via")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            let last_used_at = raw.get("last_used_at").and_then(|v| v.as_u64());
            let mut valorant_rank = raw
                .get("valorant_rank")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let valorant_tier = raw.get("valorant_tier").and_then(|v| v.as_i64()).map(|n| n as i32);
            let lol_rank = raw.get("lol_rank").and_then(|v| v.as_str()).map(|s| s.to_string());
            let mut rank_updated_at = raw.get("rank_updated_at").and_then(|v| v.as_u64());

            if valorant_rank.is_some() && valorant_tier.is_none() {
                valorant_rank = None;
                rank_updated_at = None;
                needs_resave = true;
            }

            let password = if let Some(enc_pwd) =
                raw.get("encrypted_password").and_then(|v| v.as_str())
            {
                if enc_pwd.is_empty() {
                    String::new()
                } else {
                    dpapi::decrypt(enc_pwd).unwrap_or_default()
                }
            } else if let Some(old_pwd) = raw.get("password").and_then(|v| v.as_str()) {
                needs_resave = true;
                old_pwd.to_string()
            } else {
                String::new()
            };

            loaded.push(Account {
                id,
                label,
                username,
                password,
                active,
                preferred_launch_via,
                last_used_at,
                valorant_rank,
                valorant_tier,
                lol_rank,
                rank_updated_at,
            });
        }

        let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
        let mut next_id = APP_STATE.next_id.lock().map_err(|e| e.to_string())?;
        *accounts = loaded;
        *next_id = accounts.iter().map(|a| a.id).max().unwrap_or(0) + 1;

        if needs_resave {
            let _ = save_accounts(&accounts, &app);
        }
    }
    Ok(())
}

#[tauri::command]
async fn get_accounts() -> Result<Vec<Account>, String> {
    let accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
    Ok(accounts
        .iter()
        .map(|a| Account {
            password: String::new(),
            ..a.clone()
        })
        .collect())
}

#[tauri::command]
async fn add_account(new_account: NewAccount, app: AppHandle) -> Result<Account, String> {
    let mut next_id = APP_STATE.next_id.lock().map_err(|e| e.to_string())?;
    let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;

    let account = Account {
        id: *next_id,
        label: new_account.label,
        username: new_account.username,
        password: new_account.password,
        preferred_launch_via: new_account.preferred_launch_via,
        active: accounts.is_empty(),
        ..Default::default()
    };
    *next_id += 1;
    accounts.push(account.clone());
    save_accounts(&accounts, &app)?;
    Ok(account)
}

#[tauri::command]
async fn update_account(account: Account, app: AppHandle) -> Result<Account, String> {
    let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
    let existing = accounts
        .iter_mut()
        .find(|a| a.id == account.id)
        .ok_or_else(|| "Account not found".to_string())?;

    let username_changed = existing.username != account.username;
    existing.label = account.label;
    existing.username = account.username;
    if !account.password.is_empty() {
        existing.password = account.password;
    }
    if username_changed {
        existing.valorant_rank = None;
        existing.valorant_tier = None;
        existing.lol_rank = None;
        existing.rank_updated_at = None;
    }
    let updated = existing.clone();
    save_accounts(&accounts, &app)?;
    Ok(updated)
}

#[tauri::command]
async fn delete_account(id: u32, app: AppHandle) -> Result<(), String> {
    let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
    let was_active = accounts.iter().find(|a| a.id == id).map(|a| a.active).unwrap_or(false);
    accounts.retain(|a| a.id != id);
    if was_active && !accounts.is_empty() {
        accounts[0].active = true;
    }
    save_accounts(&accounts, &app)
}

#[tauri::command]
async fn get_launch_target() -> Result<LaunchTarget, String> {
    Ok(*APP_STATE.launch_target.lock().map_err(|e| e.to_string())?)
}

#[tauri::command]
async fn set_launch_target(target: LaunchTarget, app: AppHandle) -> Result<(), String> {
    *APP_STATE.launch_target.lock().map_err(|e| e.to_string())? = target;
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    store.set("launch_target", serde_json::json!(target));
    store.save().map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_launch_mode() -> Result<LaunchMode, String> {
    Ok(*APP_STATE.launch_mode.lock().map_err(|e| e.to_string())?)
}

#[tauri::command]
async fn set_launch_mode(mode: LaunchMode, app: AppHandle) -> Result<(), String> {
    *APP_STATE.launch_mode.lock().map_err(|e| e.to_string())? = mode;
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    store.set("launch_mode", serde_json::json!(mode));
    store.save().map_err(|e| e.to_string())
}

#[tauri::command]
async fn launch_account(
    id: u32,
    target: Option<LaunchTarget>,
    app: AppHandle,
) -> Result<(), String> {
    let resolved_target = {
        let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
        let fallback_target = *APP_STATE.launch_target.lock().map_err(|e| e.to_string())?;

        let resolved = target.unwrap_or_else(|| {
            accounts
                .iter()
                .find(|a| a.id == id)
                .and_then(|a| a.preferred_launch_via)
                .unwrap_or(fallback_target)
        });

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        for acc in accounts.iter_mut() {
            acc.active = acc.id == id;
            if acc.id == id {
                acc.last_used_at = Some(now);
            }
        }
        save_accounts(&accounts, &app)?;
        resolved
    };

    let account = APP_STATE
        .accounts
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .find(|a| a.id == id)
        .cloned()
        .ok_or_else(|| "Account not found".to_string())?;

    let launch_mode = *APP_STATE.launch_mode.lock().map_err(|e| e.to_string())?;

    if let Ok(mut launching) = APP_STATE.is_launching.lock() {
        *launching = true;
    }

    let app_clone = app.clone();
    tokio::spawn(async move {
        let app_for_err = app_clone.clone();
        if let Err(e) =
            automation::launch_and_login(&account, resolved_target, launch_mode, app_clone).await
        {
            if let Ok(mut completed_at) = APP_STATE.last_launch_completed.lock() {
                *completed_at = Some(std::time::Instant::now());
            }
            if let Ok(mut launching) = APP_STATE.is_launching.lock() {
                *launching = false;
            }
            let _ = app_for_err.emit(
                "launch_status",
                serde_json::json!({
                    "accountId": account.id,
                    "status": "error",
                    "message": format!("Launch failed: {}", e),
                    "progress": 0
                }),
            );
        }
    });

    if launch_mode == LaunchMode::Game && resolved_target != LaunchTarget::RiotClient {
        ranks::spawn_post_login_game_launch(id, resolved_target, app.clone());
    }
    ranks::spawn_post_login_rank_fetch(id, app);
    Ok(())
}

#[tauri::command]
async fn get_local_api_status() -> Result<LocalApiStatus, String> {
    Ok(LocalApiStatus {
        riot_client_connected: ranks::read_riot_lockfile().is_some(),
        league_client_connected: ranks::read_lcu_lockfile().is_some(),
    })
}

#[tauri::command]
async fn fetch_account_ranks(id: u32, app: AppHandle) -> Result<String, String> {
    let mut account = APP_STATE
        .accounts
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .find(|a| a.id == id)
        .cloned()
        .ok_or_else(|| "Account not found".to_string())?;

    if !account.active {
        return Err("Launch account first".to_string());
    }

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut got_val = false;
    let mut got_lol = false;

    if let Ok((tier, val_rank)) = ranks::fetch_valorant_rank_via_local_api().await {
        account.valorant_rank = Some(val_rank);
        account.valorant_tier = Some(tier);
        account.rank_updated_at = Some(now_ts);
        got_val = true;
    }
    if let Ok(lol_rank) = ranks::fetch_lol_rank_via_local_api().await {
        account.lol_rank = Some(lol_rank);
        account.rank_updated_at = Some(now_ts);
        got_lol = true;
    }

    if !got_val && !got_lol {
        return Err("Clients offline".to_string());
    }

    let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
    if let Some(existing) = accounts.iter_mut().find(|a| a.id == id) {
        existing.valorant_rank = account.valorant_rank;
        existing.valorant_tier = account.valorant_tier;
        existing.lol_rank = account.lol_rank;
        existing.rank_updated_at = account.rank_updated_at;
    }
    save_accounts(&accounts, &app)?;

    Ok(match (got_val, got_lol) {
        (true, true) => "Val & LoL synced".to_string(),
        (true, false) => "Val synced".to_string(),
        (false, true) => "LoL synced".to_string(),
        (false, false) => "Ranks synced".to_string(),
    })
}

#[tauri::command]
async fn fetch_all_ranks(app: AppHandle) -> Result<String, String> {
    let local_val = ranks::fetch_valorant_rank_via_local_api().await.ok();
    let local_lol = ranks::fetch_lol_rank_via_local_api().await.ok();

    if local_val.is_none() && local_lol.is_none() {
        return Err("Clients offline".to_string());
    }

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
    for acc in accounts.iter_mut().filter(|a| a.active) {
        if let Some((tier, ref rank)) = local_val {
            acc.valorant_rank = Some(rank.clone());
            acc.valorant_tier = Some(tier);
            acc.rank_updated_at = Some(now_ts);
        }
        if let Some(ref lol_rank) = local_lol {
            acc.lol_rank = Some(lol_rank.clone());
            acc.rank_updated_at = Some(now_ts);
        }
    }
    save_accounts(&accounts, &app)?;

    Ok(match (local_val.is_some(), local_lol.is_some()) {
        (true, true) => "Val & LoL synced".to_string(),
        (true, false) => "Val synced".to_string(),
        (false, true) => "LoL synced".to_string(),
        (false, false) => "Ranks synced".to_string(),
    })
}

#[tauri::command]
async fn debug_find_riot_client(app: AppHandle) -> Result<String, String> {
    Ok(match riot_client::get_riot_client_path(Some(&app)) {
        Some(path) => format!("Found: {}", path),
        None => "NOT FOUND".to_string(),
    })
}

#[tauri::command]
async fn get_riot_client_path_cmd(app: AppHandle) -> Result<Option<String>, String> {
    Ok(riot_client::get_riot_client_path(Some(&app)))
}

#[tauri::command]
async fn set_custom_riot_client_path(path: Option<String>, app: AppHandle) -> Result<(), String> {
    let store = app
        .store("settings.json")
        .map_err(|e| format!("Failed to open store: {}", e))?;
    if let Some(p) = path {
        if !std::path::Path::new(&p).exists() {
            return Err("Path does not exist".to_string());
        }
        if !p.ends_with("RiotClientServices.exe") {
            return Err("Path must point to RiotClientServices.exe".to_string());
        }
        store.set("custom_riot_client_path", serde_json::json!(p));
    } else {
        store.delete("custom_riot_client_path");
    }
    store.save().map_err(|e| format!("Failed to save store: {}", e))
}

#[tauri::command]
async fn get_accent_color(app: AppHandle) -> Result<Option<String>, String> {
    let store = app
        .store("settings.json")
        .map_err(|e| format!("Failed to open store: {}", e))?;
    Ok(store
        .get("accent_color")
        .and_then(|v| serde_json::from_value::<String>(v).ok()))
}

#[tauri::command]
async fn set_accent_color(hex: String, app: AppHandle) -> Result<(), String> {
    if tray::parse_hex_rgb(&hex).is_none() {
        return Err("Invalid hex color".to_string());
    }
    let normalized = format!("#{}", hex.trim().trim_start_matches('#').to_lowercase());
    let store = app
        .store("settings.json")
        .map_err(|e| format!("Failed to open store: {}", e))?;
    store.set("accent_color", serde_json::json!(normalized));
    store.save().map_err(|e| format!("Failed to save store: {}", e))?;

    if let Some(t) = app.tray_by_id("main") {
        let _ = t.set_icon(Some(tray::build_accent_tray_icon(&normalized)));
    }
    Ok(())
}

#[tauri::command]
async fn get_launch_on_startup() -> Result<bool, String> {
    Ok(tray::read_launch_on_startup())
}

#[tauri::command]
async fn set_launch_on_startup(enabled: bool) -> Result<(), String> {
    tray::write_launch_on_startup(enabled)
}

#[tauri::command]
async fn resize_window_anchored(
    window: tauri::WebviewWindow,
    logical_height: f64,
) -> Result<(), String> {
    tray::resize_window_anchored_impl(window, logical_height).await
}

#[tauri::command]
async fn show_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        let last_h = APP_STATE.last_logical_height.lock().map(|h| *h).unwrap_or(360.0);
        let _ = tray::resize_window_anchored_impl(window.clone(), last_h).await;
        window.show().map_err(|e| e.to_string())?;
        if let Ok(hwnd) = window.hwnd() {
            tray::fix_transparent_window_border(hwnd);
        }
        window.set_focus().map_err(|e| e.to_string())?;
        *APP_STATE.last_shown.lock().unwrap() = Some(std::time::Instant::now());

        let app_clone = app.clone();
        tauri::async_runtime::spawn(async move {
            ranks::refresh_active_local_ranks(&app_clone, false).await;
        });
    }
    Ok(())
}

#[tauri::command]
async fn hide_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn quit_app(app: AppHandle) -> Result<(), String> {
    app.exit(0);
    Ok(())
}

pub fn run() {
    hide_console_window();
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            get_accounts,
            get_launch_target,
            set_launch_target,
            get_launch_mode,
            set_launch_mode,
            get_local_api_status,
            fetch_account_ranks,
            fetch_all_ranks,
            debug_find_riot_client,
            get_riot_client_path_cmd,
            set_custom_riot_client_path,
            get_accent_color,
            set_accent_color,
            get_launch_on_startup,
            set_launch_on_startup,
            add_account,
            update_account,
            delete_account,
            launch_account,
            load_accounts,
            show_window,
            hide_window,
            quit_app,
            resize_window_anchored
        ])
        .setup(|app| {
            let app_handle = app.handle().clone();

            let load_handle = app_handle.clone();
            tauri::async_runtime::block_on(async move {
                let _ = load_accounts(load_handle).await;
            });

            let theme_handle = app_handle.clone();
            let startup_accent = tauri::async_runtime::block_on(async move {
                if let Ok(s) = theme_handle.store("settings.json") {
                    if let Some(target) = s
                        .get("launch_target")
                        .and_then(|v| serde_json::from_value::<LaunchTarget>(v).ok())
                    {
                        if let Ok(mut t) = APP_STATE.launch_target.lock() {
                            *t = target;
                        }
                    }
                    if let Some(mode) = s
                        .get("launch_mode")
                        .and_then(|v| serde_json::from_value::<LaunchMode>(v).ok())
                    {
                        if let Ok(mut m) = APP_STATE.launch_mode.lock() {
                            *m = mode;
                        }
                    }
                    s.get("accent_color")
                        .and_then(|v| serde_json::from_value::<String>(v).ok())
                        .filter(|c| tray::parse_hex_rgb(c).is_some())
                        .unwrap_or_else(|| "#d4ff00".to_string())
                } else {
                    "#d4ff00".to_string()
                }
            });

            if let Some(window) = app.get_webview_window("main") {
                if let Ok(hwnd) = window.hwnd() {
                    tray::fix_transparent_window_border(hwnd);
                }
            }

            let watcher_handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(w) = watcher_handle.get_webview_window("main") {
                    let _ = tray::resize_window_anchored_impl(w, 360.0).await;
                }
                ranks::refresh_active_local_ranks(&watcher_handle, false).await;

                let mut prev_rc = ranks::read_riot_lockfile().is_some();
                let mut prev_lcu = ranks::read_lcu_lockfile().is_some();
                loop {
                    tokio::time::sleep(Duration::from_secs(4)).await;
                    let rc = ranks::read_riot_lockfile().is_some();
                    let lcu = ranks::read_lcu_lockfile().is_some();
                    let newly_connected = (rc && !prev_rc) || (lcu && !prev_lcu);
                    prev_rc = rc;
                    prev_lcu = lcu;
                    ranks::refresh_active_local_ranks(&watcher_handle, !newly_connected).await;
                }
            });

            tray::spawn_outside_click_watcher(app_handle.clone());

            let tray_menu = tray::create_tray_menu(&app_handle)?;
            let tray_icon = tray::build_accent_tray_icon(&startup_accent);
            let _tray = TrayIconBuilder::with_id("main")
                .icon(tray_icon)
                .menu(&tray_menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        let app_clone = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = show_window(app_clone).await;
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray_icon, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        ..
                    } = event
                    {
                        if APP_STATE
                            .last_outside_click_hide
                            .lock()
                            .ok()
                            .and_then(|g| *g)
                            .map(|t| t.elapsed() < Duration::from_millis(450))
                            .unwrap_or(false)
                        {
                            return;
                        }

                        {
                            let mut last_click = APP_STATE.last_tray_click.lock().unwrap();
                            let now = std::time::Instant::now();
                            if let Some(last) = *last_click {
                                if now.duration_since(last) < Duration::from_millis(300) {
                                    return;
                                }
                            }
                            *last_click = Some(now);
                        }

                        let app = tray_icon.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            if window.is_visible().unwrap_or(false) {
                                window.hide().ok();
                            } else {
                                let w = window.clone();
                                let rank_app = app.clone();
                                let last_h =
                                    APP_STATE.last_logical_height.lock().map(|h| *h).unwrap_or(360.0);
                                tauri::async_runtime::spawn(async move {
                                    let _ = tray::resize_window_anchored_impl(w.clone(), last_h).await;
                                    w.show().ok();
                                    if let Ok(hwnd) = w.hwnd() {
                                        tray::fix_transparent_window_border(hwnd);
                                    }
                                    w.set_focus().ok();
                                    ranks::refresh_active_local_ranks(&rank_app, true).await;
                                });
                                *APP_STATE.last_shown.lock().unwrap() =
                                    Some(std::time::Instant::now());
                            }
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(false) = event {
                if window.label() == "main" {
                    if APP_STATE.is_launching.lock().map(|g| *g).unwrap_or(false) {
                        return;
                    }
                    if let Some(completed_time) = *APP_STATE.last_launch_completed.lock().unwrap() {
                        if completed_time.elapsed() < Duration::from_millis(2500) {
                            return;
                        }
                    }
                    if let Some(shown_time) = *APP_STATE.last_shown.lock().unwrap() {
                        if shown_time.elapsed() < Duration::from_millis(500) {
                            return;
                        }
                    }
                    window.hide().ok();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn main() {
    run();
}
