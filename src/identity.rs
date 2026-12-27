//! Google Drive account identity. No extra OAuth scopes or profile cache files.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::c_void,
    process::Stdio,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::Networking::WinHttp::*;
type Result<T> = std::result::Result<T, ()>;
struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Self> {
        if p.is_null() { Err(()) } else { Ok(Self(p)) }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const API: &str = "www.googleapis.com";
const ABOUT: &str = "/drive/v3/about?fields=user(displayName,emailAddress,photoLink)";
fn photo_host(host: &str) -> bool {
    (host.ends_with(".googleusercontent.com") || host.ends_with(".ggpht.com"))
        && host.split('.').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}
fn get(host: &str, path: &str, token: Option<&str>, cap: usize) -> Result<Vec<u8>> {
    if path.len() > 4096
        || path.chars().any(|x| x.is_control() || x == '\\')
        || !path.starts_with('/')
    {
        return Err(());
    }
    if let Some(key) = token {
        if host != API
            || path != ABOUT
            || key.is_empty()
            || !key.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(());
        }
    } else if !photo_host(host) {
        return Err(());
    }
    // All calls are synchronous. Each handle lives until its dependents are dropped.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            wide("Omni Explorer/0.9").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 5000, 5000, 8000, 8000) == 0 {
            return Err(());
        }
        let conn = Handle::new(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(
            conn.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let flags = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&flags as *const u32).cast(),
            4,
        ) == 0
        {
            return Err(());
        }
        let mut header = token
            .map(|s| wide(&format!("Authorization: Bearer {s}\r\n")))
            .unwrap_or_default();
        let sent = WinHttpSendRequest(
            req.0,
            if header.is_empty() {
                null()
            } else {
                header.as_ptr()
            },
            header.len().saturating_sub(1) as u32,
            null(),
            0,
            0,
            0,
        );
        header.fill(0);
        if sent == 0 || WinHttpReceiveResponse(req.0, null_mut()) == 0 {
            return Err(());
        }
        let mut code = 0u32;
        let mut len = 4;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut code as *mut u32).cast(),
            &mut len,
            null_mut(),
        ) == 0
            || code != 200
        {
            return Err(());
        }
        let mut out = vec![];
        loop {
            let mut buf = [0u8; 8192];
            let mut n = 0u32;
            if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 {
                return Err(());
            }
            if n == 0 {
                break;
            }
            if out.len() + n as usize > cap {
                return Err(());
            }
            out.extend_from_slice(&buf[..n as usize])
        }
        Ok(out)
    }
}
fn photo(url: &str) -> Option<ColorImage> {
    let url = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("//"))?;
    let (host, tail) = url.split_once('/')?;
    let data = get(host, &format!("/{tail}"), None, 1024 * 1024).ok()?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(24 * 1024 * 1024);
    reader.limits(limits);
    let mut rgba = reader
        .decode()
        .ok()?
        .resize_to_fill(84, 84, image::imageops::FilterType::Triangle)
        .to_rgba8();
    for (x, y, p) in rgba.enumerate_pixels_mut() {
        let d = ((x as f32 - 41.5).powi(2) + (y as f32 - 41.5).powi(2)).sqrt();
        p[3] = (p[3] as f32 * (42. - d).clamp(0., 1.)) as u8;
    }
    Some(ColorImage::from_rgba_unmultiplied([84, 84], &rgba))
}
// Request one configured remote only. Keep credentials out of arguments, logs and UI.
fn about(remote: &str) -> Result<Vec<u8>> {
    if remote.is_empty() || remote.starts_with('-') || remote.contains([':', ',', '\r', '\n']) {
        return Err(());
    }
    let mut raw = vault::command(remote)
        .map_err(|_| ())?
        .args(["config", "show", remote, "--ask-password=false"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .output()
        .map_err(|_| ())?;
    if !raw.status.success() {
        return Err(());
    }
    let result = (|| {
        let section = format!("[{remote}]");
        let mut in_section = false;
        for line in std::str::from_utf8(&raw.stdout).map_err(|_| ())?.lines() {
            if line.starts_with('[') {
                in_section = line.trim() == section;
            }
            if !in_section {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "token" {
                    let token: serde_json::Value =
                        serde_json::from_str(v.trim()).map_err(|_| ())?;
                    return get(
                        API,
                        ABOUT,
                        Some(token["access_token"].as_str().ok_or(())?),
                        65536,
                    );
                }
            }
        }
        Err(())
    })();
    raw.stdout.fill(0);
    result
}
#[derive(Default)]
struct Identity {
    name: String,
    email: String,
    picture: Option<ColorImage>,
}
fn parse(bytes: &[u8]) -> Result<Identity> {
    let obj: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| ())?;
    let user = &obj["user"];
    let val = |key: &str| {
        user[key]
            .as_str()
            .unwrap_or("")
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(254)
            .collect::<String>()
    };
    let mut name = val("displayName");
    let email = val("emailAddress");
    if name.is_empty() {
        name = email.clone()
    }
    if name.is_empty() {
        return Err(());
    }
    Ok(Identity {
        name,
        email,
        picture: user["photoLink"].as_str().and_then(photo),
    })
}
fn fetch(remote: &str) -> Result<Identity> {
    // rclone owns OAuth refresh. Ask it to refresh expired sign-ins before a second attempt.
    if let Ok(data) = about(remote) {
        return parse(&data);
    }
    run(&[
        "about",
        &format!("{remote}:"),
        "--json",
        "--retries",
        "1",
        "--timeout",
        "12s",
        "--contimeout",
        "6s",
    ])
    .map_err(|_| ())?;
    parse(&about(remote)?)
}
#[derive(Default)]
struct Slot {
    person: Option<Identity>,
    texture: Option<TextureHandle>,
    pending: Option<JoinHandle<Result<Identity>>>,
    checked: Option<Instant>,
}
#[derive(Default)]
pub struct Profiles(BTreeMap<String, Slot>);
impl Profiles {
    pub fn available(&self, name: &str) -> bool {
        self.0.get(name).is_some_and(|slot| slot.person.is_some())
    }
    pub fn failed(&self, name: &str) -> bool {
        self.0
            .get(name)
            .is_some_and(|slot| slot.person.is_none() && slot.checked.is_some())
    }
    pub fn forget(&mut self, n: &str) {
        self.0.remove(n);
    }
    pub fn refresh(&mut self, n: &str) {
        if let Some(s) = self.0.get_mut(n) {
            s.checked = None
        }
    }
    pub fn sync(&mut self, c: &Context, google: &[String], visible: &[String], picker: bool) {
        let force = c.input(|i| i.key_pressed(Key::F5));
        let connected: BTreeSet<_> = google.iter().collect();
        self.0.retain(|n, _| connected.contains(n));
        let mut busy = self.0.values().filter(|s| s.pending.is_some()).count();
        for name in google {
            let s = self.0.entry(name.clone()).or_default();
            if s.pending.as_ref().is_some_and(|j| j.is_finished()) {
                let result = s.pending.take().unwrap().join();
                busy = busy.saturating_sub(1);
                if let Ok(Ok(mut person)) = result {
                    s.texture = person
                        .picture
                        .take()
                        .map(|img| c.load_texture("Google profile", img, TextureOptions::LINEAR));
                    s.person = Some(person);
                }
                s.checked = Some(Instant::now());
            }
            if !picker && !force && !visible.contains(name) {
                continue;
            }
            let due = s.checked.is_none_or(|t| {
                t.elapsed().as_secs() > if s.person.is_some() { 1800 } else { 180 }
            });
            if !cfg!(test) && s.pending.is_none() && busy < 3 && (force || due) {
                let n = name.clone();
                s.pending = Some(spawn(move || fetch(&n)));
                busy += 1;
            }
        }
        if busy > 0 {
            c.request_repaint_after(Duration::from_millis(150));
        }
    }
    pub fn name(&self, n: &str) -> String {
        let Some(s) = self.0.get(n) else {
            return if accounts::is_native(n) {
                "Google Drive".into()
            } else {
                n.into()
            };
        };
        let Some(user) = s.person.as_ref() else {
            return if s.pending.is_some() || s.checked.is_none() {
                "Google Drive"
            } else {
                "Google Drive"
            }
            .into();
        };
        if !user.email.is_empty()
            && self.0.iter().any(|(other, t)| {
                other != n
                    && t.person
                        .as_ref()
                        .is_some_and(|u| u.name.eq_ignore_ascii_case(&user.name))
            })
        {
            return user.email.clone();
        }
        user.name.clone()
    }
    pub fn subtitle(&self, n: &str) -> String {
        if let Some(s) = self.0.get(n) {
            if let Some(p) = &s.person {
                if !p.email.is_empty() {
                    return p.email.clone();
                }
            } else if s.pending.is_some() || s.checked.is_none() {
                return "Loading Google profile…".into();
            } else {
                return "Check connection or refresh".into();
            }
        }
        if accounts::is_native(n) || self.0.contains_key(n) {
            "Google Drive"
        } else {
            "Cloud storage"
        }
        .into()
    }
    pub fn photo(&self, n: &str) -> Option<TextureId> {
        self.0.get(n)?.texture.as_ref().map(|t| t.id())
    }
    pub fn draw(&self, u: &Ui, n: &str, center: Pos2, r: f32, tint: Color32) {
        if let Some(id) = self.photo(n) {
            u.painter().image(
                id,
                Rect::from_center_size(center, Vec2::splat(2. * r)),
                rect(0., 0., 1., 1.),
                Color32::WHITE,
            );
        } else {
            u.painter().circle_filled(center, r, tint);
            if let Some(p) = self.0.get(n).and_then(|s| s.person.as_ref()) {
                let initials = p
                    .name
                    .split_whitespace()
                    .take(2)
                    .filter_map(|w| w.chars().next())
                    .collect::<String>()
                    .to_uppercase();
                u.painter().text(
                    center,
                    Align2::CENTER_CENTER,
                    initials,
                    face("strong", r * 0.91),
                    BG,
                );
            } else {
                glyph(u, center, "\u{e77b}", r * 1.05, BG);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_and_duplicate_names() {
        let mut all = Profiles::default();
        for (key, mail) in [
            ("RZEDrive", "one@example.org"),
            ("OmniDrive2", "two@example.org"),
        ] {
            let s = all.0.entry(key.into()).or_default();
            s.person = Some(
                parse(
                    serde_json::json!({"user":{"displayName":"Anna Lee","emailAddress":mail}})
                        .to_string()
                        .as_bytes(),
                )
                .unwrap(),
            );
            if key == "RZEDrive" {
                assert_eq!(all.name(key), "Anna Lee");
            }
        }
        assert_eq!(all.name("RZEDrive"), "one@example.org");
        assert_eq!(all.name("OmniDrive2"), "two@example.org");
        assert_eq!(
            parse(br#"{"user":{"emailAddress":"hello@example.org"}}"#)
                .unwrap()
                .name,
            "hello@example.org"
        );
        assert!(parse(b"{}").is_err());
    }
    #[test]
    fn limit_destinations() {
        assert!(photo_host("lh3.googleusercontent.com"));
        for bad in [
            "googleusercontent.com.bad.test",
            "evil@lh3.googleusercontent.com",
            "http://lh3.googleusercontent.com",
            "example.org",
        ] {
            assert!(!photo_host(bad));
        }
        assert!(get("lh3.googleusercontent.com", ABOUT, Some("dummy"), 10).is_err());
    }
}

#[cfg(test)]
#[test]
fn failed_profiles_are_excluded_but_recoverable() {
    let mut a = App::default();
    a.google = vec!["OmniDrive".into(), "OmniDrive2".into()];
    a.roots = vec!["OmniDrive:".into(), "OmniDrive2:".into()];
    let slots = &mut a.accounts.profiles.0;
    slots.entry("OmniDrive".into()).or_default().checked = Some(Instant::now());
    slots.entry("OmniDrive2".into()).or_default().person = Some(Identity {
        name: "Studio".into(),
        ..Default::default()
    });
    assert_eq!(a.tabs(), vec!["OmniDrive2"]);
    assert_eq!(a.connected_names(), vec!["OmniDrive2"]);
    assert_eq!(a.roots.len(), 2);
    a.accounts.profiles.0.get_mut("OmniDrive").unwrap().person = Some(Identity {
        name: "Alex".into(),
        ..Default::default()
    });
    assert_eq!(a.connected_names().len(), 2);
}
