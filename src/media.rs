//! Membaca dan mengendalikan lagu yang sedang diputar lewat sesi media Windows
//! (Spotify, YouTube di browser, dan pemutar lain yang mendukungnya).
use crate::Msg;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tao::event_loop::EventLoopProxy;
use windows::core::Result;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::*;

type Art = Arc<Mutex<Vec<u8>>>;

fn playing(s: &Session) -> bool {
    s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|x| x == Status::Playing)
}

fn pick(m: &Manager) -> Option<Session> {
    let cur = m.GetCurrentSession().ok();
    if cur.as_ref().is_some_and(playing) {
        return cur;
    }
    let any = m.GetSessions().ok().and_then(|l| l.into_iter().find(playing));
    any.or(cur)
}

fn thumbnail(s: &Session) -> Result<Vec<u8>> {
    let st = s.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?.OpenReadAsync()?.join()?;
    let len = st.Size()? as u32;
    let rd = DataReader::CreateDataReader(&st)?;
    rd.LoadAsync(len)?.join()?;
    let mut buf = vec![0; len as usize];
    rd.ReadBytes(&mut buf)?;
    Ok(buf)
}

fn describe(s: &Session) -> Result<(String, serde_json::Value)> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let (title, artist) = (p.Title()?.to_string(), p.Artist()?.to_string());
    let play = playing(s);
    let (mut pos, mut dur) = (0.0, 0.0);
    if let Ok(t) = s.GetTimelineProperties() {
        dur = t.EndTime()?.Duration as f64 / 1e7;
        pos = t.Position()?.Duration as f64 / 1e7;
        let upd = t.LastUpdatedTime()?.UniversalTime as f64 / 1e7 - 11_644_473_600.0;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64();
        if play && upd > 0.0 && now > upd {
            pos += now - upd;
        }
        if dur > 0.0 {
            pos = pos.min(dur);
        }
    }
    Ok((
        format!("{title}\n{artist}"),
        serde_json::json!({"title": title, "artist": artist, "play": play, "pos": pos, "dur": dur}),
    ))
}

fn control(s: &Session, c: &str, t: f64) -> Result<()> {
    match c {
        "toggle" => s.TryTogglePlayPauseAsync()?.join()?,
        "next" => s.TrySkipNextAsync()?.join()?,
        "prev" => s.TrySkipPreviousAsync()?.join()?,
        "seek" => s.TryChangePlaybackPositionAsync((t * 1e7) as i64)?.join()?,
        _ => false,
    };
    Ok(())
}

pub fn start(proxy: EventLoopProxy<Msg>, hwnd: isize) -> (Art, mpsc::Sender<(String, f64)>) {
    let art: Art = Default::default();
    let (tx, rx) = mpsc::channel::<(String, f64)>();
    let shared = art.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut manager = None;
        let (mut key, mut ver, mut tries) = (String::new(), 0u32, 0);
        loop {
            if manager.is_none() {
                manager = Manager::RequestAsync().and_then(|r| r.join()).ok();
            }
            match rx.recv_timeout(Duration::from_millis(450)) {
                Ok((c, t)) => {
                    if let Some(s) = manager.as_ref().and_then(pick) {
                        let _ = control(&s, &c, t);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            let info = manager.as_ref().and_then(pick).and_then(|s| {
                let (k, mut j) = describe(&s).ok()?;
                if k != key {
                    key = k;
                    tries = 5; // sampul sering datang belakangan
                    shared.lock().unwrap().clear();
                    ver += 1;
                }
                if tries > 0 {
                    tries -= 1;
                    if let Ok(b) = thumbnail(&s) {
                        let mut a = shared.lock().unwrap();
                        if *a != b {
                            *a = b;
                            ver += 1;
                        }
                    }
                }
                let has = !shared.lock().unwrap().is_empty();
                j["art"] = if has { format!("/art?{ver}").into() } else { "".into() };
                Some(j)
            });
            let js = info.map_or("null".to_string(), |j| j.to_string());
            let inside = unsafe {
                let (mut p, mut r) = (POINT::default(), RECT::default());
                let _ = GetCursorPos(&mut p);
                let _ = GetWindowRect(HWND(hwnd as _), &mut r);
                p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
            };
            if proxy.send_event(Msg::Js(format!("window.onNative&&onNative({js},{inside})"))).is_err() {
                return;
            }
        }
    });
    (art, tx)
}
