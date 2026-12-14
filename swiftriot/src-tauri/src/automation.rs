use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{
    AttachThreadInput, CreateProcessW, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_RETURN, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, ShowWindow,
    ASFW_ANY, SW_RESTORE, SW_SHOW,
};

use crate::riot_client::{
    get_launch_args, get_launch_target_name, get_riot_client_path, prepare_riot_login_preserve_tdid,
    terminate_existing_riot_processes,
};
use crate::{write_launch_log, Account, LaunchTarget, APP_STATE};

const KEYEVENTF_KEYDOWN: KEYBD_EVENT_FLAGS = KEYBD_EVENT_FLAGS(0x0000);

/// Ensures `APP_STATE.is_launching` resets and records completion timestamp when login automation finishes.
struct LaunchStateGuard;

impl Drop for LaunchStateGuard {
    fn drop(&mut self) {
        if let Ok(mut completed_at) = APP_STATE.last_launch_completed.lock() {
            *completed_at = Some(std::time::Instant::now());
        }
        if let Ok(mut launching) = APP_STATE.is_launching.lock() {
            *launching = false;
        }
    }
}

pub async fn launch_and_login(
    account: &Account,
    target: LaunchTarget,
    app: AppHandle,
) -> Result<(), String> {
    let client_path = get_riot_client_path(Some(&app)).ok_or_else(|| {
        format!(
            "Riot Client not found. Please install Riot Client to launch {}.",
            get_launch_target_name(target)
        )
    })?;
    let launch_args = get_launch_args(target);
    let target_name = get_launch_target_name(target);

    if let Ok(mut launching) = APP_STATE.is_launching.lock() {
        *launching = true;
    }

    let account_id = account.id;
    let _ = app.emit(
        "launch_status",
        serde_json::json!({
            "accountId": account_id,
            "status": "launching",
            "message": format!("Opening {}...", target_name),
            "progress": 15
        }),
    );

    terminate_existing_riot_processes();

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

        let hr = unsafe {
            CreateProcessW(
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
            )
        };
        if hr.is_err() {
            if let Ok(mut launching) = APP_STATE.is_launching.lock() {
                *launching = false;
            }
            return Err(format!("Failed to launch Riot Client: {:?}", hr));
        }
    }

    let _ = app.emit(
        "launch_status",
        serde_json::json!({
            "accountId": account_id,
            "status": "waiting_window",
            "message": "Waiting for Riot Client...",
            "progress": 35
        }),
    );

    let username_clone = account.username.clone();
    let password_clone = account.password.clone();
    let app_for_thread = app.clone();

    thread::spawn(move || {
        let _guard = LaunchStateGuard;
        let payload = match fill_credentials_uia(
            account_id,
            &username_clone,
            &password_clone,
            target,
            &app_for_thread,
        ) {
            Ok(()) => serde_json::json!({
                "accountId": account_id,
                "status": "completed",
                "message": "Signed in",
                "progress": 100
            }),
            Err(e) => serde_json::json!({
                "accountId": account_id,
                "status": "error",
                "message": format!("Login failed: {}", e),
                "progress": 0
            }),
        };
        let _ = app_for_thread.emit("launch_status", payload);
    });

    Ok(())
}

fn fill_credentials_uia(
    account_id: u32,
    username: &str,
    password: &str,
    target: LaunchTarget,
    app: &AppHandle,
) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    write_launch_log(&format!(
        "fill_credentials_uia started: username_len={}, password_len={}, target={:?}",
        username.len(),
        password.len(),
        target
    ));

    terminate_existing_riot_processes();
    thread::sleep(Duration::from_millis(400));
    prepare_riot_login_preserve_tdid();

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
        CreateProcessW(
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
        )
        .map_err(|e| format!("Failed to launch Riot Client: {:?}", e))?;
    }

    let mut riot_hwnd: Option<HWND> = None;
    for attempt in 1..=100 {
        if let Some(hwnd) = find_riot_client_window() {
            let mut rect = RECT::default();
            unsafe {
                let _ = GetWindowRect(hwnd, &mut rect);
            }
            let width = rect.right - rect.left;
            let height = rect.bottom - rect.top;
            if width > 300 && height > 300 && unsafe { IsWindowVisible(hwnd).as_bool() } {
                riot_hwnd = Some(hwnd);
                write_launch_log(&format!(
                    "Found new Riot Client window: hwnd={:?} {}x{}",
                    hwnd, width, height
                ));
                break;
            }
        }
        if attempt % 20 == 0 {
            let _ = app.emit(
                "launch_status",
                serde_json::json!({
                    "accountId": account_id,
                    "status": "waiting_window",
                    "message": format!("Waiting for Riot Client... ({}s)", attempt / 4),
                    "progress": 42
                }),
            );
        }
        thread::sleep(Duration::from_millis(250));
    }

    let hwnd = riot_hwnd.ok_or("Timeout waiting for Riot Client window")?;
    thread::sleep(Duration::from_millis(1200));

    force_foreground_window(hwnd);

    let mut guard_passed = false;
    for _ in 1..=30 {
        if unsafe { is_foreground_riot_window() } {
            guard_passed = true;
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    if !guard_passed {
        return Err(describe_foreground_abort("Foreground guard failed after 3s"));
    }

    let _ = app.emit(
        "launch_status",
        serde_json::json!({
            "accountId": account_id,
            "status": "waiting_login",
            "message": "Preparing login form...",
            "progress": 60
        }),
    );
    thread::sleep(Duration::from_millis(2500));

    ensure_riot_foreground("before typing")?;

    let _ = app.emit(
        "launch_status",
        serde_json::json!({
            "accountId": account_id,
            "status": "filling_password",
            "message": "Signing in...",
            "progress": 82
        }),
    );

    send_ctrl_a_backspace()?;
    type_text_via_sendinput(username)?;
    thread::sleep(Duration::from_millis(150));

    ensure_riot_foreground("before Tab")?;
    send_vk(VK_TAB)?;
    thread::sleep(Duration::from_millis(150));

    ensure_riot_foreground("before password")?;
    send_ctrl_a_backspace()?;
    type_text_via_sendinput(password)?;
    thread::sleep(Duration::from_millis(200));

    ensure_riot_foreground("before Enter")?;
    send_vk(VK_RETURN)?;
    write_launch_log("Login credentials submitted");
    Ok(())
}

fn force_foreground_window(hwnd: HWND) {
    unsafe {
        let current_thread = GetCurrentThreadId();
        let foreground_hwnd = GetForegroundWindow();
        let foreground_thread = GetWindowThreadProcessId(foreground_hwnd, None);
        let attached = foreground_thread != 0 && foreground_thread != current_thread;
        if attached {
            let _ = AttachThreadInput(current_thread, foreground_thread, true);
        }
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(current_thread, foreground_thread, false);
        }
    }
}

fn describe_foreground_abort(prefix: &str) -> String {
    unsafe {
        let fg = GetForegroundWindow();
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        let exe = get_riot_process_name(fg).unwrap_or_else(|| "unknown".to_string());
        let msg = format!("{} (hwnd={:?}, pid={}, exe={})", prefix, fg, pid, exe);
        write_launch_log(&format!("ABORT: {}", msg));
        msg
    }
}

fn ensure_riot_foreground(stage: &str) -> Result<(), String> {
    if unsafe { is_foreground_riot_window() } {
        Ok(())
    } else {
        Err(describe_foreground_abort(&format!("Lost foreground {}", stage)))
    }
}

fn make_vk_input(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_vk(vk: VIRTUAL_KEY) -> Result<(), String> {
    let inputs = [
        make_vk_input(vk, KEYEVENTF_KEYDOWN),
        make_vk_input(vk, KEYEVENTF_KEYUP),
    ];
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        return Err(format!("SendInput {:?} failed: {} of 2", vk, sent));
    }
    Ok(())
}

pub fn send_ctrl_a_backspace() -> Result<(), String> {
    let vk_ctrl = VIRTUAL_KEY(0x11);
    let vk_a = VIRTUAL_KEY(0x41);
    let vk_back = VIRTUAL_KEY(0x08);
    let inputs = [
        make_vk_input(vk_ctrl, KEYEVENTF_KEYDOWN),
        make_vk_input(vk_a, KEYEVENTF_KEYDOWN),
        make_vk_input(vk_a, KEYEVENTF_KEYUP),
        make_vk_input(vk_ctrl, KEYEVENTF_KEYUP),
        make_vk_input(vk_back, KEYEVENTF_KEYDOWN),
        make_vk_input(vk_back, KEYEVENTF_KEYUP),
    ];
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        return Err(format!("SendInput Ctrl+A+Backspace failed: {} of {}", sent, inputs.len()));
    }
    Ok(())
}

pub fn type_text_via_sendinput(text: &str) -> Result<(), String> {
    let mut inputs = Vec::with_capacity(text.chars().count() * 2);
    for ch in text.chars() {
        for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: ch as u16,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
    }
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        return Err(format!("SendInput failed: typed {} of {} events", sent, inputs.len()));
    }
    Ok(())
}

pub fn press_enter() -> Result<(), String> {
    send_vk(VK_RETURN)
}

fn find_riot_client_window() -> Option<HWND> {
    unsafe {
        let mut result: Option<HWND> = None;
        let _ = EnumWindows(Some(enum_window_proc), LPARAM(&mut result as *mut _ as isize));
        result
    }
}

unsafe fn get_riot_process_name(hwnd: HWND) -> Option<String> {
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }

    let process_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    if process_handle.0.is_null() {
        return None;
    }

    let mut buffer: Vec<u16> = vec![0; 4096];
    let mut size = buffer.len() as u32;
    let result = QueryFullProcessImageNameW(
        process_handle,
        PROCESS_NAME_FORMAT(0),
        PWSTR(buffer.as_mut_ptr()),
        &mut size,
    );
    let _ = windows::Win32::Foundation::CloseHandle(process_handle);

    if result.is_ok() && size > 0 {
        let path = OsString::from_wide(&buffer[..size as usize])
            .to_string_lossy()
            .to_lowercase();
        if let Some(filename) = std::path::Path::new(&path).file_name() {
            let name = filename.to_string_lossy().into_owned();
            if name.contains("riotclient") || name.contains("riot client") {
                return Some(name);
            }
        }
    }
    None
}

unsafe fn is_foreground_riot_window() -> bool {
    let foreground = GetForegroundWindow();
    !foreground.0.is_null() && get_riot_process_name(foreground).is_some()
}

unsafe fn is_riot_client_window(hwnd: HWND) -> bool {
    if get_riot_process_name(hwnd).is_some() {
        return true;
    }
    let mut title_buf = [0u16; 512];
    let title_len = GetWindowTextW(hwnd, &mut title_buf);
    title_len > 0 && String::from_utf16_lossy(&title_buf[..title_len as usize]) == "Riot Client"
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let result_ptr = lparam.0 as *mut Option<HWND>;
    if IsWindowVisible(hwnd).as_bool() {
        let mut rect = RECT::default();
        let _ = GetWindowRect(hwnd, &mut rect);
        if (rect.right - rect.left) > 300
            && (rect.bottom - rect.top) > 300
            && is_riot_client_window(hwnd)
        {
            *result_ptr = Some(hwnd);
            return BOOL(0);
        }
    }
    BOOL(1)
}
