use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use windows::core::{BOOL, BSTR, Interface, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, CreateProcessW, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationValuePattern, TreeScope_Descendants, UIA_ButtonControlTypeId,
    UIA_EditControlTypeId, UIA_InvokePatternId, UIA_ValuePatternId,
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
use crate::{write_launch_log, Account, LaunchMode, LaunchTarget, APP_STATE};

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
    launch_mode: LaunchMode,
    app: AppHandle,
) -> Result<(), String> {
    let _client_path = get_riot_client_path(Some(&app)).ok_or_else(|| {
        format!(
            "Riot Client not found. Please install Riot Client to launch {}.",
            get_launch_target_name(target)
        )
    })?;
    let target_name = if launch_mode == LaunchMode::Launcher {
        "Riot Client"
    } else {
        get_launch_target_name(target)
    };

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
            launch_mode,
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
    launch_mode: LaunchMode,
    app: &AppHandle,
) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    write_launch_log(&format!(
        "fill_credentials_uia started: username_len={}, password_len={}, target={:?}, mode={:?}",
        username.len(),
        password.len(),
        target,
        launch_mode
    ));

    terminate_existing_riot_processes();
    thread::sleep(Duration::from_millis(350));
    prepare_riot_login_preserve_tdid();

    let client_path = get_riot_client_path(Some(app)).ok_or("Riot Client not found")?;
    let launch_args = if launch_mode == LaunchMode::Game {
        get_launch_args(target)
    } else {
        ""
    };
    let cmd = if launch_args.is_empty() {
        format!("\"{}\" --force-renderer-accessibility", client_path)
    } else {
        format!("\"{}\" {} --force-renderer-accessibility", client_path, launch_args)
    };

    let _ = app.emit(
        "launch_status",
        serde_json::json!({
            "accountId": account_id,
            "status": "waiting_window",
            "message": "Waiting for Riot Client...",
            "progress": 35
        }),
    );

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
            let min_dim = if attempt <= 32 { 480 } else { 300 };
            if width >= min_dim && height >= min_dim && unsafe { IsWindowVisible(hwnd).as_bool() } {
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
    thread::sleep(Duration::from_millis(1000));

    force_foreground_window(hwnd);

    let _ = app.emit(
        "launch_status",
        serde_json::json!({
            "accountId": account_id,
            "status": "waiting_login",
            "message": "Preparing login form...",
            "progress": 60
        }),
    );
    thread::sleep(Duration::from_millis(2200));

    let _ = app.emit(
        "launch_status",
        serde_json::json!({
            "accountId": account_id,
            "status": "filling_password",
            "message": "Signing in...",
            "progress": 82
        }),
    );

    if unsafe { is_foreground_riot_window() } && try_sendinput_login(username, password) {
        write_launch_log("Login credentials submitted via SendInput");
        return Ok(());
    }

    write_launch_log("Riot Client unfocused or SendInput interrupted; switching to background UIA fill");
    if let Err(uia_err) = try_fill_via_uia(hwnd, username, password) {
        write_launch_log(&format!("Background UIA fill unavailable ({}); retrying foreground fallback", uia_err));
        force_foreground_window(hwnd);
        thread::sleep(Duration::from_millis(250));
        if unsafe { is_foreground_riot_window() } && try_sendinput_login(username, password) {
            write_launch_log("Login credentials submitted via foreground fallback");
            return Ok(());
        }
        return Err(describe_foreground_abort(&format!("Background fill failed ({})", uia_err)));
    }

    write_launch_log("Login credentials submitted via background UIA");
    Ok(())
}

fn try_sendinput_login(username: &str, password: &str) -> bool {
    if !unsafe { is_foreground_riot_window() } {
        return false;
    }
    if send_ctrl_a_backspace().is_err() || type_text_via_sendinput(username).is_err() {
        return false;
    }
    thread::sleep(Duration::from_millis(150));

    if !unsafe { is_foreground_riot_window() } || send_vk(VK_TAB).is_err() {
        return false;
    }
    thread::sleep(Duration::from_millis(150));

    if !unsafe { is_foreground_riot_window() }
        || send_ctrl_a_backspace().is_err()
        || type_text_via_sendinput(password).is_err()
    {
        return false;
    }
    thread::sleep(Duration::from_millis(200));

    (unsafe { is_foreground_riot_window() }) && send_vk(VK_RETURN).is_ok()
}

fn try_fill_via_uia(hwnd: HWND, username: &str, password: &str) -> Result<(), String> {
    let automation: IUIAutomation = unsafe {
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("CUIAutomation init failed: {:?}", e))?
    };
    let true_cond = unsafe {
        automation
            .CreateTrueCondition()
            .map_err(|e| format!("CreateTrueCondition failed: {:?}", e))?
    };

    let mut target_hwnd = hwnd;
    let mut filled_fields = false;
    for _attempt in 0..24 {
        if let Some(latest) = find_riot_client_window() {
            target_hwnd = latest;
        }
        let Ok(root) = (unsafe { automation.ElementFromHandle(target_hwnd) }) else {
            thread::sleep(Duration::from_millis(250));
            continue;
        };
        let Ok(arr) = (unsafe { root.FindAll(TreeScope_Descendants, &true_cond) }) else {
            thread::sleep(Duration::from_millis(250));
            continue;
        };
        let count = unsafe { arr.Length().unwrap_or(0) };

        let mut username_el: Option<IUIAutomationElement> = None;
        let mut password_el: Option<IUIAutomationElement> = None;

        for i in 0..count {
            let Ok(el) = (unsafe { arr.GetElement(i) }) else {
                continue;
            };
            let Ok(ctrl_type) = (unsafe { el.CurrentControlType() }) else {
                continue;
            };
            if ctrl_type != UIA_EditControlTypeId {
                continue;
            }
            if unsafe { el.CurrentIsEnabled() }.map(|b| !b.as_bool()).unwrap_or(true) {
                continue;
            }

            let is_password = unsafe { el.CurrentIsPassword() }.map(|b| b.as_bool()).unwrap_or(false);
            if is_password {
                if password_el.is_none() {
                    password_el = Some(el);
                }
            } else if username_el.is_none() {
                username_el = Some(el);
            } else if password_el.is_none() {
                password_el = Some(el);
            }
        }

        if let (Some(u_el), Some(p_el)) = (username_el, password_el) {
            set_uia_value(&u_el, username)?;
            thread::sleep(Duration::from_millis(120));
            set_uia_value(&p_el, password)?;
            filled_fields = true;
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }

    if !filled_fields {
        return Err("Login input fields not exposed in UIA tree".to_string());
    }

    // Wait briefly for React to enable the Sign In button after ValuePattern input events
    thread::sleep(Duration::from_millis(180));
    for _attempt in 0..10 {
        if let Some(latest) = find_riot_client_window() {
            target_hwnd = latest;
        }
        let Ok(root) = (unsafe { automation.ElementFromHandle(target_hwnd) }) else {
            thread::sleep(Duration::from_millis(150));
            continue;
        };
        let Ok(arr) = (unsafe { root.FindAll(TreeScope_Descendants, &true_cond) }) else {
            thread::sleep(Duration::from_millis(150));
            continue;
        };
        let count = unsafe { arr.Length().unwrap_or(0) };

        let mut seen_password = false;
        let mut fallback_btn: Option<IUIAutomationElement> = None;

        for i in 0..count {
            let Ok(el) = (unsafe { arr.GetElement(i) }) else {
                continue;
            };
            let Ok(ctrl_type) = (unsafe { el.CurrentControlType() }) else {
                continue;
            };
            if ctrl_type == UIA_EditControlTypeId
                && unsafe { el.CurrentIsPassword() }.map(|b| b.as_bool()).unwrap_or(false)
            {
                seen_password = true;
                continue;
            }
            if ctrl_type != UIA_ButtonControlTypeId {
                continue;
            }
            if unsafe { el.CurrentIsEnabled() }.map(|b| !b.as_bool()).unwrap_or(true) {
                continue;
            }

            let name = unsafe { el.CurrentName() }
                .map(|b| b.to_string().trim().to_lowercase())
                .unwrap_or_default();

            let is_excluded = name.contains("can't")
                || name.contains("cant")
                || name.contains("create")
                || name.contains("with ")
                || name.contains("show")
                || name.contains("hide")
                || name.contains("reveal")
                || name.contains("toggle")
                || name.contains("minimize")
                || name.contains("maximize")
                || name.contains("close")
                || name.contains("settings")
                || name.contains("help")
                || name.contains("google")
                || name.contains("facebook")
                || name.contains("apple")
                || name.contains("xbox")
                || name.contains("playstation");

            if is_excluded {
                continue;
            }

            if name == "sign in" || name == "log in" || name == "submit" || name == "continue" {
                if invoke_uia_button(&el).is_ok() {
                    return Ok(());
                }
            } else if seen_password && fallback_btn.is_none() {
                fallback_btn = Some(el);
            }
        }

        if let Some(btn) = fallback_btn {
            if invoke_uia_button(&btn).is_ok() {
                return Ok(());
            }
        }
        thread::sleep(Duration::from_millis(150));
    }

    Err("Sign In button not found or remained disabled".to_string())
}

fn set_uia_value(el: &IUIAutomationElement, val: &str) -> Result<(), String> {
    unsafe {
        let unk = el
            .GetCurrentPattern(UIA_ValuePatternId)
            .map_err(|e| format!("ValuePattern missing: {:?}", e))?;
        let pattern: IUIAutomationValuePattern = unk
            .cast()
            .map_err(|e| format!("ValuePattern cast failed: {:?}", e))?;
        pattern
            .SetValue(&BSTR::from(val))
            .map_err(|e| format!("SetValue failed: {:?}", e))
    }
}

fn invoke_uia_button(el: &IUIAutomationElement) -> Result<(), String> {
    unsafe {
        let unk = el
            .GetCurrentPattern(UIA_InvokePatternId)
            .map_err(|e| format!("InvokePattern missing: {:?}", e))?;
        let pattern: IUIAutomationInvokePattern = unk
            .cast()
            .map_err(|e| format!("InvokePattern cast failed: {:?}", e))?;
        pattern.Invoke().map_err(|e| format!("Invoke failed: {:?}", e))
    }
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

fn send_ctrl_a_backspace() -> Result<(), String> {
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

fn type_text_via_sendinput(text: &str) -> Result<(), String> {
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
