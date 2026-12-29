use super::*;
#[derive(Default)]
pub struct Link {
    pub open: bool,
    pub url: String,
    pub dest: String,
}
impl App {
    pub fn queue_drive_item(&mut self, link: &str) -> bool {
        let Some((url, id)) = parse(link) else { return false };
        let Some(root) = downloads_folder() else { return false };
        self.queue_link(url, id, &root);
        self.expanded = true;
        true
    }
    pub fn drive_link(&mut self, c: &Context) {
        if !self.link.open
            && c.input(|i| {
                i.modifiers.ctrl
                    && i.modifiers.shift
                    && (i.key_pressed(Key::V)
                        || i.events.iter().any(|e| matches!(e, Event::Paste(_))))
            })
        {
            self.link.url = c.input_mut(|i| {
                let mut url = String::new();
                i.events.retain(|e| {
                    if let Event::Paste(text) = e {
                        if let Some((valid, _)) = parse(text) {
                            url = valid;
                        }
                        return false;
                    }
                    true
                });
                url
            });
            self.st.find = false;
            self.st.tool = false;
            self.st.palette = false;
            self.link.open = true;
        }
        if !self.link.open {
            return;
        }
        if self.link.dest.is_empty() {
            self.link.dest = self.panes[1].path.clone();
        }
        let mut open = true;
        panels::panel(
            c,
            "Download public Drive link",
            "\u{e71b}",
            560.,
            &mut open,
            |u| {
                u.label("Paste a public Google Drive file or folder link.");
                u.add(
                    TextEdit::singleline(&mut self.link.url)
                        .hint_text("https://drive.google.com/…")
                        .desired_width(f32::INFINITY),
                );
                u.label("Destination folder");
                u.add(TextEdit::singleline(&mut self.link.dest).desired_width(f32::INFINITY));
                u.small("Files and folders keep their Drive names. Google download limits apply. Resume depends on Google supporting partial downloads.");
                if u.button("Download").clicked() {
                    match parse(&self.link.url){
 Some((url,id)) if Path::new(&self.link.dest).is_absolute() =>{
 let root = Path::new(&self.link.dest).to_path_buf();
 self.queue_link(url, id, &root);
 self.link.open=false;
 },
 _=>self.msg="Use a drive.google.com file or folder link and an absolute destination path.".into()
 }
                }
                u.label(&self.msg);
            },
        );
        if !open {
            self.link.open = false;
        }
    }
}
pub(super) fn parse(s: &str) -> Option<(String, String)> {
    let s = s.trim();
    let rest = s.strip_prefix("https://drive.google.com/")?;
    if s.len() > 2048 || s.chars().any(|c| c.is_control() || c == '\\') {
        return None;
    }
    let id = if let Some((_, t)) = rest.split_once("/d/") {
        t.split(['/', '?', '#']).next()?
    } else if let Some((_, t)) = rest.split_once("folders/") {
        t.split(['/', '?', '#']).next()?
    } else {
        rest.split_once('?')?
            .1
            .split('&')
            .find_map(|x| x.strip_prefix("id="))?
    };
    if id.len() < 10
        || id.len() > 200
        || !id
            .bytes()
            .all(|x| x.is_ascii_alphanumeric() || x == b'_' || x == b'-')
    {
        return None;
    }
    Some((s.into(), id.into()))
}
fn helper() -> std::io::Result<std::path::PathBuf> {
    Ok(env::current_exe()?.with_file_name("DriveLink").join("OmniDriveLink.exe"))
}

pub fn resolve_name(url: &str) -> Option<String> {
    let output = Command::new(helper().ok()?)
        .args(["--name", url])
        .creation_flags(0x08000000)
        .output()
        .ok()?;
    if !output.status.success() { return None; }
    let name = String::from_utf8(output.stdout).ok()?;
    let name = name.trim();
    (!name.is_empty() && name.len() <= 1024 && !name.chars().any(char::is_control))
        .then(|| name.to_owned())
}

fn hide_staging_folder(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetFileAttributesW(path: *const u16, attributes: u32) -> i32;
    }
    let wide: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe { SetFileAttributesW(wide.as_ptr(), 0x2); }
}

pub fn download(t: &Task, m: &transfer::Meter) -> Result<(), String> {
    use std::{
        io::{BufRead, BufReader, Read},
        process::Stdio,
        time::Duration,
    };
    let base = Path::new(&t.dst);
    let stage = tempfile::Builder::new()
        .prefix(".omni-")
        .suffix(".part")
        .tempdir_in(base.parent().ok_or("Missing destination folder")?)
        .map_err(|e| e.to_string())?;
    let output = stage.path();
    hide_staging_folder(output);
    let mut folder_named = !t.dir;
    loop {
        if m.cancel.load(Relaxed) {
            return Err("Cancelled".into());
        }
        while m.pause.load(Relaxed) {
            if m.cancel.load(Relaxed) {
                return Err("Cancelled".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut p = Command::new(helper().map_err(|e| e.to_string())?)
        .arg(&t.src)
        .arg(output)
        .arg(m.limit.load(Relaxed).to_string())
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
        let out = p.stdout.take().unwrap();
        let error = p.stderr.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Ok(n) = line.parse::<u64>() {
                    let _ = tx.send(n);
                }
            }
        });
        let errors = spawn(move || {
            let mut text = String::new();
            let _ = BufReader::new(error).take(16384).read_to_string(&mut text);
            text
        });
        loop {
            if !folder_named {
                if let Some(dir) = std::fs::read_dir(output).ok().into_iter().flatten()
                    .flatten().find(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                {
                    if let Ok(mut name) = m.drive_folder_name.lock() {
                        *name = Some(dir.file_name().to_string_lossy().into_owned());
                        folder_named = true;
                    }
                }
            }
            while let Ok(n) = rx.try_recv() {
                m.done.store(n, Relaxed);
            }
            if m.cancel.load(Relaxed) || m.pause.load(Relaxed) {
                let _ = p.kill();
                let _ = p.wait();
                let _ = reader.join();
                let _ = errors.join();
                break;
            }
            match p.try_wait() {
                Ok(Some(code)) => {
                    let _ = reader.join();
                    while let Ok(n) = rx.try_recv() {
                        m.done.store(n, Relaxed);
                    }
                    let text = errors.join().unwrap_or_default();
                    m.total.store(m.done.load(Relaxed), Relaxed);
                    return if code.success() {
                        let path = publish_file(stage.path()).map_err(|e| e.to_string())?;
                        if let Ok(mut published) = m.published.lock() {
                            *published = Some(path);
                        }
                        Ok(())
                    } else {
                        Err(format!(
                            "Google Drive download failed. Check public sharing and download limits. {text}"
                        ))
                    };
                }
                Err(e) => {
                    let _ = p.kill();
                    let _ = p.wait();
                    return Err(e.to_string());
                }
                _ => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    }
}
#[test]
fn links() {
    assert!(parse("https://drive.google.com/file/d/abcdefghijk/view").is_some());
    assert!(parse("https://drive.google.com/drive/folders/abcdefghijk?usp=sharing").is_some());
    assert!(parse("https://drive.google.com.evil.com/file/d/abcdefghijk").is_none());
}
#[test]
fn shortcut_from_search() {
    let mut app = App::default();
    app.st.find = true;
    let url = "https://drive.google.com/drive/folders/abcdefghijk?usp=sharing";
    let mut input = RawInput::default();
    input.modifiers.ctrl = true;
    input.modifiers.shift = true;
    input.events.push(Event::Paste(url.into()));
    let ctx = Context::default();
    let mut fonts = FontDefinitions::default();
    fonts.families.insert(
        FontFamily::Name("symbols".into()),
        fonts.families[&FontFamily::Proportional].clone(),
    );
    fonts.families.insert(
        FontFamily::Name("strong".into()),
        fonts.families[&FontFamily::Proportional].clone(),
    );
    ctx.set_fonts(fonts);
    let _ = ctx.run(input, |ctx| app.drive_link(ctx));
    assert!(app.link.open && !app.st.find);
    assert_eq!(app.link.url, url);
    assert!(app.jobs.is_empty());
}

fn downloads_folder() -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetKnownFolderPath(
            id: *const u128,
            flags: u32,
            token: isize,
            out: *mut *mut u16,
        ) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(p: *mut u16);
    }
    // FOLDERID_Downloads
    let id = u128::from_le_bytes([
        0x90, 0xe2, 0x4d, 0x37, 0x3f, 0x12, 0x65, 0x45, 0x91, 0x64, 0x39, 0xc4, 0x92, 0x5e, 0x46,
        0x7b,
    ]);
    unsafe {
        let mut ptr = std::ptr::null_mut();
        let result = SHGetKnownFolderPath(&id, 0x8000, 0, &mut ptr);
        if ptr.is_null() {
            return None;
        }
        let path = if result >= 0 {
            let mut len = 0;
            while *ptr.add(len) != 0 {
                len += 1;
            }
            Some(std::path::PathBuf::from(std::ffi::OsString::from_wide(
                std::slice::from_raw_parts(ptr, len),
            )))
        } else {
            None
        };
        CoTaskMemFree(ptr);
        path
    }
}

impl App {
    pub fn paste_download(&mut self) {
        let text = arboard::Clipboard::new()
            .and_then(|mut c| c.get_text())
            .unwrap_or_default();
        self.expanded = true;
        let Some((src, id)) = parse(&text) else {
            self.msg = "Copy a public Google Drive file or folder link first.".into();
            return;
        };
        let Some(root) = downloads_folder() else {
            self.msg = "Windows Downloads folder is unavailable.".into();
            return;
        };
        self.queue_link(src, id, &root);
    }

    fn queue_link(&mut self, src: String, id: String, root: &Path) {
        let dir = src
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .contains("/folders/");
        let name = format!("Drive-{id}");
        let dst = child(&root.to_string_lossy().replace('\\', "/"), &name);
        let count = self.jobs.len();
        self.add_job(
            Task {
                src,
                dst,
                name,
                dir,
                down: true,
                size: 0,
            },
            false,
        );
        self.msg = if self.jobs.len() == count {
            "This Drive link is already queued.".into()
        } else {
            "Google Drive download queued in Downloads.".into()
        };
    }
}

fn publish_file(stage: &Path) -> std::io::Result<std::path::PathBuf> {
    use std::io::{Error, ErrorKind};
    let mut entries = std::fs::read_dir(stage)?;
    let file = entries
        .next()
        .ok_or(Error::other("Google returned no file"))??;
    if entries.next().is_some() || file.file_type()?.is_symlink() {
        return Err(Error::other("Expected one Google Drive item"));
    }
    let path = file.path();
    let root = stage.parent().ok_or(Error::other("Missing destination"))?;
    for i in 0..10000 {
        let mut name = file.file_name();
        if i > 0 {
            let is_dir = file.file_type()?.is_dir();
            name = if is_dir { file.file_name() } else {
                path.file_stem().unwrap_or(path.as_os_str()).to_owned()
            };
            name.push(format!(" ({i})"));
            if let Some(ext) = path.extension().filter(|_| !is_dir) {
                name.push(".");
                name.push(ext);
            }
        }
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileW(from: *const u16, to: *const u16) -> i32;
        }
        let wide = |p: &Path| {
            p.as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>()
        };
        let destination = root.join(name);
        if unsafe { MoveFileW(wide(&path).as_ptr(), wide(&destination).as_ptr()) } != 0 {
            return Ok(destination);
        }
        let err = Error::last_os_error();
        if err.kind() != ErrorKind::AlreadyExists {
            return Err(err);
        }
    }
    Err(Error::other("Too many copies in Downloads"))
}

#[test]
fn paste_queue_and_collision() {
    assert!(downloads_folder().unwrap().is_absolute());
    let root = tempfile::tempdir().unwrap();
    let mut app = App::default();
    for url in [
        "https://drive.google.com/file/d/abcdefghijk/view",
        "https://drive.google.com/file/d/abcdefghijk/view",
        "https://drive.google.com/drive/folders/lmnopqrstuv",
    ] {
        let (src, id) = parse(url).unwrap();
        app.queue_link(src, id, root.path());
    }
    assert_eq!(app.jobs.len(), 2);
    assert!(!app.jobs[0].task.dir && app.jobs[1].task.dir);
    let stage = tempfile::tempdir_in(root.path()).unwrap();
    std::fs::write(root.path().join("pic.jpg"), b"old").unwrap();
    std::fs::write(stage.path().join("pic.jpg"), b"new").unwrap();
    publish_file(stage.path()).unwrap();
    assert_eq!(std::fs::read(root.path().join("pic.jpg")).unwrap(), b"old");
    assert_eq!(
        std::fs::read(root.path().join("pic (1).jpg")).unwrap(),
        b"new"
    );
}

