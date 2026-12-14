#![windows_subsystem = "windows"]

use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::thread;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager, Runtime, AppHandle, Position, LogicalPosition, Emitter,
};
use tauri_plugin_store::StoreExt;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, GetSystemMetrics, SYSTEM_METRICS_INDEX, GetWindowTextW, GetClassNameW, IsWindowVisible, GetWindowRect, EnumWindows, SystemParametersInfoW, SPI_GETWORKAREA, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, *};
use windows::Win32::System::Threading::{CreateProcessW, STARTUPINFOW, PROCESS_INFORMATION, STARTF_USESHOWWINDOW, PROCESS_CREATION_FLAGS, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::process::CommandExt;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETTASKBARPOS, APPBARDATA};
use windows::Win32::System::Registry::*;
use windows::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_BORDER_COLOR};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, WS_EX_LAYERED, SetWindowLongPtrW, GetWindowLongPtrW};
use windows::core::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, KEYBD_EVENT_FLAGS};
// KEYEVENTF_KEYDOWN is 0x0000, we'll define it locally
const KEYEVENTF_KEYDOWN: KEYBD_EVENT_FLAGS = KEYBD_EVENT_FLAGS(0x0000);
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, GetForegroundWindow, SetForegroundWindow, SW_RESTORE, GetClientRect, EnumChildWindows, AllowSetForegroundWindow, ASFW_ANY, BringWindowToTop};
use windows::Win32::System::Threading::{GetCurrentThreadId, AttachThreadInput};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_TAB, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
use windows::Win32::Foundation::{LPARAM, WPARAM};
// MK_LBUTTON = 0x0001 (left mouse button down)
const MK_LBUTTON: usize = 0x0001;
use once_cell::sync::Lazy;
use std::path::PathBuf;
use reqwest;
use urlencoding;
use uiautomation::{UIAutomation, UIElement};
use uiautomation::types::{UIProperty, TreeScope, PropertyConditionFlags};
use uiautomation::controls::ControlType;
use uiautomation::variants::Variant;
use uiautomation::patterns::UIValuePattern;
use base64::Engine;

// ========== DPAPI Encryption Helpers ==========
// Encrypts data using Windows DPAPI (CryptProtectData)
// Returns base64-encoded encrypted blob
fn dpapi_encrypt(data: &str) -> std::result::Result<String, String> {
    use windows::Win32::Security::Cryptography::*;
    use windows::Win32::Foundation::*;

    let data_bytes = data.as_bytes();
    let mut data_in = CRYPT_INTEGER_BLOB {
        cbData: data_bytes.len() as u32,
        pbData: data_bytes.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    unsafe {
        // CRYPTPROTECT_UI_FORBIDDEN = 0x1 - don't show UI prompts
        let result = CryptProtectData(
            &mut data_in,
            None,                    // Optional description
            None,                    // Optional entropy
            None,                    // Reserved
            None,                    // Optional prompt struct
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        );
        if result.is_err() {
            return Err(format!("CryptProtectData failed: {:?}", result));
        }

        // Convert to base64 for storage
        let encrypted_bytes = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize);
        let encoded = base64::engine::general_purpose::STANDARD.encode(encrypted_bytes);

        // Free the output blob
        let _ = LocalFree(Some(HLOCAL(data_out.pbData as *mut _)));

        Ok(encoded)
    }
}

// Decrypts data using Windows DPAPI (CryptUnprotectData)
// Expects base64-encoded encrypted blob
fn dpapi_decrypt(encrypted_b64: &str) -> std::result::Result<String, String> {
    use windows::Win32::Security::Cryptography::*;
    use windows::Win32::Foundation::*;

    // Decode from base64
    let encrypted_bytes = base64::engine::general_purpose::STANDARD.decode(encrypted_b64)
        .map_err(|e| format!("Base64 decode failed: {}", e))?;

    let mut data_in = CRYPT_INTEGER_BLOB {
        cbData: encrypted_bytes.len() as u32,
        pbData: encrypted_bytes.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    unsafe {
        let result = CryptUnprotectData(
            &mut data_in,
            None,  // Optional description output
            None,  // Optional entropy
            None,  // Reserved
            None,  // Optional prompt struct
            0,     // Flags
            &mut data_out,
        );
        if result.is_err() {
            return Err(format!("CryptUnprotectData failed: {:?}", result));
        }

        let decrypted_bytes = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize);
        let decrypted = String::from_utf8(decrypted_bytes.to_vec())
            .map_err(|e| format!("UTF-8 decode failed: {}", e))?;

        // Free the output blob
        let _ = LocalFree(Some(HLOCAL(data_out.pbData as *mut _)));

        Ok(decrypted)
    }
}

// Hide console window at runtime (fallback for GNU toolchain)
fn hide_console_window() {
    unsafe {
        let hwnd = windows::Win32::System::Console::GetConsoleWindow();
        if !hwnd.0.is_null() {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn get_riot_client_from_manifest() -> Option<String> {
    // First priority: Parse Riot's official install manifest
    // C:\ProgramData\Riot Games\RiotClientInstalls.json contains rc_default or rc_live
    // which directly points to RiotClientServices.exe on whatever drive it's installed
    let manifest_path = r"C:\ProgramData\Riot Games\RiotClientInstalls.json";
    if std::path::Path::new(manifest_path).exists() {
        if let Ok(content) = std::fs::read_to_string(manifest_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                // Check rc_live first (production), then rc_default
                for key in ["rc_live", "rc_default"] {
                    if let Some(path) = json.get(key).and_then(|v| v.as_str()) {
                        let path = path.replace('/', "\\");
                        // The manifest may point to the directory or the exe directly
                        let client_path = if path.ends_with("RiotClientServices.exe") {
                            path.to_string()
                        } else {
                            format!("{}\\RiotClientServices.exe", path.trim_end_matches('\\'))
                        };
                        if std::path::Path::new(&client_path).exists() {
                            eprintln!("Found Riot Client via manifest ({}): {}", key, client_path);
                            return Some(client_path);
                        }
                    }
                }
            }
        }
    }
    None
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Default)]
struct Account {
    id: u32,
    label: String,
    username: String,
    #[serde(skip_serializing)]
    password: String,
    active: bool,
    // Per-account launch preference (persisted)
    #[serde(skip_serializing, default)]
    preferred_launch_via: Option<LaunchTarget>,
    // Last used timestamp (persisted)
    #[serde(skip_serializing, default)]
    last_used_at: Option<u64>,
    // Rank info (cached)
    #[serde(skip_serializing, default)]
    valorant_rank: Option<String>,
    #[serde(skip_serializing, default)]
    lol_rank: Option<String>,
    #[serde(skip_serializing, default)]
    rank_updated_at: Option<u64>,
}

#[derive(serde::Deserialize, Debug)]
struct NewAccount {
    label: String,
    username: String,
    password: String,
    #[serde(default)]
    preferred_launch_via: Option<LaunchTarget>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum LaunchTarget {
    RiotClient,
    Valorant,
    LeagueOfLegends,
    TeamfightTactics,
}

impl Default for LaunchTarget {
    fn default() -> Self {
        LaunchTarget::Valorant
    }
}

struct AppState {
    accounts: Arc<Mutex<Vec<Account>>>,
    next_id: Arc<Mutex<u32>>,
    window: Arc<Mutex<Option<tauri::WebviewWindow>>>,
    last_shown: Arc<Mutex<Option<std::time::Instant>>>,
    launch_target: Arc<Mutex<LaunchTarget>>,
    last_tray_click: Arc<Mutex<Option<std::time::Instant>>>,
    riot_api_key: Arc<Mutex<Option<String>>>,
    is_launching: Arc<Mutex<bool>>, // Prevents auto-hide during launch
}

static APP_STATE: Lazy<AppState> = Lazy::new(|| AppState {
    accounts: Arc::new(Mutex::new(Vec::new())),
    next_id: Arc::new(Mutex::new(1)),
    window: Arc::new(Mutex::new(None)),
    last_shown: Arc::new(Mutex::new(None)),
    launch_target: Arc::new(Mutex::new(LaunchTarget::RiotClient)),
    last_tray_click: Arc::new(Mutex::new(None)),
    riot_api_key: Arc::new(Mutex::new(None)),
    is_launching: Arc::new(Mutex::new(false)),
});

// Write log entry to %LocalAppData%\SwiftRiot\launch.log
fn write_launch_log(message: &str) {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let log_dir = format!("{}\\SwiftRiot", local_app_data);
        let log_path = format!("{}\\launch.log", log_dir);
        if let Err(e) = std::fs::create_dir_all(&log_dir) {
            eprintln!("Failed to create log dir: {}", e);
            return;
        }
        let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let entry = format!("[{}] {}\n", timestamp, message);
        if let Err(e) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, entry.as_bytes())) {
            eprintln!("Failed to write launch.log: {}", e);
        }
    }
}

fn get_riot_client_path(app: Option<&AppHandle>) -> Option<String> {
    // First priority: Check for custom path override in settings
    if let Some(app_handle) = app {
        if let Ok(store) = app_handle.store("settings.json") {
            if let Some(json_value) = store.get("custom_riot_client_path") {
                if let Ok(custom_path) = serde_json::from_value::<String>(json_value) {
                    if std::path::Path::new(&custom_path).exists() {
                        eprintln!("Using custom Riot Client path from settings: {}", custom_path);
                        return Some(custom_path);
                    }
                }
            }
        }
    }

    // Second priority: Parse Riot's official install manifest (highest auto-detection priority)
    // C:\ProgramData\Riot Games\RiotClientInstalls.json contains rc_default or rc_live
    if let Some(manifest_path) = get_riot_client_from_manifest() {
        return Some(manifest_path);
    }

    let mut paths = Vec::new();

    // Third priority: Check Windows Registry for Riot Client install path
    if let Some(reg_path) = get_riot_client_from_registry() {
        paths.push(reg_path);
    }

    // Fourth priority: Standard environment variable paths
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        paths.push(format!("{}\\Riot Client\\RiotClientServices.exe", local_app_data));
        paths.push(format!("{}\\Riot Games\\Riot Client\\RiotClientServices.exe", local_app_data));
        // Roaming AppData
        let roaming = local_app_data.replace("Local", "Roaming");
        paths.push(format!("{}\\Riot Client\\RiotClientServices.exe", roaming));
        paths.push(format!("{}\\Riot Games\\Riot Client\\RiotClientServices.exe", roaming));
    }

    if let Ok(program_files) = std::env::var("PROGRAMFILES") {
        paths.push(format!("{}\\Riot Games\\Riot Client\\RiotClientServices.exe", program_files));
        paths.push(format!("{}\\Riot Client\\RiotClientServices.exe", program_files));
        paths.push(format!("{}\\Riot Games\\League of Legends\\RiotClientServices.exe", program_files));
        paths.push(format!("{}\\Riot Games\\League of Legends\\Riot Client\\RiotClientServices.exe", program_files));
        paths.push(format!("{}\\Riot Games\\VALORANT\\RiotClientServices.exe", program_files));
    }

    if let Ok(program_files_x86) = std::env::var("PROGRAMFILES(X86)") {
        paths.push(format!("{}\\Riot Games\\Riot Client\\RiotClientServices.exe", program_files_x86));
        paths.push(format!("{}\\Riot Client\\RiotClientServices.exe", program_files_x86));
        paths.push(format!("{}\\Riot Games\\League of Legends\\RiotClientServices.exe", program_files_x86));
        paths.push(format!("{}\\Riot Games\\League of Legends\\Riot Client\\RiotClientServices.exe", program_files_x86));
        paths.push(format!("{}\\Riot Games\\VALORANT\\RiotClientServices.exe", program_files_x86));
    }

    // 3. Search common drive letters for Riot installations (comprehensive)
    for drive in ['C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z'] {
        let base = format!("{}:\\", drive);
        if std::path::Path::new(&base).exists() {
            paths.push(format!("{}\\Riot Games\\Riot Client\\RiotClientServices.exe", base));
            paths.push(format!("{}\\Riot Client\\RiotClientServices.exe", base));
            paths.push(format!("{}\\Riot Games\\League of Legends\\RiotClientServices.exe", base));
            paths.push(format!("{}\\Riot Games\\League of Legends\\Riot Client\\RiotClientServices.exe", base));
            paths.push(format!("{}\\Riot Games\\VALORANT\\RiotClientServices.exe", base));
            paths.push(format!("{}\\Riot Games\\Riot Client\\RiotClientServices.exe", base));

            // Check user directories on this drive
            if let Ok(users) = std::fs::read_dir(format!("{}\\Users", base)) {
                for user in users.flatten() {
                    let user_path = user.path();
                    paths.push(format!("{}\\AppData\\Local\\Riot Client\\RiotClientServices.exe", user_path.display()));
                    paths.push(format!("{}\\AppData\\Local\\Riot Games\\Riot Client\\RiotClientServices.exe", user_path.display()));
                    paths.push(format!("{}\\AppData\\Local\\Riot Games\\League of Legends\\RiotClientServices.exe", user_path.display()));
                    paths.push(format!("{}\\AppData\\Local\\Riot Games\\League of Legends\\Riot Client\\RiotClientServices.exe", user_path.display()));
                    paths.push(format!("{}\\AppData\\Local\\Riot Games\\VALORANT\\RiotClientServices.exe", user_path.display()));
                    paths.push(format!("{}\\AppData\\Roaming\\Riot Client\\RiotClientServices.exe", user_path.display()));
                    paths.push(format!("{}\\AppData\\Roaming\\Riot Games\\Riot Client\\RiotClientServices.exe", user_path.display()));
                }
            }
        }
    }

    // 4. Search for any RiotClientServices.exe in common locations (limited depth)
    // This is a fallback - search Program Files and AppData recursively but limited
    if let Some(deep_path) = find_riot_client_deep() {
        paths.push(deep_path);
    }

    // 5. Additional search: Steam install locations
    if let Some(steam_path) = find_steam_riot_client() {
        paths.push(steam_path);
    }

    // Deduplicate and find first existing
    paths.sort();
    paths.dedup();

    eprintln!("Searching for Riot Client in {} paths...", paths.len());
    for path in &paths {
        if std::path::Path::new(path).exists() {
            eprintln!("Found Riot Client at: {}", path);
            return Some(path.clone());
        }
    }

    eprintln!("Riot Client not found in any searched location");
    None
}

fn get_riot_client_from_registry() -> Option<String> {
    // Check HKCU first (per-user install)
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
                let result = RegOpenKeyExW(
                    hkey,
                    PCWSTR(subkey.as_ptr() as *const u16),
                    Some(0),
                    KEY_READ,
                    &mut hkey_handle,
                );
                if result.is_ok() {
                    // Try to read InstallPath or similar value
                    let mut buffer: Vec<u16> = vec![0; 1024];
                    let mut buffer_size = (buffer.len() * 2) as u32;
                    let mut value_type = REG_SZ;

                    let result = RegGetValueW(
                        hkey_handle,
                        None,
                        PCWSTR(value_name.as_ptr() as *const u16),
                        RRF_RT_REG_SZ,
                        Some(&mut value_type),
                        Some(buffer.as_mut_ptr() as *mut _),
                        Some(&mut buffer_size),
                    );

                    let _ = RegCloseKey(hkey_handle);

                    if result.is_ok() {
                        let path_str = String::from_utf16_lossy(&buffer[..(buffer_size as usize / 2)]);
                        let path_str = path_str.trim_end_matches('\0');
                        if !path_str.is_empty() {
                            let client_path = format!("{}\\RiotClientServices.exe", path_str.trim_end_matches('\\'));
                            if std::path::Path::new(&client_path).exists() {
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
    // Quick search in most likely locations without deep recursion
    let search_roots = vec![
        std::env::var("PROGRAMFILES").ok(),
        std::env::var("PROGRAMFILES(X86)").ok(),
        std::env::var("LOCALAPPDATA").ok(),
    ];

    for root_opt in search_roots {
        if let Some(root) = root_opt {
            let root_path = PathBuf::from(root);
            // Check Riot Games folder
            let riot_games = root_path.join("Riot Games");
            if riot_games.exists() {
                if let Ok(entries) = std::fs::read_dir(&riot_games) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            let client_exe = path.join("RiotClientServices.exe");
                            if client_exe.exists() {
                                return Some(client_exe.to_string_lossy().to_string());
                            }
                            // Check one level deeper
                            if let Ok(sub_entries) = std::fs::read_dir(&path) {
                                for sub_entry in sub_entries.flatten() {
                                    let sub_path = sub_entry.path();
                                    if sub_path.is_dir() {
                                        let client_exe = sub_path.join("RiotClientServices.exe");
                                        if client_exe.exists() {
                                            return Some(client_exe.to_string_lossy().to_string());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Check Riot Client folder directly
            let riot_client = root_path.join("Riot Client");
            if riot_client.exists() {
                let client_exe = riot_client.join("RiotClientServices.exe");
                if client_exe.exists() {
                    return Some(client_exe.to_string_lossy().to_string());
                }
            }
        }
    }
    None
}

fn find_steam_riot_client() -> Option<String> {
    // Search for Riot Client in Steam library folders
    // Steam stores library paths in libraryfolders.vdf
    let steam_paths = vec![
        std::env::var("PROGRAMFILES(X86)").ok().map(|p| format!("{}\\Steam", p)),
        std::env::var("PROGRAMFILES").ok().map(|p| format!("{}\\Steam", p)),
    ];

    for steam_root_opt in steam_paths {
        if let Some(steam_root) = steam_root_opt {
            let steam_root_path = PathBuf::from(&steam_root);

            // Check default Steam library
            let default_lib = steam_root_path.join("steamapps").join("common");
            if default_lib.exists() {
                // Check for Riot Games in Steam
                let riot_in_steam = default_lib.join("Riot Games");
                if riot_in_steam.exists() {
                    let client_exe = riot_in_steam.join("RiotClientServices.exe");
                    if client_exe.exists() {
                        return Some(client_exe.to_string_lossy().to_string());
                    }
                    // Check subdirectories
                    if let Ok(entries) = std::fs::read_dir(&riot_in_steam) {
                        for entry in entries.flatten() {
                            let path = entry.path();
                            if path.is_dir() {
                                let client_exe = path.join("RiotClientServices.exe");
                                if client_exe.exists() {
                                    return Some(client_exe.to_string_lossy().to_string());
                                }
                            }
                        }
                    }
                }

                // Check for League of Legends or VALORANT in Steam
                for game_name in ["League of Legends", "VALORANT", "Riot Client"] {
                    let game_path = default_lib.join(game_name);
                    if game_path.exists() {
                        let client_exe = game_path.join("RiotClientServices.exe");
                        if client_exe.exists() {
                            return Some(client_exe.to_string_lossy().to_string());
                        }
                    }
                }
            }

            // Check additional Steam libraries from libraryfolders.vdf
            let vdf_path = steam_root_path.join("steamapps").join("libraryfolders.vdf");
            if vdf_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&vdf_path) {
                    // Parse VDF for additional library paths (simplified)
                    for line in content.lines() {
                        if line.contains("path") && line.contains("\\") {
                            // Extract path from VDF line (very basic parsing)
                            if let Some(start) = line.find('"') {
                                if let Some(end) = line[start+1..].find('"') {
                                    let lib_path = &line[start+1..start+1+end];
                                    let lib_path = lib_path.replace("\\\\", "\\");
                                    let steamapps = PathBuf::from(lib_path).join("steamapps").join("common");
                                    if steamapps.exists() {
                                        for game_name in ["Riot Games", "League of Legends", "VALORANT", "Riot Client"] {
                                            let game_path = steamapps.join(game_name);
                                            if game_path.exists() {
                                                let client_exe = game_path.join("RiotClientServices.exe");
                                                if client_exe.exists() {
                                                    return Some(client_exe.to_string_lossy().to_string());
                                                }
                                                // Check subdirectories
                                                if let Ok(entries) = std::fs::read_dir(&game_path) {
                                                    for entry in entries.flatten() {
                                                        let path = entry.path();
                                                        if path.is_dir() {
                                                            let client_exe = path.join("RiotClientServices.exe");
                                                            if client_exe.exists() {
                                                                return Some(client_exe.to_string_lossy().to_string());
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn get_launch_target_name(target: LaunchTarget) -> &'static str {
    match target {
        LaunchTarget::RiotClient => "Riot Client",
        LaunchTarget::Valorant => "Valorant",
        LaunchTarget::LeagueOfLegends => "League of Legends",
        LaunchTarget::TeamfightTactics => "Teamfight Tactics",
    }
}

fn get_launch_args(target: LaunchTarget) -> String {
    match target {
        LaunchTarget::RiotClient => "".to_string(),
        LaunchTarget::Valorant => "--launch-product=valorant --launch-patchline=live".to_string(),
        LaunchTarget::LeagueOfLegends => "--launch-product=league_of_legends --launch-patchline=live".to_string(),
        LaunchTarget::TeamfightTactics => "--launch-product=league_of_legends --launch-patchline=live --launch-mode=tft".to_string(),
    }
}

// Debug command to test path detection from frontend
#[tauri::command]
async fn debug_find_riot_client(app: AppHandle) -> std::result::Result<String, String> {
    match get_riot_client_path(Some(&app)) {
        Some(path) => Ok(format!("Found: {}", path)),
        None => Ok("NOT FOUND".to_string()),
    }
}

// Get the currently detected or custom Riot Client path
#[tauri::command]
async fn get_riot_client_path_cmd(app: AppHandle) -> std::result::Result<Option<String>, String> {
    Ok(get_riot_client_path(Some(&app)))
}

// Set a custom Riot Client path (manual override)
#[tauri::command]
async fn set_custom_riot_client_path(path: Option<String>, app: AppHandle) -> std::result::Result<(), String> {
    let store = app.store("settings.json").map_err(|e| format!("Failed to open store: {}", e))?;
    if let Some(p) = path {
        // Validate the path exists
        if !std::path::Path::new(&p).exists() {
            return Err("Path does not exist".to_string());
        }
        if !p.ends_with("RiotClientServices.exe") {
            return Err("Path must point to RiotClientServices.exe".to_string());
        }
        store.set("custom_riot_client_path", serde_json::to_value(p).map_err(|e| e.to_string())?);
    } else {
        store.delete("custom_riot_client_path");
    }
    store.save().map_err(|e| format!("Failed to save store: {}", e))?;
    Ok(())
}

// Rank fetching structures
#[derive(serde::Deserialize, Debug)]
struct ValorantRankResponse {
    #[serde(rename = "queueSkills")]
    queue_skills: Option<Vec<ValorantQueueSkill>>,
}

#[derive(serde::Deserialize, Debug)]
struct ValorantQueueSkill {
    #[serde(rename = "competitiveTier")]
    competitive_tier: Option<i32>,
    #[serde(rename = "seasonalRank")]
    seasonal_rank: Option<String>,
}

#[derive(serde::Deserialize, Debug)]
struct LolRankResponse {
    #[serde(rename = "tier")]
    tier: Option<String>,
    #[serde(rename = "rank")]
    rank: Option<String>,
    #[serde(rename = "leaguePoints")]
    league_points: Option<i32>,
    #[serde(rename = "queueType")]
    queue_type: Option<String>,
}

// Valorant rank tier mapping
fn valorant_tier_to_name(tier: i32) -> &'static str {
    match tier {
        0 => "Unranked",
        1..=3 => "Iron",
        4..=6 => "Bronze",
        7..=9 => "Silver",
        10..=12 => "Gold",
        13..=15 => "Platinum",
        16..=18 => "Diamond",
        19..=21 => "Ascendant",
        22..=24 => "Immortal",
        25..=27 => "Radiant",
        _ => "Unknown",
    }
}

async fn fetch_valorant_rank(api_key: &str, username: &str) -> std::result::Result<String, String> {
    // Riot API: GET /val/ranked/v1/leaderboards/by-act/{actId} - but we need player PUUID first
    // For simplicity, we'll use the account API to get PUUID then rank
    // This is a simplified implementation - real implementation would need:
    // 1. Get PUUID from /riot/account/v1/accounts/by-riot-id/{gameName}/{tagLine}
    // 2. Get rank from /val/ranked/v1/get-player-rank/{puuid}

    // Parse username (expecting "GameName#TagLine" format)
    let parts: Vec<&str> = username.split('#').collect();
    if parts.len() != 2 {
        return Err("Username must be in format 'GameName#TagLine' for Valorant".to_string());
    }
    let game_name = parts[0];
    let tag_line = parts[1];

    let client = reqwest::Client::new();

    // Step 1: Get PUUID
    let account_url = format!(
        "https://americas.api.riotgames.com/riot/account/v1/accounts/by-riot-id/{}/{}",
        urlencoding::encode(game_name),
        urlencoding::encode(tag_line)
    );

    let account_response = client
        .get(&account_url)
        .header("X-Riot-Token", api_key)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch account: {}", e))?;

    if !account_response.status().is_success() {
        return Err(format!("Account API error: {}", account_response.status()));
    }

    let account_data: serde_json::Value = account_response.json().await.map_err(|e| e.to_string())?;
    let puuid = account_data["puuid"].as_str().ok_or("No PUUID found")?;

    // Step 2: Get Valorant rank
    let rank_url = format!("https://americas.api.riotgames.com/val/ranked/v1/get-player-rank/{}", puuid);
    let rank_response = client
        .get(&rank_url)
        .header("X-Riot-Token", api_key)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch rank: {}", e))?;

    if !rank_response.status().is_success() {
        return Err(format!("Rank API error: {}", rank_response.status()));
    }

    let rank_data: ValorantRankResponse = rank_response.json().await.map_err(|e| e.to_string())?;

    if let Some(queue_skills) = rank_data.queue_skills {
        if let Some(skill) = queue_skills.first() {
            if let Some(tier) = skill.competitive_tier {
                let tier_name = valorant_tier_to_name(tier);
                let division = ((tier - 1) % 3) + 1;
                if tier >= 25 {
                    return Ok(format!("{}", tier_name));
                } else if tier > 0 {
                    return Ok(format!("{} {}", tier_name, division));
                }
            }
        }
    }

    Ok("Unranked".to_string())
}

async fn fetch_lol_rank(api_key: &str, username: &str) -> std::result::Result<String, String> {
    // For LoL, username is typically "SummonerName#TagLine" or just "SummonerName"
    // We'll try to parse as Riot ID first
    let parts: Vec<&str> = username.split('#').collect();
    let (game_name, tag_line) = if parts.len() == 2 {
        (parts[0], parts[1])
    } else {
        // If no tagline, we can't use the account API easily
        // Fallback: try to search by summoner name (requires different endpoint)
        return Err("League of Legends username must be in format 'SummonerName#TagLine'".to_string());
    };

    let client = reqwest::Client::new();

    // Step 1: Get PUUID
    let account_url = format!(
        "https://americas.api.riotgames.com/riot/account/v1/accounts/by-riot-id/{}/{}",
        urlencoding::encode(game_name),
        urlencoding::encode(tag_line)
    );

    let account_response = client
        .get(&account_url)
        .header("X-Riot-Token", api_key)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch account: {}", e))?;

    if !account_response.status().is_success() {
        return Err(format!("Account API error: {}", account_response.status()));
    }

    let account_data: serde_json::Value = account_response.json().await.map_err(|e| e.to_string())?;
    let puuid = account_data["puuid"].as_str().ok_or("No PUUID found")?;

    // Step 2: Get LoL rank (need to determine region - default to NA1 for now)
    // In practice, you'd need to know the region or try multiple
    let regions = ["na1", "euw1", "eun1", "kr", "br1", "la1", "la2", "oc1", "tr1", "ru", "jp1"];

    for region in regions {
        let rank_url = format!("https://{}.api.riotgames.com/lol/league/v4/entries/by-puuid/{}", region, puuid);
        let rank_response = client
            .get(&rank_url)
            .header("X-Riot-Token", api_key)
            .send()
            .await;

        if let Ok(resp) = rank_response {
            if resp.status().is_success() {
                let rank_data: Vec<LolRankResponse> = resp.json().await.map_err(|e| e.to_string())?;

                // Find solo/duo queue (RANKED_SOLO_5x5)
                for entry in &rank_data {
                    if entry.tier.is_some() && entry.rank.is_some() {
                        let queue_type = entry.queue_type.as_deref().unwrap_or("");
                        if queue_type == "RANKED_SOLO_5x5" || queue_type == "RANKED_FLEX_SR" {
                            let tier = entry.tier.as_ref().unwrap_or(&String::new()).clone();
                            let rank = entry.rank.as_ref().unwrap_or(&String::new()).clone();
                            let lp = entry.league_points.unwrap_or(0);
                            return Ok(format!("{} {} {} LP", tier, rank, lp));
                        }
                    }
                }

                // If no solo/duo, return first ranked entry
                for entry in &rank_data {
                    if entry.tier.is_some() && entry.rank.is_some() {
                        let tier = entry.tier.as_ref().unwrap_or(&String::new()).clone();
                        let rank = entry.rank.as_ref().unwrap_or(&String::new()).clone();
                        let lp = entry.league_points.unwrap_or(0);
                        return Ok(format!("{} {} {} LP", tier, rank, lp));
                    }
                }
            }
        }
    }

    Ok("Unranked".to_string())
}

async fn fetch_ranks_for_account(account: &mut Account, api_key: &str) {
    // Fetch Valorant rank
    if account.valorant_rank.is_none() || account.rank_updated_at.map_or(true, |t| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - t > 300
    }) {
        if let Ok(rank) = fetch_valorant_rank(api_key, &account.username).await {
            account.valorant_rank = Some(rank);
        }
    }

    // Fetch LoL rank
    if account.lol_rank.is_none() || account.rank_updated_at.map_or(true, |t| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - t > 300
    }) {
        if let Ok(rank) = fetch_lol_rank(api_key, &account.username).await {
            account.lol_rank = Some(rank);
        }
    }

    account.rank_updated_at = Some(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
    );
}

// Get window dimensions
fn get_window_dimensions(hwnd: HWND) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_ok() {
            let width = rect.right - rect.left;
            let height = rect.bottom - rect.top;
            Some((rect.left, rect.top, width, height))
        } else {
            None
        }
    }
}

// Clear Riot Client cached session to force login screen
// Deletes %LocalAppData%\Riot Games\Riot Client\Data\RiotGamesPrivateSettings.yaml
fn clear_riot_cached_session() {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let settings_path = format!(
            "{}\\Riot Games\\Riot Client\\Data\\RiotGamesPrivateSettings.yaml",
            local_app_data
        );
        let path = std::path::Path::new(&settings_path);
        if path.exists() {
            // Backup instead of delete (safer)
            let backup_path = format!("{}.bak.{}", settings_path, std::process::id());
            if let Err(e) = std::fs::rename(path, &backup_path) {
                eprintln!("Warning: Failed to backup Riot cached session: {}", e);
                // Try delete as fallback
                let _ = std::fs::remove_file(path);
            } else {
                eprintln!("Backed up Riot cached session to: {}", backup_path);
            }
        }
    }
}

// ========== Session Snapshot for MFA Trust Preservation ==========
// Save current RiotGamesPrivateSettings.yaml to per-account session folder
fn save_riot_session_snapshot(account_id: u32) {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let source_path = format!(
            "{}\\Riot Games\\Riot Client\\Data\\RiotGamesPrivateSettings.yaml",
            local_app_data
        );
        let sessions_dir = format!("{}\\SwiftRiot\\sessions\\{}", local_app_data, account_id);
        let dest_path = format!("{}\\RiotGamesPrivateSettings.yaml", sessions_dir);

        if std::path::Path::new(&source_path).exists() {
            if let Err(e) = std::fs::create_dir_all(&sessions_dir) {
                eprintln!("Warning: Failed to create session dir: {}", e);
                return;
            }
            if let Err(e) = std::fs::copy(&source_path, &dest_path) {
                eprintln!("Warning: Failed to save session snapshot for account {}: {}", account_id, e);
            } else {
                eprintln!("Saved session snapshot for account {} to {}", account_id, dest_path);
            }
        }
    }
}

// Restore RiotGamesPrivateSettings.yaml from per-account session folder
fn restore_riot_session_snapshot(account_id: u32) -> bool {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let sessions_dir = format!("{}\\SwiftRiot\\sessions\\{}", local_app_data, account_id);
        let source_path = format!("{}\\RiotGamesPrivateSettings.yaml", sessions_dir);
        let dest_path = format!(
            "{}\\Riot Games\\Riot Client\\Data\\RiotGamesPrivateSettings.yaml",
            local_app_data
        );

        if std::path::Path::new(&source_path).exists() {
            // Ensure target directory exists
            if let Some(parent) = std::path::Path::new(&dest_path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = std::fs::copy(&source_path, &dest_path) {
                eprintln!("Warning: Failed to restore session snapshot for account {}: {}", account_id, e);
                return false;
            } else {
                eprintln!("Restored session snapshot for account {} from {}", account_id, source_path);
                return true;
            }
        }
    }
    false
}


// Terminate existing Riot processes to ensure a fresh login window
// Uses taskkill /F /T for elevated processes, then verifies all are gone
fn terminate_existing_riot_processes() {
    let target_processes = [
        "RiotClientServices.exe",
        "RiotClientUx.exe",
        "RiotClientUxRender.exe",
        "LeagueClient.exe",
        "VALORANT-Win64-Shipping.exe",
        "RiotClientElectron.exe",
    ];

    // First, use taskkill /F /T to forcefully terminate all Riot processes (handles elevated processes)
    let taskkill_cmd = format!(
        "taskkill /F /T {}",
        target_processes.iter().map(|p| format!("/IM {}", p)).collect::<Vec<_>>().join(" ")
    );

    eprintln!("Running: {}", taskkill_cmd);
    let output = std::process::Command::new("cmd")
        .args(["/C", &taskkill_cmd])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .output();

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            if !stdout.trim().is_empty() {
                eprintln!("taskkill stdout: {}", stdout);
            }
            if !stderr.trim().is_empty() {
                eprintln!("taskkill stderr: {}", stderr);
            }
        }
        Err(e) => {
            eprintln!("Failed to run taskkill: {}", e);
        }
    }

    // Wait and verify all Riot processes are gone (poll up to 5 seconds)
    for attempt in 1..=25 {
        let mut any_remaining = false;
        unsafe {
            let snapshot_result = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if let Ok(snapshot) = snapshot_result {
                let mut entry = PROCESSENTRY32W {
                    dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                    ..Default::default()
                };

                if Process32FirstW(snapshot, &mut entry).is_ok() {
                    loop {
                        let name = OsString::from_wide(&entry.szExeFile)
                            .to_string_lossy()
                            .to_lowercase();
                        for proc_name in &target_processes {
                            if name == proc_name.to_lowercase() {
                                any_remaining = true;
                                eprintln!("Process still running: {} (PID: {})", proc_name, entry.th32ProcessID);
                                break;
                            }
                        }
                        if any_remaining {
                            break;
                        }
                        if Process32NextW(snapshot, &mut entry).is_err() {
                            break;
                        }
                    }
                }
                let _ = windows::Win32::Foundation::CloseHandle(snapshot);
            }
        }

        if !any_remaining {
            eprintln!("All Riot processes terminated successfully");
            break;
        }

        if attempt == 25 {
            eprintln!("Warning: Some Riot processes may still be running after 5 seconds");
        } else {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

// Get full process executable path from HWND using QueryFullProcessImageNameW (most reliable)
fn get_process_path_from_hwnd(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }

        // Open with PROCESS_QUERY_LIMITED_INFORMATION for QueryFullProcessImageNameW
        let process_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
        let process_handle = match process_handle {
            Ok(h) => h,
            Err(_) => return None,
        };
        if process_handle.0.is_null() {
            return None;
        }

        // Use QueryFullProcessImageNameW for full path (more reliable than GetModuleFileNameExW)
        let mut buffer: Vec<u16> = vec![0; 4096];
        let mut size = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(process_handle, PROCESS_NAME_FORMAT(0), PWSTR(buffer.as_mut_ptr()), &mut size);
        let _ = windows::Win32::Foundation::CloseHandle(process_handle);

        if result.is_ok() && size > 0 {
            let path = OsString::from_wide(&buffer[..size as usize]).to_string_lossy().into_owned();
            eprintln!("  [ProcessPath] PID={} path='{}'", pid, path);
            return Some(path.to_lowercase());
        }
        None
    }
}

// Get process executable name from HWND (for logging)
fn get_process_name_from_hwnd(hwnd: HWND) -> Option<String> {
    get_process_path_from_hwnd(hwnd).and_then(|path| {
        std::path::Path::new(&path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
    })
}

// UI Automation-based visual login (runs on dedicated background thread with COM MTA)
// 1. Spawns RiotClientServices.exe with --force-renderer-accessibility
// 2. Polls for Riot Client window (GetWindowTextW contains "Riot Client" or class "Chrome_WidgetWin_1")
// 3. Uses UIA to find Edit controls (username=index 0, password=index 1)
// 4. Uses ValuePattern::set_value() to fill fields visibly, then clicks Sign In button
async fn launch_and_login(account: &Account, target: LaunchTarget, app: AppHandle) -> std::result::Result<(), String> {
    let client_path = get_riot_client_path(Some(&app)).ok_or_else(|| format!("Riot Client not found. Please install Riot Client to launch {}.", get_launch_target_name(target)))?;
    let username = account.username.clone();
    let password = account.password.clone();
    let launch_args = get_launch_args(target);
    let target_name = get_launch_target_name(target);
    let app_clone = app.clone();

    // Set launching flag to prevent SwiftRiot from auto-hiding on focus loss
    {
        let mut launching = APP_STATE.is_launching.lock().map_err(|e| e.to_string())?;
        *launching = true;
    }
    let _ = app_clone.emit("launch_status", serde_json::json!({
        "status": "launching",
        "message": format!("Opening {}...", target_name)
    }));

    // Terminate existing Riot processes to ensure a fresh login window
    terminate_existing_riot_processes();

    // Spawn Riot Client with --force-renderer-accessibility for UIA support
    let cmd = if launch_args.is_empty() {
        format!("{} --force-renderer-accessibility", client_path)
    } else {
        format!("{} {} --force-renderer-accessibility", client_path, launch_args)
    };

    {
        let startup_info = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            dwFlags: STARTF_USESHOWWINDOW,
            wShowWindow: SW_SHOW.0 as u16,
            ..Default::default()
        };
        let mut process_info = PROCESS_INFORMATION::default();
        let mut cmd_wide: Vec<u16> = cmd.encode_utf16().chain(Some(0)).collect();

        unsafe {
            let hr = CreateProcessW(
                None,
                Some(PWSTR(cmd_wide.as_mut_ptr())),
                None,
                None,
                false,
                PROCESS_CREATION_FLAGS(0),
                None,
                None,
                &startup_info,
                &mut process_info,
            );
            if hr.is_err() {
                let mut launching = APP_STATE.is_launching.lock().map_err(|e| e.to_string())?;
                *launching = false;
                return Err(format!("Failed to launch Riot Client: {:?}", hr));
            }
        }
    }

    // Wait for Riot Client window to appear and fill credentials via UIA on background thread
    let _ = app_clone.emit("launch_status", serde_json::json!({
        "status": "waiting_window",
        "message": "Waiting for Riot Client window..."
    }));

    // Run UIA automation on a dedicated thread (COM MTA)
    let username_clone = username.clone();
    let password_clone = password.clone();
    let app_for_thread = app_clone.clone();
    let target_for_thread = target;

    thread::spawn(move || {
        if let Err(e) = fill_credentials_uia(&username_clone, &password_clone, target_for_thread, &app_for_thread) {
            eprintln!("UIA credential fill failed: {}", e);
            let _ = app_for_thread.emit("launch_status", serde_json::json!({
                "status": "error",
                "message": format!("UIA login failed: {}", e)
            }));
        } else {
            eprintln!("UIA credential fill completed successfully");
        }
    });

    // Clear launching flag after spawning the background thread
    // (thread continues running independently)
    {
        let mut launching = APP_STATE.is_launching.lock().map_err(|e| e.to_string())?;
        *launching = false;
    }

    let _ = app_clone.emit("launch_status", serde_json::json!({
        "status": "completed",
        "message": "Login initiated"
    }));

    Ok(())
}

/// Fill credentials using PostMessageW clicks (no cursor movement) on a background thread
/// - Kills all Riot processes first (taskkill /F /T)
/// - If Riot Client already open (>400x400): bring to foreground, fill directly
/// - If not: spawn with --force-renderer-accessibility, wait for window + 1.2s
/// - HARD FOREGROUND GUARD: Abort immediately if GetForegroundWindow() != riot_hwnd
/// - Find Chrome_RenderWidgetHostHWND child for click target (fallback to riot_hwnd)
/// - PostMessageW click at (client_w * 0.14, client_h * 0.30) -> fill Username -> wait 150ms
/// - PostMessageW click at (client_w * 0.14, client_h * 0.39) -> fill Password -> wait 150ms -> VK_RETURN
fn fill_credentials_uia(username: &str, password: &str, target: LaunchTarget, app: &AppHandle) -> std::result::Result<(), String> {
    use std::time::Duration;

    // Initialize COM for this thread (MTA)
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }

    write_launch_log(&format!("fill_credentials_uia started: username_len={}, password_len={}, target={:?}", username.len(), password.len(), target));
    if password.is_empty() {
        write_launch_log("ERROR: Password is empty!");
    }

    // First, check if a visible Riot Client window already exists (>400x400)
    let mut existing_hwnd: Option<HWND> = None;
    if let Some(hwnd) = find_riot_client_window() {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut rect).ok(); }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let is_visible = unsafe { IsWindowVisible(hwnd).as_bool() };
        if width > 400 && height > 400 && is_visible {
            existing_hwnd = Some(hwnd);
            write_launch_log(&format!("Found existing Riot Client window: hwnd={:?} {}x{}", hwnd, width, height));
        }
    }

    let hwnd = if let Some(hwnd) = existing_hwnd {
        // Bring existing window to foreground
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
        thread::sleep(Duration::from_millis(300));
        hwnd
    } else {
        // No existing window - kill processes, spawn fresh (no cache clear - session snapshot handles it)
        terminate_existing_riot_processes();
        thread::sleep(Duration::from_millis(400));

        // Spawn Riot Client with proper launch args for the target
        let client_path = get_riot_client_path(None).ok_or("Riot Client not found")?;
        let launch_args = get_launch_args(target);
        let cmd = format!("{} {}", client_path, launch_args).trim().to_string();

        let startup_info = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            dwFlags: STARTF_USESHOWWINDOW,
            wShowWindow: SW_SHOW.0 as u16,
            ..Default::default()
        };
        let mut process_info = PROCESS_INFORMATION::default();
        let mut cmd_wide: Vec<u16> = cmd.encode_utf16().chain(Some(0)).collect();

        unsafe {
            let hr = CreateProcessW(
                None,
                Some(PWSTR(cmd_wide.as_mut_ptr())),
                None,
                None,
                false,
                PROCESS_CREATION_FLAGS(0),
                None,
                None,
                &startup_info,
                &mut process_info,
            );
            if hr.is_err() {
                return Err(format!("Failed to launch Riot Client: {:?}", hr));
            }
        }

        // Poll for Riot Client window (up to 25 seconds, every 250ms = 100 attempts)
        // Fresh Riot Client cold starts after taskkill take ~10-15s
        let mut riot_hwnd: Option<HWND> = None;
        for attempt in 1..=100 {
            if let Some(hwnd) = find_riot_client_window() {
                let mut rect = RECT::default();
                unsafe { GetWindowRect(hwnd, &mut rect).ok(); }
                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;
                let is_visible = unsafe { IsWindowVisible(hwnd).as_bool() };
                if width > 300 && height > 300 && is_visible {
                    riot_hwnd = Some(hwnd);
                    write_launch_log(&format!("Found new Riot Client window: hwnd={:?} {}x{}", hwnd, width, height));
                    break;
                }
            }
            if attempt % 20 == 0 { // Every ~5 seconds
                let _ = app.emit("launch_status", serde_json::json!({
                    "status": "waiting_window",
                    "message": format!("Waiting for Riot Client window... ({}s)", attempt / 4)
                }));
            }
            thread::sleep(Duration::from_millis(250));
        }

        let hwnd = riot_hwnd.ok_or("Timeout waiting for Riot Client window")?;

        // Wait 1.2s for login form to render after window appears
        thread::sleep(Duration::from_millis(1200));
        hwnd
    };

    // ========== FORCE FOREGROUND FOCUS (AttachThreadInput) ==========
    // Windows ignores plain SetForegroundWindow when another app is active.
    // Attach our thread to the foreground thread, then force focus.
    unsafe {
        write_launch_log(&format!("Forcing foreground focus on hwnd={:?}...", hwnd));

        // Get foreground window and its thread
        let foreground_hwnd = GetForegroundWindow();
        let foreground_thread_id = GetWindowThreadProcessId(foreground_hwnd, None);
        let our_thread_id = GetCurrentThreadId();

        // Attach our thread input to foreground thread
        let attached = AttachThreadInput(our_thread_id, foreground_thread_id, true);
        if attached.as_bool() {
            write_launch_log(&format!("Attached thread input (our={}, foreground={})", our_thread_id, foreground_thread_id));
        } else {
            write_launch_log("AttachThreadInput failed (may already be attached or permission issue)");
        }

        // Restore, bring to top, set foreground
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = BringWindowToTop(hwnd);
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let result = SetForegroundWindow(hwnd);
        write_launch_log(&format!("SetForegroundWindow result: {:?}", result.as_bool()));

        // Detach
        let _ = AttachThreadInput(our_thread_id, foreground_thread_id, false);
        write_launch_log("Detached thread input");
    }

    // Poll is_foreground_riot_window() for up to 3 seconds (30 × 100ms)
    let mut guard_passed = false;
    for attempt in 1..=30 {
        if unsafe { is_foreground_riot_window() } {
            guard_passed = true;
            write_launch_log(&format!("Foreground guard passed on attempt {} (hwnd={:?})", attempt, hwnd));
            break;
        }
        write_launch_log(&format!("Foreground guard check attempt {} failed, retrying...", attempt));
        thread::sleep(Duration::from_millis(100));
    }
    if !guard_passed {
        let foreground = unsafe { GetForegroundWindow() };
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(foreground, Some(&mut pid)); }
        let foreground_exe = unsafe { get_riot_process_name(foreground).unwrap_or_else(|| "unknown".to_string()) };
        write_launch_log(&format!("ABORT: Foreground guard failed after 3s - foreground hwnd={:?}, pid={}, exe={}", foreground, pid, foreground_exe));
        return Err(format!("Hard foreground guard failed: Foreground window is not a Riot Client process (foreground hwnd={:?}, pid={}, exe={}). Aborting to prevent typing into wrong window.", foreground, pid, foreground_exe));
    }

    // ========== WAIT FOR LOGIN FORM RENDER ==========
    write_launch_log("Waiting 2.5s for login form to render...");
    thread::sleep(Duration::from_millis(2500));

    // Final foreground verification before typing
    if !unsafe { is_foreground_riot_window() } {
        let foreground = unsafe { GetForegroundWindow() };
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(foreground, Some(&mut pid)); }
        let foreground_exe = unsafe { get_riot_process_name(foreground).unwrap_or_else(|| "unknown".to_string()) };
        write_launch_log(&format!("ABORT: Lost foreground before typing - hwnd={:?}, pid={}, exe={}", foreground, pid, foreground_exe));
        return Err(format!("Lost foreground before typing (foreground hwnd={:?}, pid={}, exe={})", foreground, pid, foreground_exe));
    }

    // ========== TYPE USERNAME -> TAB -> PASSWORD -> ENTER ==========
    write_launch_log("Typing username...");
    // Clear and fill username (assumes username field is already focused by Riot Client)
    send_ctrl_a_backspace()?;
    type_text_via_sendinput(username)?;
    write_launch_log("Typed username");
    thread::sleep(Duration::from_millis(150));

    // HARD FOREGROUND GUARD before Tab - verify it's a Riot window (any HWND)
    let foreground_before_tab = unsafe { GetForegroundWindow() };
    if !unsafe { is_foreground_riot_window() } {
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(foreground_before_tab, Some(&mut pid)); }
        let foreground_exe = unsafe { get_riot_process_name(foreground_before_tab).unwrap_or_else(|| "unknown".to_string()) };
        write_launch_log(&format!("ABORT: Lost foreground before Tab - hwnd={:?}, pid={}, exe={}", foreground_before_tab, pid, foreground_exe));
        return Err(format!("Foreground window is not a Riot Client process (hwnd={:?}, pid={}, exe={})", foreground_before_tab, pid, foreground_exe));
    }
    if foreground_before_tab != hwnd {
        write_launch_log(&format!("Foreground changed to different Riot window before Tab: target={:?}, actual={:?}", hwnd, foreground_before_tab));
    }
    write_launch_log(&format!("Foreground verified before Tab: hwnd={:?}", foreground_before_tab));

    // Send VK_TAB to move to password field
    write_launch_log("Sending VK_TAB...");
    unsafe {
        let mut inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_TAB,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYDOWN,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_TAB,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        let result = SendInput(&mut inputs, std::mem::size_of::<INPUT>() as i32);
        write_launch_log(&format!("SendInput VK_TAB returned: {} (expected 2)", result));
    }
    thread::sleep(Duration::from_millis(150));

    // HARD FOREGROUND GUARD before password - verify it's a Riot window (any HWND)
    let foreground_before_pwd = unsafe { GetForegroundWindow() };
    if !unsafe { is_foreground_riot_window() } {
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(foreground_before_pwd, Some(&mut pid)); }
        let foreground_exe = unsafe { get_riot_process_name(foreground_before_pwd).unwrap_or_else(|| "unknown".to_string()) };
        write_launch_log(&format!("ABORT: Lost foreground before password - hwnd={:?}, pid={}, exe={}", foreground_before_pwd, pid, foreground_exe));
        return Err(format!("Foreground window is not a Riot Client process (hwnd={:?}, pid={}, exe={})", foreground_before_pwd, pid, foreground_exe));
    }
    if foreground_before_pwd != hwnd {
        write_launch_log(&format!("Foreground changed to different Riot window before password: target={:?}, actual={:?}", hwnd, foreground_before_pwd));
    }
    write_launch_log(&format!("Foreground verified before password: hwnd={:?}", foreground_before_pwd));

    write_launch_log("Typing password...");
    // Clear and fill password
    send_ctrl_a_backspace()?;
    type_text_via_sendinput(password)?;
    write_launch_log("Typed password");
    thread::sleep(Duration::from_millis(200));

    // HARD FOREGROUND GUARD before Enter - verify it's a Riot window (any HWND)
    let foreground_before_enter = unsafe { GetForegroundWindow() };
    if !unsafe { is_foreground_riot_window() } {
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(foreground_before_enter, Some(&mut pid)); }
        let foreground_exe = unsafe { get_riot_process_name(foreground_before_enter).unwrap_or_else(|| "unknown".to_string()) };
        write_launch_log(&format!("ABORT: Lost foreground before Enter - hwnd={:?}, pid={}, exe={}", foreground_before_enter, pid, foreground_exe));
        return Err(format!("Foreground window is not a Riot Client process (hwnd={:?}, pid={}, exe={})", foreground_before_enter, pid, foreground_exe));
    }
    if foreground_before_enter != hwnd {
        write_launch_log(&format!("Foreground changed to different Riot window before Enter: target={:?}, actual={:?}", hwnd, foreground_before_enter));
    }
    write_launch_log(&format!("Foreground verified before Enter: hwnd={:?}", foreground_before_enter));

    // Send VK_RETURN to submit
    write_launch_log("Sending VK_RETURN...");
    unsafe {
        let mut inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_RETURN,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYDOWN,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_RETURN,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        let result = SendInput(&mut inputs, std::mem::size_of::<INPUT>() as i32);
        write_launch_log(&format!("SendInput VK_RETURN returned: {} (expected 2)", result));
    }
    write_launch_log("Sent VK_RETURN - login submitted");

    // ========== SUBMIT ==========
    // HARD FOREGROUND GUARD: Check before pressing Enter
    if !unsafe { is_foreground_riot_window() } {
        let foreground = unsafe { GetForegroundWindow() };
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(foreground, Some(&mut pid)); }
        return Err(format!("Hard foreground guard failed before Enter: Foreground is not Riot process (hwnd={:?}, pid={}). Aborting.", foreground, pid));
    }

    press_enter()?;
    write_launch_log("Pressed Enter to submit");

    Ok(())
}

/// Find Chrome_RenderWidgetHostHWND child window for PostMessageW clicks
fn find_render_widget_host(parent_hwnd: HWND) -> Option<HWND> {
    unsafe {
        let mut result: Option<HWND> = None;
        EnumChildWindows(Some(parent_hwnd), Some(enum_child_proc), LPARAM(&mut result as *mut _ as isize)).ok();
        result
    }
}

unsafe extern "system" fn enum_child_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let result_ptr = lparam.0 as *mut Option<HWND>;

    let mut class_buf = [0u16; 256];
    let class_len = GetClassNameW(hwnd, &mut class_buf);
    if class_len > 0 {
        let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);
        if class_name == "Chrome_RenderWidgetHostHWND" {
            *result_ptr = Some(hwnd);
            return BOOL(0); // Stop enumeration
        }
    }
    BOOL(1) // Continue
}

/// Send click via PostMessageW (no cursor movement)
fn post_message_click(hwnd: HWND, client_x: i32, client_y: i32) -> std::result::Result<(), String> {
    let lparam_val = ((client_y << 16) | (client_x & 0xFFFF)) as isize;
    let lparam = LPARAM(lparam_val);

    unsafe {
        // WM_LBUTTONDOWN
        PostMessageW(Some(hwnd), WM_LBUTTONDOWN, WPARAM(MK_LBUTTON as usize), lparam);
        // WM_LBUTTONUP
        PostMessageW(Some(hwnd), WM_LBUTTONUP, WPARAM(0), lparam);
    }
    Ok(())
}

/// Send Ctrl+A then Backspace to clear field
fn send_ctrl_a_backspace() -> std::result::Result<(), String> {
    let inputs = [
        // Ctrl down
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0x11), // VK_CONTROL
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYDOWN,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        },
        // A down
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0x41), // 'A'
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYDOWN,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        },
        // A up
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0x41),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        },
        // Ctrl up
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0x11),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        },
        // Backspace down
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0x08), // VK_BACK
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYDOWN,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        },
        // Backspace up
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0x08),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        },
    ];

    unsafe {
        let result = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        if result != inputs.len() as u32 {
            return Err(format!("SendInput Ctrl+A+Backspace failed: {} of {}", result, inputs.len()));
        }
    }
    Ok(())
}

/// Focus an Edit control via UIA and fill with text (with Ctrl+A+Backspace clear)
fn focus_and_fill_edit_uia(edit: &UIElement, text: &str) -> std::result::Result<(), String> {
    // Try to set focus first
    let _ = edit.set_focus();
    thread::sleep(Duration::from_millis(50));

    // Clear with Ctrl+A+Backspace
    send_ctrl_a_backspace()?;
    thread::sleep(Duration::from_millis(50));

    // Try UIValuePattern first (instant, no keystrokes)
    if let Ok(pattern) = edit.get_pattern::<UIValuePattern>() {
        pattern.set_value(text)
            .map_err(|e| format!("UIValuePattern::set_value failed: {:?}", e))?;
        return Ok(());
    }

    // Fallback: use SendInput to type the text
    type_text_via_sendinput(text)
}

/// Find all visible enabled Edit controls in a window element, sorted by top coordinate
fn find_sorted_edit_controls(window: &UIElement, automation: &UIAutomation) -> std::result::Result<Vec<UIElement>, String> {
    // Use ControlType property (UIA_ControlTypePropertyId = 30003)
    let condition = automation.create_property_condition(
        UIProperty::ControlType,
        Variant::from(ControlType::Edit as i32),
        Some(PropertyConditionFlags::None)
    ).map_err(|e| format!("Failed to create condition: {:?}", e))?;

    let elements = window.find_all(TreeScope::Subtree, &condition)
        .map_err(|e| format!("Failed to find Edit controls: {:?}", e))?;

    let mut visible_edits = Vec::new();
    for element in elements {
        // Check if enabled and not offscreen
        let enabled = element.get_property_value(UIProperty::IsEnabled)
            .ok()
            .and_then(|v| v.try_into().ok())
            .unwrap_or(false);

        let offscreen = element.get_property_value(UIProperty::IsOffscreen)
            .ok()
            .and_then(|v| v.try_into().ok())
            .unwrap_or(true);

        if enabled && !offscreen {
            // Get bounding rect to filter by size and get top coordinate
            if let Some(rect) = get_element_bounding_rect(&element) {
                if rect.2 > 50 && rect.3 > 15 { // width > 50, height > 15
                    visible_edits.push((rect.1, element)); // (top, element)
                }
            }
        }
    }

    // Sort by top coordinate (top-to-bottom)
    visible_edits.sort_by_key(|(top, _)| *top);

    Ok(visible_edits.into_iter().map(|(_, e)| e).collect())
}

/// Get element bounding rectangle (left, top, width, height)
fn get_element_bounding_rect(element: &UIElement) -> Option<(i32, i32, i32, i32)> {
    // UIA_BoundingRectanglePropertyId = 30001
    let variant = element.get_property_value(UIProperty::BoundingRectangle).ok()?;
    // Try to extract as array of f64 from Variant
    if let Ok(value) = TryInto::<uiautomation::variants::Value>::try_into(variant) {
        if let uiautomation::variants::Value::ArrayR8(data) = value {
            if data.len() >= 4 {
                return Some((data[0] as i32, data[1] as i32, data[2] as i32, data[3] as i32));
            }
        }
    }
    None
}

/// Type text using Windows SendInput API
fn type_text_via_sendinput(text: &str) -> std::result::Result<(), String> {
    let mut inputs = Vec::new();
    for ch in text.chars() {
        // Key down
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: ch as u16,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        });
        // Key up
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: ch as u16,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        });
    }

    unsafe {
        let result = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        if result != inputs.len() as u32 {
            return Err(format!("SendInput failed: typed {} of {} chars", result, inputs.len()));
        }
    }
    Ok(())
}

/// Press Enter key
fn press_enter() -> std::result::Result<(), String> {
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0x0D), // VK_RETURN
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYDOWN,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0x0D),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                }
            }
        },
    ];

    unsafe {
        let result = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        if result != inputs.len() as u32 {
            return Err(format!("SendInput Enter failed: {} of {}", result, inputs.len()));
        }
    }
    Ok(())
}

/// Find Riot Client main window by verifying process executable name
/// Only accepts windows belonging to RiotClientUx.exe, RiotClientUxRender.exe, or RiotClientServices.exe
fn find_riot_client_window() -> Option<HWND> {
    unsafe {
        let mut result: Option<HWND> = None;

        EnumWindows(Some(enum_window_proc), LPARAM(&mut result as *mut _ as isize)).ok();

        result
    }
}

/// Check if a window handle belongs to a Riot Client process
/// Returns process executable name (lowercase) if it's a Riot process (contains "riotclient"), None otherwise
unsafe fn get_riot_process_name(hwnd: HWND) -> Option<String> {
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }

    // Open with PROCESS_QUERY_LIMITED_INFORMATION for QueryFullProcessImageNameW
    let process_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
    let process_handle = match process_handle {
        Ok(h) => h,
        Err(_) => return None,
    };
    if process_handle.0.is_null() {
        return None;
    }

    // Use QueryFullProcessImageNameW for full path
    let mut buffer: Vec<u16> = vec![0; 4096];
    let mut size = buffer.len() as u32;
    let result = QueryFullProcessImageNameW(process_handle, PROCESS_NAME_FORMAT(0), PWSTR(buffer.as_mut_ptr()), &mut size);
    let _ = windows::Win32::Foundation::CloseHandle(process_handle);

    if result.is_ok() && size > 0 {
        let path = OsString::from_wide(&buffer[..size as usize]).to_string_lossy().into_owned();
        let path_lower = path.to_lowercase();
        // Extract just the filename
        if let Some(filename) = std::path::Path::new(&path_lower).file_name() {
            let filename_str = filename.to_string_lossy().into_owned();
            // Accept any process name containing "riotclient" (e.g., riotclientux.exe, riotclientservices.exe, etc.)
            // Also accept "riot client.exe" (with space) which is the actual Riot Client process name
            if filename_str.contains("riotclient") || filename_str.contains("riot client") {
                eprintln!("Found Riot window: hwnd={:?} pid={} process={}", hwnd, pid, filename_str);
                return Some(filename_str);
            } else {
                eprintln!("Rejected non-Riot window: hwnd={:?} pid={} process={}", hwnd, pid, filename_str);
            }
        }
    }
    None
}

/// Check if the current foreground window belongs to a Riot Client process
/// Returns true if foreground process name contains "riotclient"
unsafe fn is_foreground_riot_window() -> bool {
    let foreground = GetForegroundWindow();
    if foreground.0.is_null() {
        return false;
    }
    get_riot_process_name(foreground).is_some()
}

/// Check if a window is a Riot Client window by process name OR window title
/// Returns true if process name contains "riotclient" OR window title equals "Riot Client"
unsafe fn is_riot_client_window(hwnd: HWND) -> bool {
    // Check process name first
    if get_riot_process_name(hwnd).is_some() {
        return true;
    }
    // Fallback: check window title
    let mut title_buf = [0u16; 512];
    let title_len = GetWindowTextW(hwnd, &mut title_buf);
    if title_len > 0 {
        let title = String::from_utf16_lossy(&title_buf[..title_len as usize]);
        if title == "Riot Client" {
            eprintln!("Matched Riot Client by window title: hwnd={:?}", hwnd);
            return true;
        }
    }
    false
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let result_ptr = lparam.0 as *mut Option<HWND>;

    // Check if window is visible
    if IsWindowVisible(hwnd).as_bool() {
        // Get window dimensions
        let mut rect = RECT::default();
        windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rect).ok();
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;

        // Must be reasonably sized (lowered threshold to 300x300)
        if width > 300 && height > 300 {
            // Check if Riot Client by process name (contains "riotclient") OR window title
            if is_riot_client_window(hwnd) {
                *result_ptr = Some(hwnd);
                return BOOL(0); // Stop enumeration
            }
        }
    }

    BOOL(1) // Continue enumeration
}

#[tauri::command]
async fn get_accounts() -> std::result::Result<Vec<Account>, String> {
    eprintln!("get_accounts: Called");
    let accounts = APP_STATE.accounts.lock().map_err(|e| {
        eprintln!("get_accounts: Lock failed: {}", e);
        e.to_string()
    })?;
    let result: Vec<Account> = accounts.iter().map(|a| Account {
        id: a.id,
        label: a.label.clone(),
        username: a.username.clone(),
        password: String::new(),
        active: a.active,
        ..Default::default()
    }).collect();
    eprintln!("get_accounts: Returning {} accounts", result.len());
    Ok(result)
}

#[tauri::command]
async fn get_launch_target() -> std::result::Result<LaunchTarget, String> {
    eprintln!("get_launch_target: Called");
    let target = APP_STATE.launch_target.lock().map_err(|e| e.to_string())?;
    eprintln!("get_launch_target: Returning {:?}", *target);
    Ok(*target)
}

#[tauri::command]
async fn set_launch_target(target: LaunchTarget) -> std::result::Result<(), String> {
    eprintln!("set_launch_target: Called with {:?}", target);
    let mut current = APP_STATE.launch_target.lock().map_err(|e| e.to_string())?;
    *current = target;
    eprintln!("set_launch_target: Set to {:?}", *current);
    Ok(())
}

#[tauri::command]
async fn get_is_launching() -> std::result::Result<bool, String> {
    let launching = APP_STATE.is_launching.lock().map_err(|e| e.to_string())?;
    Ok(*launching)
}

#[tauri::command]
async fn set_is_launching(launching: bool) -> std::result::Result<(), String> {
    let mut current = APP_STATE.is_launching.lock().map_err(|e| e.to_string())?;
    *current = launching;
    eprintln!("set_is_launching: Set to {}", launching);
    Ok(())
}

#[tauri::command]
async fn resize_window_anchored(window: tauri::WebviewWindow, logical_height: f64) -> std::result::Result<(), String> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOZORDER,
        GetWindowLongW, GWL_STYLE, GWL_EXSTYLE,
        AdjustWindowRectEx, WINDOW_STYLE, WINDOW_EX_STYLE,
    };

    let hwnd = window.hwnd().map_err(|e| format!("Failed to get hwnd: {}", e))?;

    // Get scale factor
    let scale_factor = window.scale_factor().map_err(|e| format!("Failed to get scale factor: {}", e))?;

    // Fixed logical width = 340
    const LOGICAL_WIDTH: f64 = 340.0;
    let phys_w = (LOGICAL_WIDTH * scale_factor).round() as i32;

    // Clamp logical height + 16px safety buffer for window frame insets
    let min_height = 180.0;
    let target_logical_h = (logical_height + 16.0).clamp(min_height, 1000.0);
    let mut phys_h = (target_logical_h * scale_factor).round() as i32;

    // Get window styles to calculate correct outer rect from client rect
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) as u32 };
    let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 };

    // AdjustWindowRectEx: convert desired client rect -> outer window rect
    let mut rect = RECT { left: 0, top: 0, right: phys_w, bottom: phys_h };
    unsafe {
        AdjustWindowRectEx(
            &mut rect,
            WINDOW_STYLE(style),
            false,
            WINDOW_EX_STYLE(ex_style),
        );
    }
    phys_h = rect.bottom - rect.top;

    // Calculate position near tray icons using same logic as get_taskbar_position
    let (phys_x, phys_y) = calculate_tray_anchored_position(phys_w, phys_h, scale_factor)?;

    // Atomic SetWindowPos - window anchored to tray area, grows/shrinks upward
    let result = unsafe {
        SetWindowPos(
            HWND(hwnd.0 as *mut _),
            Some(HWND_TOPMOST),
            phys_x,
            phys_y,
            phys_w,
            phys_h,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
    };
    if result.is_err() {
        return Err("SetWindowPos failed".to_string());
    }

    eprintln!("[resize] tray-anchored: logical_h={:.1} (+16 buffer), phys_w={}, phys_h={}, phys_x={}, phys_y={}, scale={:.2}",
        logical_height, phys_w, phys_h, phys_x, phys_y, scale_factor);

    Ok(())
}

fn calculate_tray_anchored_position(phys_w: i32, phys_h: i32, scale_factor: f64) -> std::result::Result<(i32, i32), String> {
    use windows::Win32::Foundation::{HWND, RECT, POINT};
    use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETTASKBARPOS, APPBARDATA};
    use windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics;
    use windows::Win32::UI::WindowsAndMessaging::SYSTEM_METRICS_INDEX;

    unsafe {
        // Get taskbar position and size
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: HWND::default(),
            uCallbackMessage: 0,
            uEdge: 0,
            rc: RECT::default(),
            lParam: LPARAM(0),
        };

        let result = SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd);
        if result == 0 {
            return Err("Failed to get taskbar position".to_string());
        }

        let height = abd.rc.bottom - abd.rc.top;
        let width = abd.rc.right - abd.rc.left;

        let screen_width = GetSystemMetrics(SYSTEM_METRICS_INDEX(0));
        let screen_height = GetSystemMetrics(SYSTEM_METRICS_INDEX(1));

        // Margin from tray area (4px logical)
        let margin = (4.0 * scale_factor).round() as i32;

        // Position window near tray icons (right side of taskbar on horizontal, bottom on vertical)
        let (phys_x, phys_y) = if height > width {
            // Vertical taskbar (left or right) - tray at bottom
            let phys_y = abd.rc.bottom - phys_h - margin;
            if abd.rc.left == 0 {
                // Left side - position window to the right of taskbar
                (abd.rc.right + margin, phys_y)
            } else {
                // Right side - position window to the left of taskbar
                (abd.rc.left - phys_w - margin, phys_y)
            }
        } else {
            // Horizontal taskbar (top or bottom) - tray on right side
            let tray_area_width = (200.0 * scale_factor).round() as i32; // Approximate tray icon area width
            let phys_x = abd.rc.right - tray_area_width - phys_w - margin;
            if abd.rc.top == 0 {
                // Top taskbar - position window below taskbar near tray
                (phys_x.max(margin), abd.rc.bottom + margin)
            } else {
                // Bottom taskbar (most common) - position window ABOVE taskbar near tray
                (phys_x.max(margin), abd.rc.top - phys_h - margin)
            }
        };

        Ok((phys_x, phys_y))
    }
}

#[tauri::command]
async fn get_riot_api_key() -> std::result::Result<Option<String>, String> {
    let key = APP_STATE.riot_api_key.lock().map_err(|e| e.to_string())?;
    Ok(key.clone())
}

#[tauri::command]
async fn set_riot_api_key(key: Option<String>, app: AppHandle) -> std::result::Result<(), String> {
    let mut current = APP_STATE.riot_api_key.lock().map_err(|e| e.to_string())?;
    *current = key.clone();

    // Save to store
    let store = app.store("settings.json").map_err(|e| format!("Failed to open store: {}", e))?;
    if let Some(k) = &key {
        store.set("riot_api_key", serde_json::to_value(k).map_err(|e| e.to_string())?);
    } else {
        store.delete("riot_api_key");
    }
    store.save().map_err(|e| format!("Failed to save store: {}", e))?;

    Ok(())
}

#[tauri::command]
async fn fetch_account_ranks(id: u32, app: AppHandle) -> std::result::Result<(), String> {
    // Get API key
    let api_key = {
        let key = APP_STATE.riot_api_key.lock().map_err(|e| e.to_string())?;
        key.clone()
    };

    let api_key = match api_key {
        Some(k) => k,
        None => return Err("No Riot API key configured".to_string()),
    };

    // Get account data (clone to avoid holding lock across await)
    let account_data = {
        let accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
        accounts.iter().find(|a| a.id == id).cloned()
    };

    if let Some(mut account) = account_data {
        fetch_ranks_for_account(&mut account, &api_key).await;

        // Update in the main accounts list
        let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
        if let Some(existing) = accounts.iter_mut().find(|a| a.id == id) {
            existing.valorant_rank = account.valorant_rank;
            existing.lol_rank = account.lol_rank;
            existing.rank_updated_at = account.rank_updated_at;
        }
        save_accounts(&accounts, &app)?;
        Ok(())
    } else {
        Err("Account not found".to_string())
    }
}

#[tauri::command]
async fn fetch_all_ranks(app: AppHandle) -> std::result::Result<(), String> {
    // Get API key
    let api_key = {
        let key = APP_STATE.riot_api_key.lock().map_err(|e| e.to_string())?;
        key.clone()
    };

    let api_key = match api_key {
        Some(k) => k,
        None => return Err("No Riot API key configured".to_string()),
    };

    // Clone all accounts to avoid holding lock across await
    let accounts_data = {
        let accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
        accounts.clone()
    };

    // Fetch ranks for all accounts
    let mut updated_accounts = Vec::new();
    for mut account in accounts_data {
        fetch_ranks_for_account(&mut account, &api_key).await;
        updated_accounts.push(account);
    }

    // Update main accounts list
    let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
    for updated in updated_accounts {
        if let Some(existing) = accounts.iter_mut().find(|a| a.id == updated.id) {
            existing.valorant_rank = updated.valorant_rank;
            existing.lol_rank = updated.lol_rank;
            existing.rank_updated_at = updated.rank_updated_at;
        }
    }
    save_accounts(&accounts, &app)?;
    Ok(())
}

#[tauri::command]
async fn add_account(new_account: NewAccount, app: AppHandle) -> std::result::Result<Account, String> {
    let mut next_id = APP_STATE.next_id.lock().map_err(|e| format!("Lock next_id failed: {}", e))?;
    let mut accounts = APP_STATE.accounts.lock().map_err(|e| format!("Lock accounts failed: {}", e))?;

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

    if account.active {
        for acc in accounts.iter_mut() {
            acc.active = false;
        }
    }

    accounts.push(account.clone());
    eprintln!("Attempting to save {} accounts", accounts.len());
    save_accounts(&accounts, &app).map_err(|e| {
        eprintln!("Save failed: {}", e);
        format!("Save failed: {}", e)
    })?;
    eprintln!("Account added: id={}, label={}", account.id, account.label);
    Ok(account)
}

#[tauri::command]
async fn update_account(account: Account, app: AppHandle) -> std::result::Result<Account, String> {
    let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
    if let Some(idx) = accounts.iter().position(|a| a.id == account.id) {
        accounts[idx] = account.clone();
        save_accounts(&accounts, &app)?;
        Ok(account)
    } else {
        Err("Account not found".to_string())
    }
}


#[tauri::command]
async fn delete_account(id: u32, app: AppHandle) -> std::result::Result<(), String> {
    let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
    let was_active = accounts.iter().find(|a| a.id == id).map(|a| a.active).unwrap_or(false);
    accounts.retain(|a| a.id != id);
    if was_active && !accounts.is_empty() {
        accounts[0].active = true;
    }
    save_accounts(&accounts, &app)?;
    Ok(())
}

#[tauri::command]
async fn launch_account(id: u32, target: Option<LaunchTarget>, app: AppHandle) -> std::result::Result<(), String> {
    // Set clicked account as active, update last_used_at, and determine launch target
    // Priority: 1. UI dropdown selection (passed as parameter), 2. Per-account preference, 3. Global default
    let (target, previous_active_id) = {
        let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;

        // Find previously active account (for session snapshot save)
        let previous_active_id = accounts.iter().find(|a| a.active).map(|a| a.id);

        // Determine launch target with priority: UI selection > per-account > global
        let resolved_target = target.unwrap_or_else(|| {
            // No UI selection passed, use per-account or global
            if let Some(account) = accounts.iter().find(|a| a.id == id) {
                account.preferred_launch_via.unwrap_or_else(|| {
                    *APP_STATE.launch_target.lock().map_err(|e| e.to_string()).unwrap()
                })
            } else {
                *APP_STATE.launch_target.lock().map_err(|e| e.to_string()).unwrap()
            }
        });

        // Update active state and last_used_at for the clicked account
        if let Some(account) = accounts.iter_mut().find(|a| a.id == id) {
            account.active = true;
            account.last_used_at = Some(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
            );
        }

        // Deactivate other accounts
        for acc in accounts.iter_mut() {
            if acc.id != id {
                acc.active = false;
            }
        }

        save_accounts(&accounts, &app)?;
        (resolved_target, previous_active_id)
    };

    // Save session snapshot for previously active account (before switching)
    if let Some(prev_id) = previous_active_id {
        if prev_id != id {
            save_riot_session_snapshot(prev_id);
        }
    }

    // Restore session snapshot for the account being launched
    restore_riot_session_snapshot(id);

    let accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;

    if let Some(account) = accounts.iter().find(|a| a.id == id) {
        let account = account.clone();
        let app_clone = app.clone();

        tokio::spawn(async move {
            let app_for_error = app_clone.clone();
            if let Err(e) = launch_and_login(&account, target, app_clone).await {
                eprintln!("Launch failed: {}", e);
                let _ = app_for_error.emit("launch_status", serde_json::json!({
                    "status": "error",
                    "message": format!("Launch failed: {}", e)
                }));
            }
        });
        Ok(())
    } else {
        Err("Account not found".to_string())
    }
}

#[derive(serde::Serialize, serde::Deserialize, Debug)]
struct StoredAccount {
    id: u32,
    label: String,
    username: String,
    #[serde(default)]
    encrypted_password: String,           // DPAPI-encrypted password
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preferred_launch_via: Option<LaunchTarget>, // Per-account launch preference
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_used_at: Option<u64>,            // Unix timestamp of last use
    active: bool,
}

fn save_accounts(accounts: &[Account], app: &AppHandle) -> std::result::Result<(), String> {
    let store = app.store("accounts.json").map_err(|e| format!("Failed to open store: {}", e))?;
    let stored: Vec<StoredAccount> = accounts.iter().map(|a| {
        // Encrypt password with DPAPI
        let encrypted_password = dpapi_encrypt(&a.password).unwrap_or_else(|e| {
            eprintln!("Warning: Failed to encrypt password for account {}: {}", a.id, e);
            String::new()
        });
        StoredAccount {
            id: a.id,
            label: a.label.clone(),
            username: a.username.clone(),
            encrypted_password,
            preferred_launch_via: a.preferred_launch_via,
            last_used_at: a.last_used_at,
            active: a.active,
        }
    }).collect();
    let json_value = serde_json::to_value(stored).map_err(|e| format!("Failed to serialize: {}", e))?;
    store.set("accounts", json_value);
    let save_result = store.save();
    match save_result {
        Ok(_) => {
            eprintln!("Accounts saved successfully: {} accounts", accounts.len());
            Ok(())
        }
        Err(e) => {
            let err_msg = format!("Failed to save store: {}", e);
            eprintln!("{}", err_msg);
            Err(err_msg)
        }
    }
}

#[tauri::command]
async fn load_accounts(app: AppHandle) -> std::result::Result<(), String> {
    eprintln!("load_accounts: Starting");
    let store = app.store("accounts.json").map_err(|e| {
        eprintln!("load_accounts: Failed to open store: {}", e);
        format!("Failed to open store: {}", e)
    })?;
    eprintln!("load_accounts: Store opened successfully");

    if let Some(json_value) = store.get("accounts") {
        eprintln!("load_accounts: Found accounts key, value type: {:?}", json_value);
        // Deserialize to serde_json::Value first to handle both old and new formats
        let stored_raw: Vec<serde_json::Value> = serde_json::from_value(json_value).map_err(|e| {
            eprintln!("load_accounts: Failed to parse accounts: {}", e);
            format!("Failed to parse accounts: {}", e)
        })?;

        let mut loaded_accounts = Vec::new();
        let mut needs_resave = false;

        for raw in stored_raw {
            // Handle both old format (password field) and new format (encrypted_password field)
            let id = raw.get("id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let label = raw.get("label").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let username = raw.get("username").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let active = raw.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
            let preferred_launch_via = raw.get("preferred_launch_via").and_then(|v| {
                serde_json::from_value(v.clone()).ok()
            });
            let last_used_at = raw.get("last_used_at").and_then(|v| v.as_u64());

            // Decrypt password: prefer encrypted_password, fallback to old password field for migration
            let password = if let Some(enc_pwd) = raw.get("encrypted_password").and_then(|v| v.as_str()) {
                if !enc_pwd.is_empty() {
                    match dpapi_decrypt(enc_pwd) {
                        Ok(pwd) => pwd,
                        Err(e) => {
                            eprintln!("Warning: Failed to decrypt password for account {}: {}", id, e);
                            String::new()
                        }
                    }
                } else {
                    String::new()
                }
            } else if let Some(old_pwd) = raw.get("password").and_then(|v| v.as_str()) {
                // Migration: old plaintext password - will be re-encrypted on next save
                needs_resave = true;
                eprintln!("Migrating plaintext password for account {} to DPAPI", id);
                old_pwd.to_string()
            } else {
                String::new()
            };

            loaded_accounts.push(Account {
                id,
                label,
                username,
                password,
                active,
                preferred_launch_via,
                last_used_at,
                ..Default::default()
            });
        }

        let mut accounts = APP_STATE.accounts.lock().map_err(|e| e.to_string())?;
        let mut next_id = APP_STATE.next_id.lock().map_err(|e| e.to_string())?;
        *accounts = loaded_accounts;
        *next_id = accounts.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        eprintln!("load_accounts: Loaded {} accounts from store", accounts.len());

        // Re-save to encrypt any migrated passwords
        if needs_resave {
            if let Err(e) = save_accounts(&accounts, &app) {
                eprintln!("Warning: Failed to re-save accounts after migration: {}", e);
            } else {
                eprintln!("Re-saved accounts with DPAPI encryption");
            }
        }
    } else {
        eprintln!("load_accounts: No accounts key found in store (first run or empty)");
    }
    Ok(())
}

// Get taskbar position and height for positioning window above taskbar near tray icons
fn get_taskbar_position() -> std::result::Result<(i32, i32, i32), String> {
    // Returns (window_left, window_top, taskbar_height)
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: HWND::default(),
            uCallbackMessage: 0,
            uEdge: 0,
            rc: RECT::default(),
            lParam: LPARAM(0),
        };

        let result = SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd);
        if result == 0 {
            return Err("Failed to get taskbar position".to_string());
        }

        let height = abd.rc.bottom - abd.rc.top;
        let width = abd.rc.right - abd.rc.left;

        // Window size: 360x480
        const WINDOW_WIDTH: i32 = 360;
        const WINDOW_HEIGHT: i32 = 480;
        const GAP: i32 = 4; // Small gap above taskbar

        let screen_width = GetSystemMetrics(SYSTEM_METRICS_INDEX(0));
        let screen_height = GetSystemMetrics(SYSTEM_METRICS_INDEX(1));

        // Position window near tray icons (right side of taskbar on horizontal, top/bottom on vertical)
        let (window_left, window_top) = if height > width {
            // Vertical taskbar (left or right) - position near tray area
            // Tray is typically at bottom of vertical taskbar
            let window_top = abd.rc.bottom - WINDOW_HEIGHT - GAP;
            if abd.rc.left == 0 {
                // Left side - tray at bottom, position window to the right
                (abd.rc.right + GAP, window_top)
            } else {
                // Right side - tray at bottom, position window to the left
                (abd.rc.left - WINDOW_WIDTH - GAP, window_top)
            }
        } else {
            // Horizontal taskbar (top or bottom) - position near tray (right side)
            // Tray icons are on the right side of the taskbar
            let tray_area_width = 200; // Approximate width of tray icon area
            let window_left = abd.rc.right - tray_area_width - WINDOW_WIDTH - GAP;
            if abd.rc.top == 0 {
                // Top - position window below taskbar near tray
                (window_left.max(0), abd.rc.bottom + GAP)
            } else {
                // Bottom - position window above taskbar near tray (most common)
                (window_left.max(0), abd.rc.top - WINDOW_HEIGHT - GAP)
            }
        };

        Ok((window_left, window_top, height))
    }
}

// Fallback: get cursor position
fn get_cursor_position() -> std::result::Result<(i32, i32), String> {
    let mut point = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut point).map_err(|e| format!("GetCursorPos failed: {:?}", e))?;
    }
    Ok((point.x, point.y))
}

#[tauri::command]
async fn show_window(app: AppHandle) -> std::result::Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        // Position window anchored to tray area using atomic SetWindowPos
        let _ = resize_window_anchored(window.clone(), 380.0).await;
        window.show().map_err(|e| e.to_string())?;

        // Apply DWM fix after window is shown (WebView2 should be initialized)
        if let Ok(hwnd) = window.hwnd() {
            fix_transparent_window_border(hwnd);
        }

        window.set_focus().map_err(|e| e.to_string())?;
        *APP_STATE.last_shown.lock().unwrap() = Some(std::time::Instant::now());
    }
    Ok(())
}

#[tauri::command]
async fn hide_window(app: AppHandle) -> std::result::Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn quit_app(app: AppHandle) -> std::result::Result<(), String> {
    app.exit(0);
    Ok(())
}

// Fix white border on transparent Windows Tauri windows
fn fix_transparent_window_border(hwnd: HWND) {
    unsafe {
        eprintln!("fix_transparent_window_border: Applying DWM fix to hwnd={:?}", hwnd.0);

        // Extend frame into client area to remove DWM border on transparent windows
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let result = DwmExtendFrameIntoClientArea(hwnd, &margins);
        eprintln!("fix_transparent_window_border: DwmExtendFrameIntoClientArea result={:?}", result);

        // Also set WS_EX_LAYERED for proper transparency
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        eprintln!("fix_transparent_window_border: Current ex_style={:?} (has WS_EX_LAYERED={})", ex_style, (ex_style & WS_EX_LAYERED.0 as isize) != 0);
        let new_ex_style = ex_style | WS_EX_LAYERED.0 as isize;
        let result = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex_style);
        eprintln!("fix_transparent_window_border: SetWindowLongPtrW result (old style)={:?}", result);

        // Verify the style was set
        let verify_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        eprintln!("fix_transparent_window_border: Verified ex_style={:?} (has WS_EX_LAYERED={})", verify_style, (verify_style & WS_EX_LAYERED.0 as isize) != 0);

        // Additional DWM fixes for transparent WebView2 windows
        // Disable non-client area rendering (removes window frame)
        let nc_rendering_policy: u32 = DWMNCRP_DISABLED.0 as u32;
        let result = DwmSetWindowAttribute(hwnd, DWMWA_NCRENDERING_POLICY, &nc_rendering_policy as *const _ as *const _, std::mem::size_of::<u32>() as u32);
        eprintln!("fix_transparent_window_border: DwmSetWindowAttribute (DWMWA_NCRENDERING_POLICY) result={:?}", result);

        // Enable dark mode for window frame (if supported)
        let dark_mode = 1u32;
        let result = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark_mode as *const _ as *const _, std::mem::size_of::<u32>() as u32);
        eprintln!("fix_transparent_window_border: DwmSetWindowAttribute (DWMWA_USE_IMMERSIVE_DARK_MODE) result={:?}", result);

        // Disable Windows 11 DWM border color (removes thin white/grey line around frameless windows)
        // DWMWA_COLOR_NONE = 0xFFFFFFFE
        let border_color: u32 = 0xFFFFFFFE;
        let result = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border_color as *const _ as *const _, std::mem::size_of::<u32>() as u32);
        eprintln!("fix_transparent_window_border: DwmSetWindowAttribute (DWMWA_BORDER_COLOR) result={:?}", result);

            }
}

fn create_tray_menu<R: Runtime>(app: &AppHandle<R>) -> std::result::Result<Menu<R>, Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(app, "show", "Show SwiftRiot", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    Ok(menu)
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
            get_riot_api_key,
            set_riot_api_key,
            fetch_account_ranks,
            fetch_all_ranks,
            debug_find_riot_client,
            get_riot_client_path_cmd,
            set_custom_riot_client_path,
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

            // Load accounts synchronously during setup to avoid race condition
            let app_handle_clone = app_handle.clone();
            tauri::async_runtime::block_on(async move {
                let _ = load_accounts(app_handle_clone).await;
            });

            // Load Riot API key from settings store
            let app_handle_clone2 = app_handle.clone();
            tauri::async_runtime::block_on(async move {
                if let Ok(store) = app_handle_clone2.store("settings.json") {
                    if let Some(json_value) = store.get("riot_api_key") {
                        if let Ok(key) = serde_json::from_value::<String>(json_value) {
                            *APP_STATE.riot_api_key.lock().unwrap() = Some(key);
                            eprintln!("Loaded Riot API key from settings");
                        }
                    }
                }
            });

            let window = app.get_webview_window("main").unwrap();
            *APP_STATE.window.lock().unwrap() = Some(window.clone());

            // Fix white border on transparent window
            if let Ok(hwnd) = window.hwnd() {
                fix_transparent_window_border(hwnd);
            }

            // Initial bottom-right anchored positioning (safety net)
            let app_handle_clone3 = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(w) = app_handle_clone3.get_webview_window("main") {
                    let _ = resize_window_anchored(w, 380.0).await;
                }
            });

            let tray_menu = create_tray_menu(&app_handle)?;
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&tray_menu)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => {
                        let app_clone = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = show_window(app_clone).await;
                        });
                    }
                    "quit" => { app.exit(0); }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::Click { button: tauri::tray::MouseButton::Left, .. } = event {
                        // Debounce tray clicks (300ms) to prevent double-toggle
                        let mut last_click = APP_STATE.last_tray_click.lock().unwrap();
                        let now = std::time::Instant::now();
                        if let Some(last) = *last_click {
                            if now.duration_since(last) < std::time::Duration::from_millis(300) {
                                return;
                            }
                        }
                        *last_click = Some(now);
                        drop(last_click);

                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let visible = window.is_visible().unwrap_or(false);
                            if visible {
                                window.hide().ok();
                            } else {
                                // Position window anchored to tray area using atomic SetWindowPos
                                let w1 = window.clone();
                                let w2 = window.clone();
                                let w3 = window.clone();
                                tauri::async_runtime::spawn(async move {
                                    let _ = resize_window_anchored(w1, 380.0).await;
                                    w2.show().ok();
                                    w3.set_focus().ok();
                                });
                                *APP_STATE.last_shown.lock().unwrap() = Some(std::time::Instant::now());
                            }
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(false) = event {
                if window.label() == "main" {
                    // Check if we're currently launching - if so, don't hide
                    let is_launching = APP_STATE.is_launching.lock().map(|g| *g).unwrap_or(false);
                    if is_launching {
                        eprintln!("Window lost focus but is_launching=true, keeping window visible");
                        return;
                    }
                    let last_shown = APP_STATE.last_shown.lock().unwrap();
                    if let Some(shown_time) = *last_shown {
                        if shown_time.elapsed() < std::time::Duration::from_millis(500) {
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