#![windows_subsystem = "windows"]
mod media;
mod tray;

use serde_json::Value;
use std::borrow::Cow;
use std::sync::atomic::Ordering::Relaxed;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{WindowBuilderExtWindows, WindowExtWindows},
    window::WindowBuilder,
};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::System::{Registry::*, Threading::CreateMutexW};
use windows::Win32::UI::WindowsAndMessaging::*;
use wry::{http::Response, PermissionKind, PermissionResponse, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

pub enum Msg {
    Ipc(String),
    Js(String),
    Tray(u32),
}

const RUN: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

/// Versi tes memakai identitas sendiri supaya bisa jalan di samping yang terpasang.
pub const ID: &str = if cfg!(feature = "devport") { "MadNotchTest" } else { "MadNotch" };

/// Bahasa disimpan di registry supaya installer dan aplikasi memakai pilihan yang sama.
fn settings_key() -> HSTRING {
    HSTRING::from(format!("Software\\{ID}"))
}

fn indonesian() -> bool {
    let (mut b, mut n) = ([0u16; 8], 16u32);
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &settings_key(), w!("Lang"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok()
            && b[..2] == [b'i' as u16, b'd' as u16]
    }
}

fn set_indonesian(on: bool) {
    let v = HSTRING::from(if on { "id" } else { "en" });
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &settings_key(), w!("Lang"), REG_SZ.0, Some(v.as_ptr() as _), 6);
    }
    tray::INDO.store(on, Relaxed);
}

fn autostart() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, w!("MadNotch"), RRF_RT_REG_SZ, None, None, None).is_ok() }
}

fn set_autostart(on: bool) {
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else { return };
            let v = HSTRING::from(format!("\"{}\"", exe.display()));
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("MadNotch"), REG_SZ.0,
                Some(v.as_ptr() as _), (v.len() as u32 + 1) * 2);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("MadNotch"));
        }
    }
}

fn reveal(hwnd: HWND, on: bool) {
    tray::HIDDEN.store(!on, Relaxed);
    unsafe {
        let _ = ShowWindow(hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}

fn main() {
    // Satu instance saja.
    let _mutex = unsafe { CreateMutexW(None, true, &HSTRING::from(format!("{ID}.SingleInstance"))) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }

    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("MadNotch")
        .with_window_classname(format!("{ID}Window"))
        .with_inner_size(LogicalSize::new(440.0, 62.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_undecorated_shadow(false)
        .with_resizable(false)
        .with_always_on_top(true)
        .with_skip_taskbar(true)
        .with_focused(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("window");
    let hwnd = HWND(window.hwnd() as _);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_TOOLWINDOW.0 as isize);
    }

    tray::INDO.store(indonesian(), Relaxed);
    tray::start(event_loop.create_proxy());
    let (art, cmd) = media::start(event_loop.create_proxy(), window.hwnd() as isize);
    let data = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(ID);
    let mut ctx = WebContext::new(Some(data));
    let proxy = event_loop.create_proxy();
    let builder = WebViewBuilder::new_with_web_context(&mut ctx);
    #[cfg(feature = "devport")]
    let builder = builder.with_additional_browser_args("--remote-debugging-port=9333 --autoplay-policy=no-user-gesture-required");
    let webview = builder
        .with_transparent(true)
        .with_initialization_script(&format!("window.AUTO={};window.LANG0='{}'", autostart(), if indonesian() { "id" } else { "en" }))
        .with_https_scheme(true)
        .with_custom_protocol("madnotch".into(), move |_, req| {
            let (mime, body): (&str, Vec<u8>) = if req.uri().path().starts_with("/art") {
                ("image/png", art.lock().unwrap().clone())
            } else {
                ("text/html; charset=utf-8", include_bytes!("../ui/index.html").to_vec())
            };
            Response::builder()
                .header("Content-Type", mime)
                .header("Cache-Control", "no-store")
                .body(Cow::Owned(body))
                .unwrap()
        })
        .with_permission_handler(|k| match k {
            PermissionKind::Geolocation => PermissionResponse::Allow,
            _ => PermissionResponse::Default,
        })
        .with_ipc_handler(move |r| {
            let _ = proxy.send_event(Msg::Ipc(r.into_body()));
        })
        .with_url("madnotch://localhost/")
        .build(&window)
        .expect("WebView2 is not available");

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _ = &ctx;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                tray::remove();
                *flow = ControlFlow::Exit;
            }
            Event::UserEvent(Msg::Tray(id)) => {
                let js = |s: &str| {
                    let _ = webview.evaluate_script(s);
                };
                match id {
                    tray::OPEN | tray::CUSTOMIZE => {
                        reveal(hwnd, true);
                        js(if id == tray::OPEN { "openFrom('play')" } else { "openFrom('set')" });
                    }
                    tray::TOGGLE => reveal(hwnd, tray::HIDDEN.load(Relaxed)),
                    tray::ENGLISH => js("setLang('en')"),
                    tray::INDONESIAN => js("setLang('id')"),
                    tray::QUIT => {
                        tray::remove();
                        *flow = ControlFlow::Exit;
                    }
                    _ => {}
                }
            }
            Event::UserEvent(Msg::Js(s)) => {
                let _ = webview.evaluate_script(&s);
            }
            Event::UserEvent(Msg::Ipc(s)) => {
                let Ok(v) = serde_json::from_str::<Value>(&s) else { return };
                let n = |k: &str| v[k].as_f64().unwrap_or(0.0);
                match v["c"].as_str().unwrap_or("") {
                    "rect" => {
                        let Some(m) = window.primary_monitor() else { return };
                        let (sf, p, sz) = (m.scale_factor(), m.position(), m.size());
                        let (w, h) = ((n("w") * sf).round() as i32, (n("h") * sf).round() as i32);
                        let max = (sz.width as i32 - w).max(0);
                        let x = ((sz.width as i32 - w) / 2 + (n("x") * sf) as i32).clamp(0, max);
                        let y = (n("y") * sf) as i32;
                        unsafe {
                            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), p.x + x, p.y + y, w, h,
                                if tray::HIDDEN.load(Relaxed) { SWP_NOACTIVATE } else { SWP_NOACTIVATE | SWP_SHOWWINDOW });
                        }
                    }
                    "auto" => set_autostart(v["on"].as_bool().unwrap_or(false)),
                    "lang" => set_indonesian(v["v"] == "id"),
                    "show" => reveal(hwnd, true),
                    "quit" => {
                        tray::remove();
                        *flow = ControlFlow::Exit;
                    }
                    c => {
                        let _ = cmd.send((c.to_string(), n("t")));
                    }
                }
            }
            _ => {}
        }
    });
}
