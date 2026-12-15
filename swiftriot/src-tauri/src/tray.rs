use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Manager, Runtime};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_BB_ENABLE, DWM_BLURBEHIND,
    DWMWCP_DONOTROUND,
};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETTASKBARPOS, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, SetWindowLongPtrW, SetWindowPos, WindowFromPoint, GA_ROOTOWNER,
    GWL_EXSTYLE, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, WS_EX_LAYERED,
};

use crate::APP_STATE;

const RUN_REG_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0";
const RUN_REG_VALUE: &str = "SwiftRiot\0";

pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
    let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
    let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
    Some((r, g, b))
}

pub fn build_accent_tray_icon(hex: &str) -> tauri::image::Image<'static> {
    let base: &[u8] = include_bytes!("../icons/tray_64x64.rgba");
    let (tr, tg, tb) = parse_hex_rgb(hex).unwrap_or((212, 255, 0));
    let mut out = Vec::with_capacity(base.len());
    for &chunk in base.as_chunks::<4>().0 {
        let a = chunk[3];
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let factor = (chunk[1] as f32 / 255.0).clamp(0.0, 1.0);
            let nr = ((tr as f32) * factor).round().clamp(0.0, 255.0) as u8;
            let ng = ((tg as f32) * factor).round().clamp(0.0, 255.0) as u8;
            let nb = ((tb as f32) * factor).round().clamp(0.0, 255.0) as u8;
            out.extend_from_slice(&[nr, ng, nb, a]);
        }
    }
    tauri::image::Image::new_owned(out, 64, 64)
}

pub fn read_launch_on_startup() -> bool {
    let subkey: Vec<u16> = RUN_REG_SUBKEY.encode_utf16().collect();
    let value_name: Vec<u16> = RUN_REG_VALUE.encode_utf16().collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), Some(0), KEY_READ, &mut hkey)
            .is_err()
        {
            return false;
        }
        let mut data_type = REG_VALUE_TYPE(0);
        let mut data_len: u32 = 0;
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            Some(&mut data_type),
            None,
            Some(&mut data_len),
        )
        .is_ok()
            && data_len > 2;
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn write_launch_on_startup(enabled: bool) -> Result<(), String> {
    let subkey: Vec<u16> = RUN_REG_SUBKEY.encode_utf16().collect();
    let value_name: Vec<u16> = RUN_REG_VALUE.encode_utf16().collect();
    unsafe {
        let mut hkey = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_READ,
            None,
            &mut hkey,
            None,
        )
        .ok()
        .map_err(|e| format!("Failed to open Run key: {:?}", e))?;

        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed to resolve current exe: {}", e))?;
            let cmd = format!("\"{}\"\0", exe.to_string_lossy());
            let utf16: Vec<u16> = cmd.encode_utf16().collect();
            let bytes = std::slice::from_raw_parts(utf16.as_ptr() as *const u8, utf16.len() * 2);
            let res = RegSetValueExW(hkey, PCWSTR(value_name.as_ptr()), Some(0), REG_SZ, Some(bytes));
            let _ = RegCloseKey(hkey);
            res.ok().map_err(|e| format!("Failed to set startup key: {:?}", e))?;
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
    Ok(())
}

pub fn fix_transparent_window_border(hwnd: HWND) {
    unsafe {
        // Disable Win7-style blur behind (which creates frosted noise on Windows 11 rounded corners)
        let bb = DWM_BLURBEHIND {
            dwFlags: DWM_BB_ENABLE,
            fEnable: false.into(),
            ..Default::default()
        };
        let _ = DwmEnableBlurBehindWindow(hwnd, &bb);

        // Never combine WS_EX_LAYERED with WebView2 DirectComposition transparency;
        // doing so leaves a white GDI redirection rectangle behind rounded corners on focus changes.
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if (ex_style & WS_EX_LAYERED.0 as isize) != 0 {
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style & !(WS_EX_LAYERED.0 as isize));
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }

        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        let nc_rendering_policy: u32 = DWMNCRP_DISABLED.0 as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &nc_rendering_policy as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        let corner_pref: u32 = DWMWCP_DONOTROUND.0 as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        let dark_mode = 1u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        let border_color: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_color as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

pub fn create_tray_menu<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<Menu<R>, Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(app, "show", "Show SwiftRiot", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    Ok(Menu::with_items(app, &[&show, &quit])?)
}

pub async fn resize_window_anchored_impl(
    window: tauri::WebviewWindow,
    logical_height: f64,
) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(|e| format!("Failed to get hwnd: {}", e))?;
    let scale_factor = window
        .scale_factor()
        .map_err(|e| format!("Failed to get scale factor: {}", e))?;

    const LOGICAL_WIDTH: f64 = 316.0;
    let target_logical_h = logical_height.clamp(220.0, 1000.0);
    let phys_w = (LOGICAL_WIDTH * scale_factor).round() as i32;
    let phys_h = (target_logical_h * scale_factor).round() as i32;

    if let Ok(mut last_h) = APP_STATE.last_logical_height.lock() {
        *last_h = target_logical_h;
    }

    let (phys_x, phys_y) = calculate_tray_anchored_position(phys_w, phys_h, scale_factor)?;

    unsafe {
        let hwnd_raw = HWND(hwnd.0 as *mut _);
        SetWindowPos(
            hwnd_raw,
            Some(HWND_TOPMOST),
            phys_x,
            phys_y,
            phys_w,
            phys_h,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .map_err(|_| "SetWindowPos failed".to_string())?;

        // Physically clip HWND to match CSS border-radius (16px) so Windows DWM cannot render white corners
        let ellipse = (32.0 * scale_factor).round() as i32;
        let rgn = CreateRoundRectRgn(0, 0, phys_w + 1, phys_h + 1, ellipse, ellipse);
        if !rgn.is_invalid() && SetWindowRgn(hwnd_raw, Some(rgn), true) == 0 {
            let _ = DeleteObject(rgn.into());
        }
    }

    Ok(())
}

fn calculate_tray_anchored_position(
    phys_w: i32,
    phys_h: i32,
    scale_factor: f64,
) -> Result<(i32, i32), String> {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: HWND::default(),
            uCallbackMessage: 0,
            uEdge: 0,
            rc: RECT::default(),
            lParam: LPARAM(0),
        };

        if SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd) == 0 {
            return Err("Failed to get taskbar position".to_string());
        }

        let height = abd.rc.bottom - abd.rc.top;
        let width = abd.rc.right - abd.rc.left;
        let margin = (4.0 * scale_factor).round() as i32;

        if height > width {
            let phys_y = abd.rc.bottom - phys_h - margin;
            let phys_x = if abd.rc.left == 0 {
                abd.rc.right + margin
            } else {
                abd.rc.left - phys_w - margin
            };
            Ok((phys_x, phys_y))
        } else {
            let tray_area_width = (200.0 * scale_factor).round() as i32;
            let phys_x = (abd.rc.right - tray_area_width - phys_w - margin).max(margin);
            let phys_y = if abd.rc.top == 0 {
                abd.rc.bottom + margin
            } else {
                abd.rc.top - phys_h - margin
            };
            Ok((phys_x, phys_y))
        }
    }
}

/// Hides the popup whenever the user clicks anywhere outside its window bounds,
/// even if the popup is currently unfocused (e.g. after Riot Client took focus).
pub fn spawn_outside_click_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let mut prev_down = false;
        let own_pid = std::process::id();

        loop {
            let Some(window) = app.get_webview_window("main") else {
                std::thread::sleep(Duration::from_millis(250));
                continue;
            };

            if !window.is_visible().unwrap_or(false) {
                prev_down = false;
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }

            let any_down = unsafe {
                let l = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
                let r = (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0;
                l || r
            };

            if any_down && !prev_down {
                let within_open_grace = APP_STATE
                    .last_shown
                    .lock()
                    .ok()
                    .and_then(|g| *g)
                    .map(|t| t.elapsed() < Duration::from_millis(350))
                    .unwrap_or(false)
                    || APP_STATE
                        .last_tray_click
                        .lock()
                        .ok()
                        .and_then(|g| *g)
                        .map(|t| t.elapsed() < Duration::from_millis(350))
                        .unwrap_or(false);

                if !within_open_grace {
                    if let Ok(hwnd_wrap) = window.hwnd() {
                        let main_hwnd = HWND(hwnd_wrap.0 as *mut _);
                        let mut pt = POINT::default();
                        let mut rect = RECT::default();
                        let got_pos = unsafe { GetCursorPos(&mut pt).is_ok() };
                        let got_rect = unsafe { GetWindowRect(main_hwnd, &mut rect).is_ok() };

                        if got_pos && got_rect {
                            let inside_window = pt.x >= rect.left
                                && pt.x < rect.right
                                && pt.y >= rect.top
                                && pt.y < rect.bottom;

                            if !inside_window {
                                let owned_popup = unsafe {
                                    let hit_hwnd = WindowFromPoint(pt);
                                    let mut hit_pid: u32 = 0;
                                    if !hit_hwnd.0.is_null() {
                                        GetWindowThreadProcessId(hit_hwnd, Some(&mut hit_pid));
                                    }
                                    let fg = GetForegroundWindow();
                                    (!hit_hwnd.0.is_null()
                                        && (hit_pid == own_pid
                                            || GetAncestor(hit_hwnd, GA_ROOTOWNER) == main_hwnd))
                                        || (!fg.0.is_null()
                                            && fg != main_hwnd
                                            && GetAncestor(fg, GA_ROOTOWNER) == main_hwnd)
                                };

                                if !owned_popup {
                                    if let Ok(mut guard) = APP_STATE.last_outside_click_hide.lock() {
                                        *guard = Some(std::time::Instant::now());
                                    }
                                    let _ = window.hide();
                                }
                            }
                        }
                    }
                }
            }

            prev_down = any_down;
            std::thread::sleep(Duration::from_millis(35));
        }
    });
}
