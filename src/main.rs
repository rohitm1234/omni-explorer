#![windows_subsystem = "windows"]
use eframe::egui::*;
use std::{
    env,
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::Path,
    process::Command,
    thread::{JoinHandle, spawn},
};
mod accounts;
mod drive_link;
mod identity;
mod instance;
mod layout;
mod media;
mod menus;
mod panels;
mod shared;
mod skin;
mod studio;
mod transfer;
mod vault;
use layout::*;
use std::sync::atomic::Ordering::Relaxed;
use transfer::{Job, Task};
const GREEN: Color32 = Color32::from_rgb(87, 232, 189);
#[repr(C)]
struct Guid { d1: u32, d2: u16, d3: u16, d4: [u8; 8] }
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBeep(kind: u32) -> i32;
    fn EnumWindows(callback: unsafe extern "system" fn(*mut std::ffi::c_void, isize) -> i32, data: isize) -> i32;
    fn GetWindowThreadProcessId(hwnd: *mut std::ffi::c_void, pid: *mut u32) -> u32;
    fn IsWindowVisible(hwnd: *mut std::ffi::c_void) -> i32;
}
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *mut std::ffi::c_void, coinit: u32) -> i32;
    fn CoCreateInstance(clsid: *const Guid, outer: *mut std::ffi::c_void, context: u32, iid: *const Guid, out: *mut *mut std::ffi::c_void) -> i32;
    fn CoUninitialize();
}
unsafe extern "system" fn find_main_window(hwnd: *mut std::ffi::c_void, data: isize) -> i32 {
    let pair = unsafe { &mut *(data as *mut (u32, *mut std::ffi::c_void)) };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid); }
    if pid == pair.0 && unsafe { IsWindowVisible(hwnd) } != 0 { pair.1 = hwnd; return 0; }
    1
}
fn set_taskbar_progress(progress: Option<(u64, u64)>) {
    let clsid = Guid { d1:0x56fdf344, d2:0xfd6d, d3:0x11d0, d4:[0x95,0x8a,0x00,0x60,0x97,0xc9,0xa0,0x90] };
    let iid = Guid { d1:0xea1afb91, d2:0x9e28, d3:0x4b86, d4:[0x90,0xe9,0x9e,0x9f,0x8a,0x5e,0xef,0xaf] };
    unsafe {
        if CoInitializeEx(std::ptr::null_mut(), 2) < 0 { return; }
        let mut obj = std::ptr::null_mut();
        if CoCreateInstance(&clsid, std::ptr::null_mut(), 1, &iid, &mut obj) >= 0 && !obj.is_null() {
            let table = *(obj as *mut *mut *mut std::ffi::c_void);
            let mut pair: (u32, *mut std::ffi::c_void) = (std::process::id(), std::ptr::null_mut());
            EnumWindows(find_main_window, &mut pair as *mut _ as isize);
            if !pair.1.is_null() {
                let init: extern "system" fn(*mut std::ffi::c_void) -> i32 = std::mem::transmute(*table.add(3));
                let state: extern "system" fn(*mut std::ffi::c_void, *mut std::ffi::c_void, u32) -> i32 = std::mem::transmute(*table.add(10));
                let value: extern "system" fn(*mut std::ffi::c_void, *mut std::ffi::c_void, u64, u64) -> i32 = std::mem::transmute(*table.add(9));
                init(obj);
                if let Some((done, total)) = progress { state(obj, pair.1, 2); value(obj, pair.1, done.min(total), total.max(1)); }
                else { state(obj, pair.1, 0); }
            }
            let release: extern "system" fn(*mut std::ffi::c_void) -> u32 = std::mem::transmute(*table.add(2));
            release(obj);
        }
        CoUninitialize();
    }
}
const CHROME_ORIGIN: &str = "chrome-extension://dimhohddhmfibhpmomnpckgbkcgdlnnd/";
const CHROME_EXTENSION_VERSION: &str = "1.0.4";

fn chrome_enabled() -> bool {
    std::fs::read(accounts::home().join("workspace.bin"))
                    .ok().and_then(|b| vault::protect(&b, false).ok())
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .and_then(|v| v["chrome_integration"].as_bool()).unwrap_or(true)
}

fn native_host() {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    loop {
        let mut header = [0u8; 4];
        if input.read_exact(&mut header).is_err() { break; }
        let len = u32::from_le_bytes(header) as usize;
        if len > 1024 * 1024 { break; }
        let mut bytes = vec![0; len];
        if input.read_exact(&mut bytes).is_err() { break; }
        let request: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        let response = match request["type"].as_str().unwrap_or("") {
            "status" => {
                let enabled = chrome_enabled();
                serde_json::json!({"ok":true,"enabled":enabled,"extension_version":CHROME_EXTENSION_VERSION})
            }
            "download" => {
                let url = request["url"].as_str().unwrap_or("");
                let valid_drive_link = url.starts_with("https://drive.google.com/")
                    && drive_link::parse(url).is_some();
                if !chrome_enabled() {
                    serde_json::json!({"ok":false,"error":"Chrome integration is disabled in Omni settings."})
                } else if valid_drive_link {
                    let mut cmd = Command::new(env::current_exe().unwrap());
                    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).args(["--drive-link", url]).creation_flags(0x08000000);
                    match cmd.spawn() {
                        Ok(_) => serde_json::json!({"ok":true}),
                        Err(e) => serde_json::json!({"ok":false,"error":e.to_string()}),
                    }
                } else { serde_json::json!({"ok":false,"error":"Expected a Google Drive file or folder URL."}) }
            }
            _ => serde_json::json!({"ok":false,"error":"Unknown request."}),
        };
        let Ok(body) = serde_json::to_vec(&response) else { break };
        if output.write_all(&(body.len() as u32).to_le_bytes()).and_then(|_| output.write_all(&body)).and_then(|_| output.flush()).is_err() { break; }
    }
}

fn install_chrome_host() {
    let Ok(exe) = env::current_exe() else { return };
    let dir = accounts::home();
    if std::fs::create_dir_all(&dir).is_err() { return; }
    let manifest = dir.join("chrome-host.json");
    let data = serde_json::json!({"name":"com.omni.explorer","description":"Omni Explorer Google Drive handoff","path":exe,"type":"stdio","allowed_origins":[CHROME_ORIGIN]});
    if std::fs::write(&manifest, data.to_string()).is_err() { return; }
    let mut reg = Command::new("reg.exe");
    reg.args(["add", "HKCU\\Software\\Google\\Chrome\\NativeMessagingHosts\\com.omni.explorer", "/ve", "/t", "REG_SZ", "/d"])
        .arg(manifest).arg("/f").creation_flags(0x08000000);
    let _ = reg.output();
}

fn client_dir() -> std::path::PathBuf {
    accounts::clients()
}
fn client(p: &Path) -> Option<(String, String)> {
    if p.extension().is_some_and(|e| e == "vault") && p.parent() == Some(vault::home().as_path()) {
        return vault::saved_client(p.file_stem()?.to_str()?);
    }
    if std::fs::metadata(p).ok()?.len() > 65536 {
        return None;
    }
    let data: serde_json::Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
    let id = data["installed"]["client_id"].as_str()?;
    let secret = data["installed"]["client_secret"].as_str()?;
    if !id.ends_with(".apps.googleusercontent.com") || secret.is_empty() {
        return None;
    }
    Some((id.into(), secret.into()))
}
#[cfg(test)]
fn rc() -> Command {
    let mut test = Command::new(env::var("OMNI_TEST_BIN").unwrap());
    test.env("RCLONE_BWLIMIT", "1M").env("RCLONE_CONFIG", "NUL");
    test
}
#[cfg(not(test))]
fn rc() -> Command {
    Command::new(env::current_exe().unwrap().with_file_name("rclone.exe"))
}
fn run(a: &[&str]) -> Result<String, String> {
    let target = a
        .iter()
        .find(|arg| arg.contains(':') && !Path::new(arg).is_absolute())
        .copied()
        .unwrap_or("");
    let o = vault::command(target)?
        .args(a)
        .args(["--log-level", "ERROR"])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).into())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).into())
    }
}
fn child(p: &str, n: &str) -> String {
    format!("{}/{}", p.trim_end_matches('/'), n)
}
fn parent(p: &str) -> String {
    let s = p.trim_end_matches('/');
    match s.rsplit_once('/') {
        Some((a, _)) if !a.ends_with(':') => a.into(),
        Some((a, _)) => format!("{a}/"),
        None => p.into(),
    }
}
type Item = (bool, String, i64, Option<String>, String);
fn list(p: &str) -> Result<Vec<Item>, String> {
    let mut v: Vec<Item> = vec![];
    if Path::new(p).is_absolute() {
        for e in std::fs::read_dir(p).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            if let Ok(m) = e.metadata() {
                if e.file_name().to_string_lossy().starts_with(".omni-")
                    && e.file_name().to_string_lossy().ends_with(".part")
                {
                    continue;
                }
                v.push((
                    m.is_dir(),
                    e.file_name().to_string_lossy().into(),
                    m.len() as i64,
                    None,
                    String::new(),
                ))
            }
        }
    } else {
        let mut args = vec!["lsjson", p, "--no-modtime", "--no-mimetype"];
        if shared::is_shared(p) {
            args.extend(["--metadata", "--drive-metadata-owner", "read"]);
        }
        let data = run(&args)?;
        for f in serde_json::from_str::<Vec<serde_json::Value>>(&data).map_err(|e| e.to_string())? {
            v.push((
                f["IsDir"] == true,
                f["Name"].as_str().unwrap_or("").into(),
                f["Size"].as_i64().unwrap_or(0),
                shared::folder(p, &f),
                shared::owner(&f),
            ))
        }
    }
    v.sort_by_key(|(d, n, _, _, _)| (!d, n.to_lowercase()));
    Ok(v)
}
#[derive(Default)]
struct App {
    link: drive_link::Link,
    st: studio::Studio,
    policy: Option<(&'static str, &'static str)>,
    accounts: accounts::Accounts,
    shares: shared::Shared,
    google: Vec<String>,
    panes: [Pane; 2],
    roots: Vec<String>,
    jobs: Vec<Job>,
    menu: Option<usize>,
    logo: Option<TextureHandle>,
    expanded: bool,
    closing: bool,
    paused: bool,
    network: String,
    checked: Option<std::time::Instant>,
    confirm: bool,
    history: [std::collections::VecDeque<f64>; 2],
    last: Option<std::time::Instant>,
    msg: String,
    config: Option<std::process::Child>,
    pending: String,
    picker: bool,
    setup: bool,
    advanced: bool,
    oauth_path: String,
    imported: Option<std::path::PathBuf>,
    removing: Option<String>,
    completion_notice: Option<(String, std::time::Instant)>,
    taskbar_update: Option<std::time::Instant>,
}
impl App {
    fn connect(&mut self, label: &str, provider: &str) {
        if self.config.is_some() {
            return;
        }
        let selected_client = self.imported.take();
        let existing = match run(&["listremotes"]) {
            Ok(v) => v,
            Err(_) => {
                self.msg = "Cannot read rclone accounts. Check your configuration.".into();
                return;
            }
        };
        let name = accounts::unused(
            if provider == "drive" {
                "OmniDrive"
            } else {
                label
            },
            &existing,
            &client_dir(),
        );
        let settings = if provider == "drive" {
            let Some(path) = selected_client else {
                self.begin_drive();
                return;
            };
            let Some(value) = client(&path) else {
                self.msg = "Use a valid Google Desktop client JSON file.".into();
                return;
            };
            Some(value)
        } else {
            None
        };
        if let Err(e) = vault::create(&name, provider, settings) {
            self.msg = e;
            return;
        }
        self.setup = false;
        use std::process::Stdio;
        let mut cmd = match vault::command(&name) {
            Ok(v) => v,
            Err(e) => {
                self.msg = e;
                let _ = vault::forget(&name);
                return;
            }
        };
        cmd.args([
            "config",
            "create",
            &name,
            provider,
            "config_is_local=true",
            "--no-output",
        ]);
        if provider == "drive" {
            cmd.arg("scope=drive");
        }
        match cmd
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(proc) => {
                self.config = Some(proc);
                self.pending = name;
                self.picker = false;
                self.msg =
                    "Finish sign-in in your browser. Choose the Google account to connect.".into();
            }
            Err(e) => {
                self.msg = e.to_string();
                let _ = vault::forget(&name);
            }
        }
    }
    fn roots(&mut self) {
        let h = env::var("USERPROFILE").unwrap().replace('\\', "/");
        self.roots = vec![h.clone()];
        for n in ["Downloads", "Desktop", "Documents", "Pictures"] {
            let p = child(&h, n);
            if Path::new(&p).is_dir() {
                self.roots.push(p)
            }
        }
        for c in 'A'..='Z' {
            let p = format!("{c}:/");
            if Path::new(&p).exists() {
                self.roots.push(p)
            }
        }
        self.google = run(&["listremotes", "--long"])
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let (a, t) = line.rsplit_once(':')?;
                (t.trim() == "drive").then(|| a.to_owned())
            })
            .collect();
        match run(&["listremotes"]) {
            Ok(s) => self.roots.extend(s.lines().map(String::from)),
            Err(e) => self.msg = e,
        }
        for (n, provider) in vault::list() {
            let key = format!("{n}:");
            if !self.roots.contains(&key) {
                self.roots.push(key)
            }
            if provider == "drive" && !self.google.contains(&n) {
                self.google.push(n)
            }
        }
    }
}
impl App {
    fn sign_in(&mut self, c: &Context, u: &mut Ui) {
        if let Some(status) = self
            .config
            .as_mut()
            .and_then(|p| p.try_wait().ok().flatten())
        {
            self.config = None;
            if status.success() {
                if let Err(e) = vault::activate(&self.pending) {
                    let _ = vault::forget(&self.pending);
                    self.msg = e;
                    return;
                }
            } else {
                let _ = vault::forget(&self.pending);
            }
            self.roots();
            let remote = format!("{}:", self.pending);
            if status.success() && self.roots.contains(&remote) {
                self.switch(&self.pending.clone());
                self.msg = "Account connected".into();
            } else {
                self.msg = "Sign-in failed or was declined. Retry from Cloud accounts.".into();
            }
        }
        if self.setup && self.config.is_none() {
            let base = Color32::from_rgb(19, 28, 34);
            let tile_fill = Color32::from_rgb(39, 52, 61);
            let card_row = |u: &mut Ui, h: f32| {
                let (r, _) = u.allocate_exact_size(vec2(u.available_width(), h), Sense::hover());
                r
            };
            let signin_btn = |u: &mut Ui, caption: &str, enabled: bool| -> bool {
                let r = card_row(u, 44.);
                let sense = if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let resp = u.interact(r, u.auto_id_with(("g-signin", caption)), sense);
                let resp = if enabled {
                    resp.on_hover_cursor(CursorIcon::PointingHand)
                } else {
                    resp
                };
                let hover = u.ctx().animate_bool_with_time_and_easing(
                    resp.id.with("hover"),
                    enabled && resp.hovered(),
                    0.14,
                    ease_out_cubic,
                );
                let press = u.ctx().animate_bool_with_time_and_easing(
                    resp.id.with("press"),
                    enabled && resp.is_pointer_button_down_on(),
                    0.08,
                    ease_out_cubic,
                );
                let fill = if enabled {
                    MINT.lerp_to_gamma(Color32::from_rgb(176, 236, 248), hover)
                        .gamma_multiply(1. - 0.08 * press)
                } else {
                    tile_fill
                };
                let draw_r = r.shrink(0.8 * press);
                u.painter().rect_filled(draw_r, 12., fill);
                if hover > 0.01 {
                    u.painter().rect_stroke(
                        draw_r,
                        12.,
                        Stroke::new(1.2_f32, Color32::WHITE.gamma_multiply(0.32 * hover)),
                        StrokeKind::Inside,
                    );
                }
                let fg = if enabled { BG } else { MUTED };
                let text_w = u
                    .fonts(|f| f.layout_no_wrap(caption.to_owned(), face("strong", 15.), fg).size().x);
                let cx = draw_r.center().x - (text_w + 26.) * 0.5;
                glyph(u, pos2(cx + 9., draw_r.center().y), "\u{e753}", 16., fg);
                u.painter().text(
                    pos2(cx + 26., draw_r.center().y),
                    Align2::LEFT_CENTER,
                    caption,
                    face("strong", 15.),
                    fg,
                );
                enabled && resp.clicked()
            };

            let tabs = card_row(u, 40.);
            u.painter().rect_filled(tabs, 13., base);
            let slot = (tabs.width() - 8.) / 2.;
            let pill = smooth_target(
                u.ctx(),
                u.id().with("oauth-tab-pill"),
                if self.advanced { 1. } else { 0. },
                0.18,
            );
            u.painter().rect_filled(
                rect(tabs.left() + 4. + slot * pill, tabs.top() + 4., slot, 32.),
                10.,
                ACTIVE,
            );
            for (i, caption) in ["Quick sign-in", "Custom OAuth JSON"].iter().enumerate() {
                let is_adv = i == 1;
                let active = self.advanced == is_adv;
                let tr = rect(tabs.left() + 4. + slot * i as f32, tabs.top() + 4., slot, 32.);
                let resp = u
                    .interact(tr, u.id().with(("oauth-tab", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if resp.clicked() {
                    self.advanced = is_adv;
                }
                let hover = u.ctx().animate_bool_with_time_and_easing(
                    resp.id.with("hover"),
                    resp.hovered() && !active,
                    0.13,
                    ease_out_cubic,
                );
                let on = u.ctx().animate_bool_with_time_and_easing(
                    resp.id.with("on"),
                    active,
                    0.16,
                    ease_out_cubic,
                );
                if hover > 0.01 {
                    u.painter()
                        .rect_filled(tr, 10., tile_fill.gamma_multiply(hover));
                }
                u.painter().text(
                    tr.center(),
                    Align2::CENTER_CENTER,
                    *caption,
                    face("strong", 13.5),
                    MUTED.lerp_to_gamma(TEXT, on),
                );
            }
            u.add_space(6.);

            let fade = open_progress(u.ctx(), u.id().with(("oauth-pane", self.advanced)), 0.18);
            u.scope(|u| {
                u.set_opacity(fade.max(0.01));
                u.add_space(5. * (1. - fade));
                if self.advanced {
                    let hovering_file = c.input(|i| !i.raw.hovered_files.is_empty());
                    if let Some(path) =
                        c.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
                    {
                        self.oauth_path = path.to_string_lossy().into_owned();
                    }
                    let drop_r = card_row(u, 62.);
                    u.painter().rect_filled(drop_r, 13., tile_fill);
                    u.painter().rect_stroke(
                        drop_r,
                        13.,
                        Stroke::new(
                            if hovering_file { 2_f32 } else { 1_f32 },
                            if hovering_file { MINT } else { LINE },
                        ),
                        StrokeKind::Inside,
                    );
                    glyph(u, drop_r.left_center() + vec2(25., 0.), "\u{e898}", 18., MINT);
                    label(
                        u,
                        rect(drop_r.left() + 48., drop_r.top() + 8., drop_r.width() - 60., 22.),
                        "Use your own Google Cloud Desktop client",
                        14.5,
                        TEXT,
                        true,
                    );
                    label(
                        u,
                        rect(drop_r.left() + 48., drop_r.top() + 31., drop_r.width() - 60., 20.),
                        "Drop the Desktop OAuth JSON file here or paste its path below.",
                        12.5,
                        MUTED,
                        false,
                    );
                    u.add_space(4.);
                    u.horizontal(|u| {
                        u.add(
                            TextEdit::singleline(&mut self.oauth_path)
                                .hint_text("Desktop OAuth JSON file path")
                                .margin(vec2(10., 8.))
                                .desired_width((u.available_width() - 102.).max(140.)),
                        );
                        let paste_r = u.allocate_exact_size(vec2(94., 34.), Sense::hover()).0;
                        if action(
                            u,
                            paste_r,
                            "\u{e77f}",
                            "Paste",
                            "Paste file path from clipboard",
                            TEXT,
                            tile_fill,
                        ) {
                            if let Ok(mut cb) = arboard::Clipboard::new() {
                                if let Ok(text) = cb.get_text() {
                                    self.oauth_path = text.trim().trim_matches('"').to_owned();
                                }
                            }
                        }
                    });
                    let path = Path::new(self.oauth_path.trim().trim_matches('"')).to_owned();
                    let has_path = !path.as_os_str().is_empty();
                    let valid = has_path
                        && path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                        && client(&path).is_some();
                    if has_path {
                        u.colored_label(
                            if valid { MINT } else { Color32::from_rgb(252, 169, 152) },
                            if valid {
                                "Valid Google Desktop client JSON detected."
                            } else {
                                "Choose a Google Desktop app JSON file."
                            },
                        );
                    }
                    u.add_space(4.);
                    if signin_btn(u, "Sign in with Google", valid) {
                        self.imported = Some(path);
                        self.connect("Google Drive", "drive");
                    }
                    u.add_space(2.);
                    u.horizontal_wrapped(|u| {
                        u.hyperlink_to("Setup guide", "https://omni-explorer.web.app/support/");
                        u.label(RichText::new("·").color(MUTED));
                        u.hyperlink_to(
                            "Google Cloud clients",
                            "https://console.cloud.google.com/auth/clients",
                        );
                    });
                } else if self.accounts.saved.is_empty() {
                    let empty_r = card_row(u, 64.);
                    u.painter().rect_filled(empty_r, 13., tile_fill);
                    glyph(u, empty_r.left_center() + vec2(24., 0.), "\u{e946}", 18., MINT);
                    label(
                        u,
                        rect(empty_r.left() + 48., empty_r.top() + 9., empty_r.width() - 60., 22.),
                        "No saved Google OAuth client on this PC",
                        14.5,
                        TEXT,
                        true,
                    );
                    label(
                        u,
                        rect(empty_r.left() + 48., empty_r.top() + 32., empty_r.width() - 60., 20.),
                        "Import a Desktop OAuth JSON once to enable one-click sign-in.",
                        12.5,
                        MUTED,
                        false,
                    );
                    u.add_space(4.);
                    if signin_btn(u, "Import OAuth JSON", true) {
                        self.advanced = true;
                    }
                } else {
                    let hero = card_row(u, 66.);
                    u.painter().rect_filled(hero, 13., tile_fill);
                    let badge = hero.left_center() + vec2(28., 0.);
                    u.painter().circle_filled(badge, 18., ACTIVE);
                    glyph(u, badge, "\u{e753}", 18., MINT);
                    label(
                        u,
                        rect(hero.left() + 58., hero.top() + 10., hero.width() - 70., 23.),
                        "One-click browser sign-in",
                        15.,
                        TEXT,
                        true,
                    );
                    label(
                        u,
                        rect(hero.left() + 58., hero.top() + 34., hero.width() - 70., 20.),
                        "Choose any Google account in your browser. Each grants access separately.",
                        12.5,
                        MUTED,
                        false,
                    );
                    u.add_space(4.);
                    let saved = self.accounts.saved.clone();
                    let single = saved.len() == 1;
                    ScrollArea::vertical().max_height(145.).show(u, |u| {
                        for path in saved {
                            let source = path.file_stem().unwrap_or_default().to_string_lossy();
                            let caption = if single {
                                "Sign in with Google".to_owned()
                            } else {
                                format!("Sign in with Google  ·  {}", self.accounts.label(&source))
                            };
                            if signin_btn(u, &caption, true) {
                                self.imported = Some(path);
                                self.connect("Google Drive", "drive");
                                break;
                            }
                        }
                    });
                }
            });

            u.add_space(6.);
            u.separator();
            u.horizontal_wrapped(|u| {
                u.label(
                    RichText::new("Requests full Google Drive access via local rclone. Connections stay DPAPI-encrypted on this PC.")
                        .size(12.)
                        .color(MUTED),
                );
                if u.link("Privacy").clicked() {
                    self.policy = Some(("Privacy policy", include_str!("privacy.txt")));
                }
                u.label(RichText::new("·").color(MUTED));
                if u.link("Terms").clicked() {
                    self.policy = Some(("Terms of service", include_str!("terms.txt")));
                }
            });
        }
        if self.picker {
            self.account_picker(u);
        }
        if self.config.is_some() {
            let (card_r, _) = u.allocate_exact_size(vec2(u.available_width(), 82.), Sense::hover());
            u.painter().rect_filled(card_r, 13., Color32::from_rgb(39, 52, 61));
            let mut row_ui = box_ui(u, card_r.shrink2(vec2(16., 14.)), "connecting-card");
            row_ui.horizontal(|u| {
                u.spinner();
                u.vertical(|u| {
                    u.label(
                        RichText::new("Finish sign-in in your browser")
                            .size(15.)
                            .strong()
                            .color(GREEN),
                    );
                    u.label(
                        RichText::new("Choose the Google account to connect. Return here when done.")
                            .size(12.5)
                            .color(MUTED),
                    );
                });
            });
            u.add_space(6.);
            if u.add_sized(
                [u.available_width(), 34.],
                Button::new("Cancel sign-in"),
            )
            .clicked()
            {
                if let Some(mut p) = self.config.take() {
                    let _ = p.kill();
                    let _ = p.wait();
                }
                let _ = vault::forget(&self.pending);
                self.roots();
                self.msg = "Sign-in cancelled. You can close the browser tab.".into();
            }
        }
    }

    fn queue(&mut self, drag: Drag) {
        let target = &self.panes[1 - drag.side];
        if drag.items.is_empty() {
            self.msg = "Select one or more items first.".into();
            return;
        }
        if drag.side == 1 && shared::is_shared(&target.path) {
            self.msg = "Open a shared folder you can edit before uploading.".into();
            return;
        }
        if !target.ready() {
            self.msg = "Open a destination folder first.".into();
            return;
        }
        let mut count = 0;
        for mut t in drag.items {
            if t.name.is_empty()
                || t.name.contains(['\\', '/'])
                || matches!(t.name.as_str(), "." | "..")
            {
                continue;
            }
            t.dst = child(&target.path, &t.name);
            if self.jobs.iter().any(|j| {
                (j.active() || matches!(j.status.as_str(), "Queued" | "On hold"))
                    && j.task.dst.eq_ignore_ascii_case(&t.dst)
            }) {
                continue;
            }
            if let Some((dir, _, size, _, _)) = target
                .rows
                .iter()
                .find(|r| r.1.eq_ignore_ascii_case(&t.name))
            {
                if !t.dir && !*dir {
                    self.st.conflicts.push_back((t, *size));
                    count += 1;
                    continue;
                }
            }
            self.jobs.push(Job::new(t));
            count += 1
        }
        self.msg = if count == 0 {
            "Already queued or invalid name.".into()
        } else {
            String::new()
        };
    }
    fn update_jobs(&mut self, c: &Context) {
        let mut refresh = [false, false];
        for j in &mut self.jobs {
            let was_active = j.active();
            if j.tick() {
                if was_active && j.status == "Completed" {
                    self.completion_notice = Some((format!("{} finished", j.task.name), std::time::Instant::now()));
                    unsafe { MessageBeep(0x00000040); }
                    if let Ok(exe) = env::current_exe() {
                        let _ = Command::new(exe.with_file_name("OmniTools.exe"))
                            .arg("notify").arg(&j.task.name)
                            .creation_flags(0x08000000).spawn();
                    }
                }
                let side = Path::new(&j.task.dst).is_absolute() as usize;
                if parent(&j.task.dst) == self.panes[side].path {
                    refresh[side] = true
                }
            }
        }
        for i in 0..2 {
            if refresh[i] && self.panes[i].ready() {
                self.panes[i].go(self.panes[i].path.clone())
            }
        }
        if !self.paused && !self.closing && !self.confirm {
            for down in [true, false] {
                if !self.jobs.iter().any(|j| j.task.down == down && j.active()) {
                    if let Some(j) = self
                        .jobs
                        .iter_mut()
                        .find(|j| j.task.down == down && j.status == "Queued")
                    {
                        j.m.done.store(0, Relaxed);
                        j.m.limit.store(self.st.limit, Relaxed);
                        j.start()
                    }
                }
            }
        }
        if self.jobs.iter().any(Job::active)
            || self.config.is_some()
            || self.panes.iter().any(|p| p.loading.is_some())
        {
            c.request_repaint_after(std::time::Duration::from_millis(100))
        }
        if self.taskbar_update.is_none_or(|at| at.elapsed() > std::time::Duration::from_millis(500)) {
            let active: Vec<_> = self.jobs.iter().filter(|j| j.active() && j.task.down).collect();
            if active.is_empty() {
                set_taskbar_progress(None);
                c.send_viewport_cmd(ViewportCommand::Title("Omni Explorer v0.9.5".into()));
            }
            else {
                let done: u64 = active.iter().map(|j| j.m.done.load(Relaxed)).sum();
                let total: u64 = active.iter().map(|j| j.m.total.load(Relaxed).max(j.task.size)).sum();
                set_taskbar_progress(Some((done, total.max(done + 1))));
                let paused = active.iter().all(|j| j.m.pause.load(Relaxed));
                let progress = if total > 0 {
                    format!("{:.0}%", (done as f64 / total as f64 * 100.).min(100.))
                } else {
                    format!("{} downloaded", bytes(done))
                };
                c.send_viewport_cmd(ViewportCommand::Title(format!(
                    "{} · {} · Omni Explorer v0.9.5",
                    if paused { "Paused" } else { "Downloading" }, progress
                )));
            }
            self.taskbar_update = Some(std::time::Instant::now());
        }
        if self.closing && !self.jobs.iter().any(Job::active) {
            c.send_viewport_cmd(ViewportCommand::Close)
        }
    }
    fn adapter() -> String {
        use windows_sys::Win32::NetworkManagement::IpHelper::{
            GetBestInterface, GetIfEntry2, MIB_IF_ROW2,
        };
        let mut row = MIB_IF_ROW2::default();
        // Query the local routing table only. No probe traffic is sent.
        unsafe {
            if GetBestInterface(u32::from_ne_bytes([8, 8, 8, 8]), &mut row.InterfaceIndex) != 0
                || GetIfEntry2(&mut row) != 0
            {
                return "Link unavailable".into();
            }
        }
        let bps = row.ReceiveLinkSpeed;
        let medium = match row.Type {
            71 => "Wi-Fi",
            6 => "Ethernet",
            _ => "Network",
        };
        if bps == 0 || bps == u64::MAX {
            return format!("{medium} link");
        }
        let rate = if bps >= 1_000_000_000 {
            format!("{:.1} Gbps", bps as f64 / 1e9)
        } else {
            format!("{:.0} Mbps", bps as f64 / 1e6)
        };
        format!("{medium} link   {rate}")
    }
    fn transfers(&mut self, u: &mut Ui, r: Rect) {
        card(u, r);
        let x = r.left();
        let y = r.top();
        let w = r.width();
        if self.jobs.is_empty() && self.msg.is_empty() {
            let cy = r.center().y;
            glyph(u, pos2(x + 29., cy), "\u{e8ab}", 19., MINT);
            label(
                u,
                rect(x + 51., cy - 15., 98., 30.),
                "Transfers",
                15.,
                TEXT,
                true,
            );
            u.painter()
                .vline(x + 147., cy - 12.0..=cy + 12., Stroke::new(1_f32, LINE));
            label(
                u,
                rect(x + 167., cy - 15., w - 293., 30.),
                if w > 860. {
                    "Drag files between panes to copy. Folder merges skip existing files."
                } else {
                    "Drag between panes to copy."
                },
                13.5,
                MUTED,
                false,
            );
            u.painter()
                .circle_filled(pos2(r.right() - 89., cy), 3.5, MINT);
            label(
                u,
                rect(r.right() - 78., cy - 15., 68., 30.),
                "Ready",
                13.,
                MINT,
                true,
            );
            return;
        }
        let pending = self
            .jobs
            .iter()
            .filter(|j| j.active() || matches!(j.status.as_str(), "Queued" | "On hold"))
            .count();
        label(
            u,
            rect(x + 18., y + 4., 100., 36.),
            "Transfers",
            16.,
            TEXT,
            true,
        );
        label(
            u,
            rect(x + 108., y + 4., w - 435., 36.),
            &if pending == 0 {
                "".into()
            } else {
                format!("{pending} pending")
            },
            13.,
            MUTED,
            false,
        );
        if !self.jobs.is_empty() {
            if action(
                u,
                rect(r.right() - 310., y + 7., 116., 30.),
                "",
                if self.paused {
                    "Start queue"
                } else {
                    "Hold queue"
                },
                "Hold or start waiting items. Active transfers continue.",
                MUTED,
                HOVER,
            ) {
                self.paused = !self.paused;
            }
            if action(
                u,
                rect(r.right() - 186., y + 7., 133., 30.),
                "",
                "Clear finished",
                "Remove finished entries from the list",
                MUTED,
                HOVER,
            ) {
                self.jobs.retain(|j| {
                    j.active() || matches!(j.status.as_str(), "Queued" | "On hold" | "Interrupted")
                })
            }
            if action(
                u,
                rect(r.right() - 44., y + 7., 32., 30.),
                if self.expanded {
                    "\u{e70d}"
                } else {
                    "\u{e70e}"
                },
                "",
                "Resize transfer queue",
                TEXT,
                HOVER,
            ) {
                self.expanded = !self.expanded
            }
        }
        rule(u, r, y + 44.);
        let show_message = !self.msg.is_empty() && r.height() >= 158.;
        if show_message {
            label(
                u,
                rect(x + 18., y + 45., w - 76., 36.),
                &self.msg,
                14.,
                LILAC,
                false,
            );
            if action(
                u,
                rect(r.right() - 40., y + 48., 28., 26.),
                "\u{e711}",
                "",
                "Dismiss",
                MUTED,
                HOVER,
            ) {
                self.msg.clear()
            }
        }
        let start = y + 46. + if show_message { 36. } else { 0. };
        let area = rect(x + 6., start, w - 12., r.bottom() - start - 5.);
        if self.jobs.is_empty() {
            if self.msg.is_empty() {
                glyph(
                    u,
                    area.left_center() + vec2(27., 0.),
                    "\u{e8ab}",
                    22.,
                    LILAC,
                );
                label(
                    u,
                    rect(x + 57., area.top(), w - 80., area.height()),
                    if w > 880. {
                        "Drag files or folders between panes to copy them.  Folder merges skip existing files."
                    } else {
                        "Drag between panes to copy. Folder merges skip existing files."
                    },
                    14.,
                    MUTED,
                    false,
                );
            }
            return;
        }
        let mut command = None;
        let mut body = box_ui(u, area, "queue");
        body.spacing_mut().item_spacing.y = 0.;
        let mut indices: Vec<usize> = (0..self.jobs.len()).collect();
        indices.sort_by_key(|&i| {
            let j = &self.jobs[i];
            if j.active() {
                (0, i)
            } else if j.status == "Queued" {
                (1, i)
            } else {
                (2, usize::MAX - i)
            }
        });
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(&mut body, 60., indices.len(), |u, range| {
                for k in range {
                    let j = &mut self.jobs[indices[k]];
                    let (_, row) = u.allocate_space(vec2(u.available_width(), 60.));
                    let hover = u.interact(
                        row,
                        u.id()
                            .with(("job-row", indices[k], &j.task.src, &j.task.dst)),
                        Sense::click(),
                    );
                    let row_hi = u.ctx().animate_bool_with_time_and_easing(
                        hover.id.with("hover"),
                        hover.hovered() || hover.context_menu_opened(),
                        0.12,
                        ease_out_cubic,
                    );
                    if row_hi > 0.01 {
                        u.painter().rect_filled(
                            row,
                            8.,
                            Color32::from_white_alpha((3. * row_hi).round() as u8),
                        );
                    }
                    if let Some(choice) = j.menu(&hover) {
                        command = Some((indices[k], choice));
                    }
                    let mut line = box_ui(u, row, ("job", indices[k]));
                    let u = &mut line;
                    let left = row.left() + 12.;
                    let right = row.right() - 10.;
                    let y = row.top();
                    let down = j.task.down;
                    let color = if down { MINT } else { LILAC };
                    glyph(
                        u,
                        pos2(left + 9., y + 29.),
                        if down { "\u{e896}" } else { "\u{e898}" },
                        17.,
                        color,
                    );
                    let done = j.m.done.load(Relaxed);
                    let total = j.m.total.load(Relaxed);
                    let paused = j.m.pause.load(Relaxed);
                    let frac = if j.status.starts_with("Completed") {
                        1.
                    } else {
                        (done as f32 / total.max(1) as f32).min(1.)
                    };
                    let active = j.active();
                    let failed = j.status.starts_with("Failed");
                    let prefix = if paused && active {
                        "Paused"
                    } else if active && done == 0 {
                        "Starting"
                    } else if active && j.m.sending.load(Relaxed) {
                        "Sending to drive"
                    } else if active && j.m.relay.load(Relaxed) {
                        "Staging on PC"
                    } else if active && down {
                        "Downloading"
                    } else if active {
                        "Uploading"
                    } else {
                        &j.status
                    };
                    let split = left + row.width() * 0.37;
                    label(
                        u,
                        rect(left + 30., y + 5., split - left - 48., 25.),
                        &j.task.name,
                        14.,
                        TEXT,
                        true,
                    );
                    label(
                        u,
                        rect(left + 30., y + 29., split - left - 45., 22.),
                        prefix,
                        12.5,
                        if failed { Color32::LIGHT_RED } else { MUTED },
                        false,
                    );
                    let width = right - split - 176.;
                    let progress = rect(split, y + 17., width, 5.);
                    u.painter().rect_filled(progress, 3., LINE);
                    if frac > 0. {
                        u.painter()
                            .rect_filled(rect(split, y + 17., width * frac, 5.), 3., color);
                    }
                    let detail = if total > 0 {
                        format!(
                            "{:.0}%   ·   {} / {}",
                            frac * 100.,
                            bytes(done),
                            bytes(total)
                        )
                    } else {
                        bytes(done)
                    };
                    label(
                        u,
                        rect(split, y + 28., width, 21.),
                        &detail,
                        12.,
                        MUTED,
                        false,
                    );
                    if active {
                        label(
                            u,
                            rect(right - 161., y + 7., 91., 23.),
                            &speed(j.speed),
                            13.,
                            color,
                            true,
                        );
                        if j.speed > 1. && total > done {
                            let secs = ((total - done) as f64 / j.speed).ceil() as u64;
                            label(
                                u,
                                rect(right - 161., y + 29., 90., 19.),
                                &format!("{}:{:02} left", secs / 60, secs % 60),
                                12.,
                                MUTED,
                                false,
                            );
                        }
                        if down
                            && !j.m.sending.load(Relaxed)
                            && action(
                                u,
                                rect(right - 66., y + 14., 31., 31.),
                                if paused { "\u{e768}" } else { "\u{e769}" },
                                "",
                                if paused {
                                    "Resume at saved byte"
                                } else {
                                    "Pause download"
                                },
                                TEXT,
                                HOVER,
                            )
                        {
                            j.m.pause.store(!paused, Relaxed)
                        }
                        if action(
                            u,
                            rect(right - 31., y + 14., 31., 31.),
                            "\u{e711}",
                            "",
                            "Cancel transfer",
                            MUTED,
                            HOVER,
                        ) {
                            j.m.cancel.store(true, Relaxed);
                        }
                    } else if j.status == "Queued" {
                        if action(
                            u,
                            rect(right - 76., y + 14., 76., 31.),
                            "",
                            "Cancel",
                            "Remove from queue",
                            TEXT,
                            HOVER,
                        ) {
                            j.status = "Cancelled".into()
                        }
                    } else if failed
                        || matches!(j.status.as_str(), "Cancelled" | "Interrupted" | "On hold")
                    {
                        if action(
                            u,
                            rect(right - 76., y + 14., 76., 31.),
                            "",
                            if matches!(j.status.as_str(), "Interrupted" | "On hold") {
                                "Resume"
                            } else {
                                "Retry"
                            },
                            "Retry transfer",
                            TEXT,
                            HOVER,
                        ) {
                            command = Some((
                                indices[k],
                                match j.status.as_str() {
                                    "Interrupted" => menus::JobAction::Restart,
                                    "On hold" => menus::JobAction::Continue,
                                    _ => menus::JobAction::Retry,
                                },
                            ));
                        }
                    } else {
                        glyph(u, pos2(right - 17., y + 29.), "\u{e73e}", 16., MINT);
                    }
                    hover.on_hover_text(format!("{}\n{}\n{}", j.task.src, j.task.dst, j.status));
                    rule(u, row, row.bottom() - 1.);
                }
            });
        if let Some((index, cmd)) = command {
            self.apply_job(u.ctx(), index, cmd)
        }
    }
}

fn explorer_pointer(c: &Context) -> Option<Pos2> {
    // OLE can deliver file drops without sending egui a pointer movement.
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(p: *mut Point) -> i32;
        fn WindowFromPoint(p: Point) -> isize;
        fn GetAncestor(hwnd: isize, flag: u32) -> isize;
        fn ScreenToClient(hwnd: isize, p: *mut Point) -> i32;
    }
    unsafe {
        let mut p = Point { x: 0, y: 0 };
        if GetCursorPos(&mut p) == 0 {
            return c.pointer_hover_pos();
        }
        let hwnd = GetAncestor(WindowFromPoint(Point { x: p.x, y: p.y }), 2);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd as *mut std::ffi::c_void, &mut pid);
        if pid != std::process::id() || ScreenToClient(hwnd, &mut p) == 0 {
            return None;
        }
        Some(pos2(
            p.x as f32 / c.pixels_per_point(),
            p.y as f32 / c.pixels_per_point(),
        ))
    }
}
fn companion(action: &str) -> std::io::Result<()> {
    let path = env::current_exe()?.with_file_name("OmniTools.exe");
    Command::new(path)
        .arg(action)
        .arg(std::process::id().to_string())
        .creation_flags(0x08000000)
        .spawn()?;
    Ok(())
}
impl eframe::App for App {
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        let requests = instance::take_requests();
        if !requests.is_empty() {
            c.send_viewport_cmd(ViewportCommand::Visible(true));
            c.send_viewport_cmd(ViewportCommand::Minimized(false));
            c.send_viewport_cmd(ViewportCommand::Focus);
            for link in requests {
                if !link.is_empty() && !self.queue_drive_item(&link) {
                    self.msg = "Could not queue that Google Drive item. Check the link and Downloads folder.".into();
                }
            }
        }
        c.request_repaint_after(std::time::Duration::from_millis(350));
        if c.input(|i| i.viewport().close_requested())
            && !self.closing
            && self
                .jobs
                .iter()
                .any(|j| j.active() || matches!(j.status.as_str(), "Queued" | "On hold"))
        {
            c.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm = true;
        }
        self.update_jobs(c);
        self.drive_link(c);
        if let Some((text, at)) = &self.completion_notice {
            if at.elapsed() < std::time::Duration::from_secs(5) {
                Area::new(Id::new("omni-completion-glass"))
                    .anchor(Align2::RIGHT_TOP, vec2(-24., 24.))
                    .show(c, |u| {
                        Frame::new().fill(Color32::from_rgba_unmultiplied(25, 35, 42, 224))
                            .stroke(Stroke::new(1., Color32::from_rgba_unmultiplied(180, 230, 240, 100)))
                            .corner_radius(14.).shadow(Shadow { offset: [0, 5], blur: 22, spread: 0, color: Color32::from_black_alpha(90) })
                            .inner_margin(Margin::symmetric(18, 13)).show(u, |u| {
                                u.horizontal(|u| { u.label(RichText::new("✓").color(GREEN).size(18.)); u.label(RichText::new(text).color(Color32::WHITE).strong()); });
                            });
                    });
            } else { self.completion_notice = None; }
        }
        let visible: Vec<_> = self
            .google
            .iter()
            .filter(|n| !self.st.hidden.contains(*n))
            .cloned()
            .collect();
        self.accounts.profiles.sync(
            c,
            &self.google,
            &visible,
            self.picker || self.setup || self.st.find,
        );
        if self
            .accounts
            .profiles
            .failed(shared::account(&self.panes[0].path))
        {
            if let Some(n) = self
                .tabs()
                .into_iter()
                .find(|n| self.accounts.profiles.available(n))
            {
                let picker = self.picker;
                self.switch(&n);
                self.picker = picker;
            }
        }
        if !self.confirm && self.config.is_none() && !self.setup {
            if c.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::K)) {
                self.st.palette = !self.st.palette;
                self.st.query.clear();
                self.picker = false;
                self.menu = None;
                self.shares.popup = false;
            }
            if !self.st.palette && !self.st.find && !self.picker && !c.wants_keyboard_input() {
                if c.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::T)) {
                    if let Some(name) = self.st.closed.take() {
                        self.switch(&name);
                    }
                }
                if c.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::W)) {
                    let n = shared::account(&self.panes[0].path).to_string();
                    if !n.is_empty() {
                        self.hide_tab(n)
                    }
                }
                if c.input(|i| i.key_pressed(Key::F11)) {
                    self.st.focus = !self.st.focus
                }
                let keys = [
                    Key::Num1,
                    Key::Num2,
                    Key::Num3,
                    Key::Num4,
                    Key::Num5,
                    Key::Num6,
                    Key::Num7,
                    Key::Num8,
                    Key::Num9,
                ];
                for (i, name) in self.tabs().into_iter().take(9).enumerate() {
                    if c.input_mut(|inp| inp.consume_key(Modifiers::CTRL, keys[i])) {
                        self.switch(&name);
                    }
                }
            }
        }
        if self.menu == Some(0) {
            self.menu = None;
            self.picker = true;
            self.shares.popup = false;
        }

        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(c, |u| {
                let screen = u.max_rect();
                self.backdrop(u, screen);
                let pad = if screen.width() > 1000. { 20. } else { 11. };
                let w = screen.width() - 2. * pad;
                let h = screen.height();
                let mut send = None;
                let queue = self.expanded && !self.jobs.is_empty();
                let compact = h < 640. && queue;
                let target_top = if self.st.focus {
                    12.
                } else if compact {
                    58.
                } else {
                    122.
                };
                let top = smooth_target(c, Id::new("layout-top-motion"), target_top, 0.22);
                let focus_mix = c.animate_bool_with_time_and_easing(
                    Id::new("chrome-focus-motion"),
                    !self.st.focus,
                    0.20,
                    ease_out_cubic,
                );
                let header_mix = c.animate_bool_with_time_and_easing(
                    Id::new("chrome-header-motion"),
                    !self.st.focus && !compact,
                    0.20,
                    ease_out_cubic,
                );
                if focus_mix > 0.01 {
                    let strip = rect(pad, top - 49., w, 44.);
                    let mut bar_ui = box_ui(u, strip, "account-bar");
                    bar_ui.set_opacity(focus_mix.max(0.01));
                    self.account_bar(&mut bar_ui, strip);
                }

                let a = shared::account(&self.panes[0].path);
                let account = if self.google.iter().any(|g| g == a) {
                    a
                } else {
                    ""
                };
                self.shares
                    .sync(c, account, c.input(|i| i.key_pressed(Key::F5)));
                let wide = w >= 944. && !self.st.focus;
                if wide {
                    self.shares.popup = false;
                }

                if self.menu.is_none()
                    && !self.setup
                    && !self.picker
                    && !self.confirm
                    && c.input(|i| i.key_pressed(Key::F5))
                {
                    for p in &mut self.panes {
                        if !p.path.is_empty() {
                            p.go(p.path.clone());
                        }
                    }
                }
                if header_mix > 0.01 {
                    let head = rect(pad, -12. * (1. - header_mix), w, 68.);
                    let mut head_ui = box_ui(u, head, "header");
                    head_ui.set_opacity(header_mix.max(0.01));
                    self.header(&mut head_ui, head)
                }
                let queue_motion = c.animate_bool_with_time_and_easing(
                    Id::new("transfer-queue-motion"),
                    queue,
                    0.22,
                    ease_out_cubic,
                );
                let th = if queue_motion > 0.005 {
                    (h * 0.37).min(h - top - 354.).max(120.) * queue_motion
                } else {
                    0.
                };
                let bottom = h - 72. - th;
                let hidden = self.shares.hidden || self.st.auto;
                let reveal = self.st.auto
                    && c.pointer_hover_pos()
                        .is_some_and(|p| p.x < if self.shares.hidden { 32. } else { 310. });
                if self.st.auto {
                    self.shares.hidden = !reveal
                }
                let nav_open = wide && (!hidden || reveal) && !self.shares.account.is_empty();
                let nav_mix = c.animate_bool_with_time_and_easing(
                    Id::new("sidebar-motion"),
                    nav_open,
                    0.22,
                    ease_out_cubic,
                );
                let full_nav = (w * 0.232).clamp(232., 352.);
                let nav = full_nav * nav_mix;
                if nav > 4. {
                    let clip = rect(pad, top, nav, bottom - top - 8.);
                    let slide = rect(
                        pad - full_nav * (1. - nav_mix),
                        top,
                        full_nav,
                        bottom - top - 8.,
                    );
                    let mut side_ui = box_ui(u, slide, "sidebar");
                    side_ui.set_clip_rect(clip.intersect(u.clip_rect()));
                    side_ui.set_opacity(nav_mix.max(0.01));
                    if let Some(key) = self.shares.show(
                        &mut side_ui,
                        slide,
                        &self.panes[0].path,
                        &self.panes[0].owner,
                    ) {
                        self.shares.navigate(&mut self.panes[0], key)
                    }
                }
                let delta = if nav > 0.5 { nav + 12. * nav_mix } else { 0. };
                let tw = (w - delta - 14.) / 2.;
                let title = self.panes[0]
                    .owner
                    .clone()
                    .unwrap_or_else(|| self.shares.title(&self.panes[0].path));
                self.panes[0].portrait = self
                    .accounts
                    .profiles
                    .photo(shared::account(&self.panes[0].path));
                self.panes[0].location = if title.starts_with("My Drive  ·") {
                    self.accounts
                        .profiles
                        .subtitle(shared::account(&self.panes[0].path))
                } else {
                    title
                };

                for i in 0..2 {
                    let r = rect(
                        pad + delta + i as f32 * (tw + 14.),
                        top,
                        tw,
                        bottom - top - 8.,
                    );
                    self.panes[i].drive_title = if i == 0 {
                        self.accounts.label(shared::account(&self.panes[0].path))
                    } else {
                        String::new()
                    };
                    self.panes[i].show(
                        &mut box_ui(u, r, ("pane", i)),
                        r,
                        i,
                        &mut self.menu,
                        &mut send,
                    );
                    if i == 0
                        && !self.setup
                        && !self.picker
                        && self.config.is_none()
                        && !self.confirm
                        && !self.shares.popup
                        && self.menu.is_none()
                        && !self.link.open
                        && !self.st.tool
                        && !self.st.find
                        && !self.st.palette
                        && self.policy.is_none()
                        && c.input(|i| {
                            !i.raw.hovered_files.is_empty() || !i.raw.dropped_files.is_empty()
                        })
                        && explorer_pointer(c).is_some_and(|p| r.contains(p))
                    {
                        if c.input(|i| !i.raw.hovered_files.is_empty()) {
                            u.painter().rect_stroke(
                                r.shrink(2.),
                                8.,
                                Stroke::new(3., MINT),
                                StrokeKind::Inside,
                            );
                            u.painter().text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                "Drop to upload here",
                                FontId::proportional(22.),
                                MINT,
                            );
                        }
                        let files = c.input(|i| i.raw.dropped_files.clone());
                        if !files.is_empty() {
                            let items = files
                                .into_iter()
                                .filter_map(|f| {
                                    let p = f.path?;
                                    let meta = p.metadata().ok()?;
                                    Some(Task {
                                        src: p.to_str()?.to_owned(),
                                        name: p.file_name()?.to_str()?.to_owned(),
                                        dst: String::new(),
                                        dir: meta.is_dir(),
                                        size: if meta.is_dir() { 0 } else { meta.len() },
                                        down: false,
                                    })
                                })
                                .collect();
                            send = Some(Drag { items, side: 1 });
                        }
                    }
                }
                if let Some(d) = send {
                    self.queue(d)
                }
                if let Some(d) = DragAndDrop::payload::<Drag>(c) {
                    if let Some(p) = c.pointer_hover_pos() {
                        c.set_cursor_icon(CursorIcon::Grabbing);
                        let paint = c.layer_painter(LayerId::new(Order::Tooltip, Id::new("drag")));
                        let text = format!(
                            "{}  ·  {} items",
                            if d.side == 0 { "Download" } else { "Upload" },
                            d.items.len()
                        );
                        let rr = rect((p.x + 12.).min(screen.right() - 176.), p.y + 12., 172., 35.);
                        paint.rect_filled(rr, 17., ACTIVE);
                        paint.text(
                            rr.center(),
                            Align2::CENTER_CENTER,
                            text,
                            face("strong", 14.),
                            TEXT,
                        );
                    }
                }
                let player = rect(0., h - 72., screen.width(), 72.);
                if th > 8. {
                    let rr = rect(pad, bottom, w, th - 4.);
                    let mut q_ui = box_ui(u, rr, "transfers");
                    q_ui.set_opacity(queue_motion.clamp(0.01, 1.));
                    self.transfers(&mut q_ui, rr);
                }
                self.player(&mut box_ui(u, player, "player"), player);
            });
        self.extras(c);
        self.persist();
        if self.shares.popup {
            let mut open = true;
            panels::panel(c, "Shared locations", "\u{e716}", 390., &mut open, |u| {
                let (rr, _) = u.allocate_exact_size(
                    vec2(
                        u.available_width(),
                        (c.screen_rect().height() - 155.).min(600.),
                    ),
                    Sense::hover(),
                );
                if let Some(key) = self.shares.show(
                    &mut box_ui(u, rr, "popnav"),
                    rr,
                    &self.panes[0].path,
                    &self.panes[0].owner,
                ) {
                    self.shares.navigate(&mut self.panes[0], key);
                    self.shares.popup = false;
                }
            });
            if !open {
                self.shares.popup = false
            }
        }
        if let Some(i) = self.menu.filter(|i| *i == 1) {
            let mut open = true;
            panels::panel(c, "Computer locations", "\u{e7f4}", 510., &mut open, |u| {
                for r in self.roots.iter().filter(|p| !p.ends_with(':')) {
                    if panels::link(u, "\u{e8b7}", r) {
                        self.panes[i].go(r.clone());
                        self.menu = None;
                    }
                }
            });
            if !open {
                self.menu = None;
            }
        }
        if self.picker || self.setup || self.config.is_some() {
            let mut open = true;
            panels::panel(
                c,
                if self.setup {
                    "Add Google Drive"
                } else if self.config.is_some() {
                    "Connecting"
                } else {
                    "Accounts"
                },
                "\u{e77b}",
                565.,
                &mut open,
                |u| self.sign_in(c, u),
            );
            if !open {
                self.picker = false;
                self.setup = false;
                if let Some(mut p) = self.config.take() {
                    let _ = p.kill();
                    let _ = p.wait();
                    let _ = vault::forget(&self.pending);
                    self.roots();
                }
            }
        }
        if let Some((heading, body)) = self.policy {
            let mut open = true;
            panels::panel(c, heading, "\u{e946}", 550., &mut open, |u| {
                ScrollArea::vertical()
                    .id_salt(heading)
                    .max_height(c.screen_rect().height() * 0.65)
                    .show(u, |u| {
                        u.label(body);
                    });
            });
            if !open {
                self.policy = None;
            }
        }
        if let Some(name) = self.removing.clone() {
            let mut open = true;
            panels::panel(
                c,
                "Remove local connection?",
                "\u{e74d}",
                490.,
                &mut open,
                |u| {
                    u.label(format!("Remove {} from Omni on this PC? This deletes the saved sign-in. Cloud files and downloaded copies stay in place.",self.accounts.label(&name)));
                    u.label("To revoke online access, remove the app in Google Account connections. This may affect other sign-ins using the same authorization.");
                    u.hyperlink_to(
                        "Open Google Account connections",
                        "https://myaccount.google.com/connections",
                    );
                    let idle =
                        !self.jobs.iter().any(|j| {
                            j.active() || matches!(j.status.as_str(), "Queued" | "On hold")
                        }) && self.config.is_none();
                    if !idle {
                        u.label("Finish or cancel pending transfers and sign-ins first.");
                    }
                    u.horizontal(|u|{
 if u.button("Cancel").clicked(){self.removing=None;}
 if u.add_enabled(idle,Button::new("Remove from this PC")).clicked(){
 match vault::forget(&name){
 Ok(())=>{
 self.accounts.profiles.forget(&name);self.accounts.previous.remove(&name);self.st.reset_removed(&name);self.st.hidden.remove(&name);self.st.order.retain(|n|n!=&name);self.st.closed=None;self.st.tint.remove(&name);self.st.bookmarks.retain(|k,_|shared::account(k)!=name);self.jobs.retain(|j|shared::account(&j.task.src)!=name&&shared::account(&j.task.dst)!=name); self.accounts.saved=accounts::saved();
 self.panes[0]=Pane::default();self.shares=shared::Shared::default();self.roots();
 self.msg="Local account removed. Choose another location in Accounts.".into();self.picker=true;},
 Err(e)=>self.msg=e
 }self.removing=None;
 }
 });
                },
            );
            if !open {
                self.removing = None;
            }
        }
        if self.confirm {
            let mut open = true;
            panels::panel(
                c,
                "Close Omni Explorer?",
                "\u{e7e8}",
                470.,
                &mut open,
                |u| {
                    u.label(
                        "Save the queue and close? Downloads with checksums can resume later. Uploads and drive copies restart.",
                    );
                    if u.button("Keep transferring in tray").clicked() {
                        self.confirm = false;
                        if companion("tray").is_err() {
                            self.msg =
                                "Restore OmniTools.exe from the Windows package to use the tray."
                                    .into();
                        }
                    }
                    if u.button("Keep working").clicked() {
                        self.confirm = false;
                    }
                    if u.button("Save queue and exit").clicked() {
                        self.closing = true;
                        self.confirm = false;
                        for j in &self.jobs {
                            j.m.suspend.store(true, Relaxed);
                            j.m.cancel.store(true, Relaxed)
                        }
                        c.request_repaint();
                    }
                },
            );
            if !open {
                self.confirm = false;
            }
        }
        if c.input(|i| i.key_pressed(Key::Escape)) {
            if self.policy.take().is_some() {
                return;
            }
            self.menu = None;
            self.confirm = false;
            self.shares.popup = false;
            self.picker = false;
            self.removing = None;
            self.setup = false;
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if let Some(mut p) = self.config.take() {
            let _ = p.kill();
            let _ = p.wait();
            let _ = vault::forget(&self.pending);
        }
    }
}
fn main() -> eframe::Result {
    let args: Vec<String> = env::args().collect();
    if args.get(1).is_some_and(|a| a == "--native-host" || a == CHROME_ORIGIN) {
        native_host();
        return Ok(());
    }
    let link = args.iter().position(|arg| arg == "--drive-link")
        .and_then(|index| args.get(index + 1))
        .map(String::as_str);
    let Some(_window_lock) = instance::launch(link).map_err(|error| {
        eframe::Error::AppCreation(Box::new(error))
    })? else {
        return Ok(());
    };
    let mut app = App::default();
    app.accounts.load();
    app.restore();
    install_chrome_host();
    if app.st.check_updates {
        let _ = companion("auto");
    }
    app.roots();
    let cloud = app
        .tabs()
        .first()
        .map(|s| format!("{s}:/"))
        .unwrap_or_default();
    app.panes[0].go(cloud);
    app.panes[1].go(app
        .roots
        .iter()
        .find(|r| r.ends_with("/Downloads"))
        .unwrap_or(&app.roots[0])
        .clone());
    let im = image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/omni.png")))
        .unwrap()
        .into_rgba8();
    let icon = IconData {
        rgba: im.into_raw(),
        width: 256,
        height: 256,
    };
    eframe::run_native(
        "Omni Explorer v0.9.5",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_icon(icon.clone())
                .with_inner_size([1320., 824.])
                .with_min_inner_size([680., 510.])
                .with_drag_and_drop(true),
            ..Default::default()
        },
        Box::new(move |cc| {
            let mut defs = FontDefinitions::default();
            for (name, file) in [
                ("regular", "segoeui"),
                ("strong", "seguisb"),
                ("symbols", "segmdl2"),
            ] {
                let family = if name == "regular" {
                    FontFamily::Proportional
                } else {
                    FontFamily::Name(name.into())
                };
                if let Ok(bytes) = std::fs::read(format!("C:/Windows/Fonts/{file}.ttf")) {
                    defs.font_data
                        .insert(name.to_string(), FontData::from_owned(bytes).into());
                    defs.families
                        .entry(family)
                        .or_default()
                        .insert(0, name.to_owned());
                } else {
                    defs.families
                        .insert(family, defs.families[&FontFamily::Proportional].clone());
                }
            }
            cc.egui_ctx.set_fonts(defs);
            cc.egui_ctx.set_visuals(Visuals::dark());
            cc.egui_ctx.style_mut(|s| {
                s.visuals.window_fill = PANEL;
                s.visuals.panel_fill = PANEL;
                s.visuals.window_stroke = Stroke::new(1_f32, LINE);
                s.visuals.widgets.noninteractive.bg_fill = PANEL;
                s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
                for state in [
                    &mut s.visuals.widgets.inactive,
                    &mut s.visuals.widgets.hovered,
                    &mut s.visuals.widgets.active,
                ] {
                    state.corner_radius = CornerRadius::same(10);
                    state.weak_bg_fill = HOVER;
                    state.bg_stroke = Stroke::NONE;
                }
                s.visuals.widgets.hovered.weak_bg_fill = ACTIVE;
                s.visuals.hyperlink_color = MINT;
                s.visuals.menu_corner_radius = CornerRadius::same(14);
                s.spacing.menu_margin = Margin::same(9);
                s.visuals.override_text_color = Some(TEXT);
                s.visuals.window_corner_radius = CornerRadius::same(14);
                s.visuals.widgets.hovered.bg_fill = ACTIVE;
                s.visuals.widgets.active.bg_fill = Color32::from_rgb(50, 81, 93);
                s.visuals.extreme_bg_color = BG;
                s.animation_time = 0.18;
                s.visuals.widgets.inactive.bg_fill = HOVER;
                s.visuals.selection.bg_fill = ACTIVE;
                s.spacing.button_padding = vec2(12., 7.);
                s.spacing.window_margin = Margin::same(18);
                s.text_styles
                    .insert(TextStyle::Body, FontId::proportional(14.));
            });
            app.logo = Some(cc.egui_ctx.load_texture(
                "omni",
                ColorImage::from_rgba_unmultiplied([256, 256], &icon.rgba),
                TextureOptions::LINEAR,
            ));
            Ok(Box::new(app))
        }),
    )
}

#[test]
fn desktop_import_requires_installed_credentials() {
    let f = tempfile::NamedTempFile::new().unwrap();
    for (key, valid) in [("web", false), ("installed", true)] {
        let data = serde_json::json!({(key):{"client_id":"example.apps.googleusercontent.com","client_secret":"sample"}});
        std::fs::write(f.path(), data.to_string()).unwrap();
        assert_eq!(client(f.path()).is_some(), valid);
    }
    std::fs::write(f.path(), "{}").unwrap();
    assert!(client(f.path()).is_none());
}
