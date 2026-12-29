use super::{child, run, vault};
use std::os::windows::process::CommandExt;
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread::{JoinHandle, sleep, spawn},
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
#[derive(Default)]
pub struct Meter {
    pub drive_folder_name: std::sync::Mutex<Option<String>>,
    pub published: std::sync::Mutex<Option<std::path::PathBuf>>,
    pub limit: AtomicU64,
    pub replace: AtomicBool,
    pub suspend: AtomicBool,
    pub relay: AtomicBool,
    pub sending: AtomicBool,
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub pause: AtomicBool,
    pub cancel: AtomicBool,
    pub skipped: AtomicU64,
    pub files: AtomicU64,
    pub offset: AtomicU64,
}
#[derive(Clone)]
pub struct Task {
    pub src: String,
    pub dst: String,
    pub name: String,
    pub dir: bool,
    pub down: bool,
    pub size: u64,
}
pub struct Job {
    pub task: Task,
    pub m: Arc<Meter>,
    pub worker: Option<JoinHandle<Result<()>>>,
    pub status: String,
    pub speed: f64,
    last: (Instant, u64),
    drive_name: Option<JoinHandle<Option<String>>>,
    asked_drive_name: bool,
}
impl Job {
    pub fn new(task: Task) -> Self {
        let m = Arc::new(Meter::default());
        m.total.store(task.size, Relaxed);
        Self {
            task,
            m,
            worker: None,
            status: "Queued".into(),
            speed: 0.,
            last: (Instant::now(), 0),
            drive_name: None,
            asked_drive_name: false,
        }
    }
    pub fn active(&self) -> bool {
        self.worker.is_some()
    }
    pub fn start(&mut self) {
        let t = self.task.clone();
        self.m
            .relay
            .store(t.down && !Path::new(&t.dst).is_absolute(), Relaxed);
        let m = self.m.clone();
        self.status = "Transferring".into();
        self.last = (Instant::now(), 0);
        self.worker = Some(spawn(move || {
            if t.down && !Path::new(&t.dst).is_absolute() {
                relay(&t, &m)
            } else if t.down {
                download(&t, &m)
            } else {
                upload(&t, &m)
            }
        }))
    }
    pub fn tick(&mut self) -> bool {
        if self.task.name.starts_with("Drive-")
            && matches!(self.status.as_str(), "Queued" | "On hold" | "Interrupted" | "Transferring")
            && !self.asked_drive_name
            && super::drive_link::parse(&self.task.src).is_some()
        {
            self.asked_drive_name = true;
            let url = self.task.src.clone();
            self.drive_name = Some(spawn(move || super::drive_link::resolve_name(&url)));
        }
        if self.drive_name.as_ref().is_some_and(|worker| worker.is_finished()) {
            if let Some(name) = self.drive_name.take().and_then(|worker| worker.join().ok().flatten()) {
                self.task.name = name;
            }
        }
        if let Some(name) = self.m.drive_folder_name.lock().ok().and_then(|mut name| name.take()) {
            self.task.name = name;
            self.drive_name = None;
        }
        if !self.active() {
            return false;
        }
        let done = self.m.done.load(Relaxed);
        let dt = self.last.0.elapsed().as_secs_f64();
        if dt >= 0.6 {
            let measured = done.saturating_sub(self.last.1) as f64 / dt;
            self.speed = if self.speed == 0. {
                measured
            } else {
                self.speed * 0.58 + measured * 0.42
            };
            if self.speed < 1. {
                self.speed = 0.
            }
            self.last = (Instant::now(), done);
        }
        if self.m.pause.load(Relaxed) {
            self.speed = 0.;
            self.last = (Instant::now(), done);
        }
        if self.worker.as_ref().unwrap().is_finished() {
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Worker stopped".into()));
            self.status = match result {
                Ok(()) => {
                    if let Some(path) = self.m.published.lock().ok().and_then(|mut path| path.take()) {
                        if let Some(name) = path.file_name() {
                            self.task.name = name.to_string_lossy().into_owned();
                        }
                        self.task.dst = path.to_string_lossy().into_owned();
                        self.drive_name = None;
                    }
                    let n = self.m.skipped.load(Relaxed);
                    if n > 0 {
                        format!("Done · {n} skipped")
                    } else {
                        "Completed".into()
                    }
                }
                Err(_) if self.m.suspend.load(Relaxed) => "Interrupted".into(),
                Err(_) if self.m.cancel.load(Relaxed) => "Cancelled".into(),
                Err(e) => format!("Failed · {e}"),
            };
            self.speed = 0.;
            return true;
        }
        false
    }
}
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn upload(t: &Task, m: &Arc<Meter>) -> Result<()> {
    let mut cmd = vault::command(&t.dst)?;
    cmd.args([
        if t.dir { "copy" } else { "copyto" },
        &t.src,
        &t.dst,
        if m.replace.load(Relaxed) && !t.dir {
            "--ignore-times"
        } else {
            "--ignore-existing"
        },
        "--stats",
        "350ms",
        "--stats-log-level",
        "NOTICE",
        "--use-json-log",
        "--retries",
        "2",
        "--transfers",
        "3",
    ]);
    bandwidth(&mut cmd, m);
    if t.dir {
        cmd.arg("--create-empty-src-dirs");
    }
    let mut proc = Process(
        cmd.creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(err)?,
    );
    let stderr = proc.0.stderr.take().unwrap();
    let meter = m.clone();
    let reader = spawn(move || {
        let mut error = String::new();
        for line in BufReader::new(stderr).lines().map_while(|x| x.ok()) {
            if let Ok(j) = serde_json::from_str::<serde_json::Value>(&line) {
                if j["level"] == "error" {
                    error = j["msg"].as_str().unwrap_or("").to_owned();
                }
                if let Some(n) = j["stats"]["bytes"].as_u64() {
                    meter.done.store(n, Relaxed);
                    meter
                        .total
                        .store(j["stats"]["totalBytes"].as_u64().unwrap_or(n), Relaxed);
                    meter
                        .files
                        .store(j["stats"]["transfers"].as_u64().unwrap_or(0), Relaxed);
                    meter
                        .skipped
                        .store(j["stats"]["checks"].as_u64().unwrap_or(0), Relaxed);
                }
            }
        }
        error
    });
    loop {
        if m.cancel.load(Relaxed) {
            return Err("Cancelled".into());
        }
        if let Some(status) = proc.0.try_wait().map_err(err)? {
            let detail = reader.join().unwrap_or_default();
            if status.success() {
                return Ok(());
            }
            return Err(if detail.is_empty() {
                "Upload interrupted. Check the connection.".into()
            } else {
                detail
            });
        }
        sleep(Duration::from_millis(90))
    }
}
fn err(e: impl ToString) -> String {
    e.to_string()
}
fn safe(s: &str) -> bool {
    s.split('/').all(|v| {
        let base = v
            .split('.')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        !v.is_empty()
            && !v.ends_with([' ', '.'])
            && !v.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
            && !v.chars().any(|c| c.is_control())
            && !matches!(
                base.as_str(),
                "NUL" | "CON" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
            )
            && !(base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")))
    })
}
fn wait(m: &Meter) -> Result<()> {
    while m.pause.load(Relaxed) && !m.cancel.load(Relaxed) {
        sleep(Duration::from_millis(60))
    }
    if m.cancel.load(Relaxed) {
        Err("Cancelled".into())
    } else {
        Ok(())
    }
}
fn download(t: &Task, m: &Meter) -> Result<()> {
    if t.src.starts_with("https://drive.google.com/") {
        return super::drive_link::download(t, m);
    }
    if !safe(&t.name) {
        return Err("Name is incompatible with Windows".into());
    }
    if !t.dir && !m.replace.load(Relaxed) && Path::new(&t.dst).try_exists().map_err(err)? {
        m.skipped.store(1, Relaxed);
        m.total.store(0, Relaxed);
        return Ok(());
    }
    let raw = run(&[
        "lsjson",
        &t.src,
        if t.dir { "--recursive" } else { "--stat" },
        "--hash-type",
        "MD5",
        "--retries",
        "1",
    ])?;
    let data: serde_json::Value = serde_json::from_str(&raw).map_err(err)?;
    let items = if t.dir {
        data.as_array().ok_or("Listing failed")?.as_slice()
    } else {
        std::slice::from_ref(&data)
    };
    m.total.store(
        items.iter().filter_map(|j| j["Size"].as_u64()).sum(),
        Relaxed,
    );
    wait(m)?;
    let base = Path::new(&t.dst).parent().ok_or("No destination")?;
    let mut need = 0u64;
    for item in items {
        if item["IsDir"] == true {
            continue;
        }
        let rel = item["Path"].as_str().unwrap_or("");
        if t.dir && !safe(rel) {
            return Err("Unsafe path".into());
        }
        let dst = if t.dir {
            child(&t.dst, rel)
        } else {
            t.dst.clone()
        };
        if Path::new(&dst).exists() && (t.dir || !m.replace.load(Relaxed)) {
            continue;
        }
        let src = if t.dir {
            child(&t.src, rel)
        } else {
            t.src.clone()
        };
        let size = item["Size"].as_u64().unwrap_or(0);
        let part = partial(
            &src,
            Path::new(&dst),
            size,
            item["Hashes"]["md5"].as_str().unwrap_or(""),
        );
        need =
            need.saturating_add(size.saturating_sub(part.metadata().map(|m| m.len()).unwrap_or(0)));
    }
    if let Some(free) = free_space(base) {
        if need > free {
            return Err(format!(
                "Not enough disk space. Need {} but only {} available.",
                super::bytes(need),
                super::bytes(free)
            ));
        }
    }
    if t.dir {
        ensure_dir(Path::new(&t.dst))?;
    }
    for item in items {
        wait(m)?;
        let rel = item["Path"].as_str().ok_or("Missing path")?;
        let (src, dst) = if t.dir {
            if !safe(rel) {
                return Err(format!("Incompatible Windows name: {rel}"));
            }
            let mut base = Path::new(&t.dst).to_path_buf();
            for p in rel.split('/').take(rel.split('/').count() - 1) {
                base.push(p);
                ensure_dir(&base)?
            }
            (child(&t.src, rel), child(&t.dst, rel))
        } else {
            (t.src.clone(), t.dst.clone())
        };
        if item["IsDir"] == true {
            ensure_dir(Path::new(&dst))?;
            continue;
        }
        let size = item["Size"].as_u64();
        if (t.dir || !m.replace.load(Relaxed)) && Path::new(&dst).try_exists().map_err(err)? {
            m.skipped.fetch_add(1, Relaxed);
            m.total.fetch_sub(size.unwrap_or(0), Relaxed);
            continue;
        }
        receive(
            &src,
            Path::new(&dst),
            size,
            item["Hashes"]["md5"].as_str(),
            m,
        )?;
        m.files.fetch_add(1, Relaxed);
    }
    Ok(())
}
fn ensure_dir(path: &Path) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    if let Ok(md) = path.symlink_metadata() {
        if !md.is_dir() || md.file_attributes() & 0x400 != 0 {
            return Err("Destination conflict or linked folder".into());
        }
    } else {
        std::fs::create_dir(path).map_err(err)?
    }
    Ok(())
}
fn receive(src: &str, dst: &Path, size: Option<u64>, hash: Option<&str>, m: &Meter) -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let hash = hash.filter(|h| !h.is_empty());
    let path = partial(src, dst, size.unwrap_or(0), hash.unwrap_or(""));
    let persistent = hash.is_some() && size.is_some();
    let mut guard = Cleanup(path.clone(), false);
    let mut temp = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .custom_flags(0x00200000)
        .open(&path)
        .map_err(err)?;
    use std::os::windows::fs::MetadataExt;
    let md = temp.metadata().map_err(err)?;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // The open file owns this handle for the duration of the query.
    if unsafe { GetFileInformationByHandle(temp.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
        || md.file_attributes() & 0x400 != 0
        || !md.is_file()
    {
        return Err("Invalid partial file".into());
    }
    if !persistent || md.len() > size.unwrap_or(0) {
        temp.set_len(0).map_err(err)?
    }
    guard.1 = !persistent;
    let mut digest = md5::Context::new();
    let mut written = 0;
    let mut buf = [0; 65536];
    loop {
        if m.cancel.load(Relaxed) {
            guard.1 = !m.suspend.load(Relaxed) || !persistent;
            return Err("Stopped".into());
        }
        let n = temp.read(&mut buf).map_err(err)?;
        if n == 0 {
            break;
        }
        digest.consume(&buf[..n]);
        written += n as u64;
    }
    m.done.fetch_add(written, Relaxed);
    let outcome = (|| -> Result<()> {
        let mut failures = 0;
        loop {
            wait(m)?;
            if size == Some(written) {
                break;
            }
            m.offset.store(written, Relaxed);
            let mut cmd = vault::command(src)?;
            bandwidth(&mut cmd, m);
            let mut proc = Process(
                cmd.args([
                    "cat",
                    src,
                    "--offset",
                    &written.to_string(),
                    "--retries",
                    "1",
                    "--low-level-retries",
                    "2",
                    "--timeout",
                    "30s",
                    "--log-level",
                    "ERROR",
                ])
                .creation_flags(0x08000000)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(err)?,
            );
            let out = proc.0.stdout.take().unwrap();
            let stderr = proc.0.stderr.take().unwrap();
            let errors = spawn(move || {
                let mut s = String::new();
                let _ = BufReader::new(stderr).read_to_string(&mut s);
                s
            });
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let pump = spawn(move || {
                let mut out = out;
                loop {
                    let mut b = vec![0; 128 * 1024];
                    match out.read(&mut b) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            b.truncate(n);
                            if tx.send(b).is_err() {
                                break;
                            }
                        }
                    }
                }
            });
            let mut paused = false;
            loop {
                if m.cancel.load(Relaxed) {
                    return Err("Cancelled".into());
                }
                if m.pause.load(Relaxed) {
                    paused = true;
                    break;
                }
                match rx.recv_timeout(Duration::from_millis(80)) {
                    Ok(buf) => {
                        if size.is_some_and(|s| written + buf.len() as u64 > s) {
                            return Err("Source size changed or range not supported".into());
                        }
                        temp.write_all(&buf).map_err(err)?;
                        digest.consume(&buf);
                        written += buf.len() as u64;
                        m.done.fetch_add(buf.len() as u64, Relaxed);
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                }
            }
            drop(rx);
            if paused {
                drop(proc);
                let _ = pump.join();
                continue;
            }
            let status = proc.0.wait().map_err(err)?;
            let _ = pump.join();
            let details = errors.join().unwrap_or_default();
            if status.success() && size.is_none_or(|n| n == written) {
                break;
            }
            failures += 1;
            if failures >= 3 || size == Some(written) {
                return Err(if details.is_empty() {
                    "Download incomplete".into()
                } else {
                    details
                });
            }
            sleep(Duration::from_millis(500));
        }
        wait(m)?;
        if let Some(expected) = hash.filter(|h| !h.is_empty()) {
            if !format!("{:x}", digest.finalize()).eq_ignore_ascii_case(expected) {
                guard.1 = true;
                return Err("Integrity check failed. Retry the file.".into());
            }
        }
        temp.sync_all().map_err(err)?;
        Ok(())
    })();
    drop(temp);
    if m.cancel.load(Relaxed) && !m.suspend.load(Relaxed) {
        guard.1 = true;
    }
    outcome?;
    if m.replace.load(Relaxed) {
        std::fs::rename(&path, dst).map_err(err)?
    } else {
        tempfile::TempPath::try_from_path(path)
            .map_err(err)?
            .persist_noclobber(dst)
            .map_err(err)?;
    }
    guard.1 = false;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resume_and_compare() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("source.bin");
        let q = dir.path().join("output.bin");
        let data: Vec<u8> = (0..4_194_304)
            .map(|i| ((i * 163 + 7) % 251) as u8)
            .collect();
        std::fs::write(&p, &data).unwrap();
        let t = Task {
            src: p.display().to_string(),
            dst: q.display().to_string(),
            dir: false,
            down: true,
            name: "source.bin".into(),
            size: data.len() as u64,
        };
        let mut job = Job::new(t.clone());
        job.start();
        let start = Instant::now();
        while job.m.done.load(Relaxed) < 400000 {
            assert!(
                start.elapsed().as_secs() < 15 && !job.tick(),
                "{}",
                job.status
            );
            sleep(Duration::from_millis(10))
        }
        job.m.pause.store(true, Relaxed);
        sleep(Duration::from_millis(300));
        let n = job.m.done.load(Relaxed);
        sleep(Duration::from_millis(600));
        assert_eq!(n, job.m.done.load(Relaxed));
        assert!(!q.exists());
        assert!(n < data.len() as u64);
        job.m.pause.store(false, Relaxed);
        job.worker.take().unwrap().join().unwrap().unwrap();
        assert_eq!(job.m.offset.load(Relaxed), n);
        assert_eq!(std::fs::read(&q).unwrap(), data);
        println!("resumed at {n}, full byte match");
        let m = Meter::default();
        m.total.store(t.size, Relaxed);
        download(&t, &m).unwrap();
        assert_eq!(m.skipped.load(Relaxed), 1);
    }
    #[test]
    fn folders() {
        let root = tempfile::tempdir().unwrap();
        let a = root.path().join("aa");
        let b = root.path().join("bb");
        let c = root.path().join("cc");
        std::fs::create_dir_all(a.join("nest/empty")).unwrap();
        std::fs::write(a.join("nest/hi.txt"), b"OMN").unwrap();
        let mut t = Task {
            src: a.display().to_string(),
            dst: b.display().to_string(),
            dir: true,
            down: false,
            name: "aa".into(),
            size: 0,
        };
        let m = Arc::new(Meter::default());
        upload(&t, &m).unwrap();
        assert_eq!(m.done.load(Relaxed), 3);
        t.src = t.dst;
        t.dst = c.display().to_string();
        t.down = true;
        download(&t, &Meter::default()).unwrap();
        assert!(c.join("nest/empty").is_dir());
        assert_eq!(std::fs::read(c.join("nest/hi.txt")).unwrap(), b"OMN");
        assert!(!safe("../x") && !safe("c:/evil") && !safe("a\\b"));
    }
}

struct Cleanup(std::path::PathBuf, bool);
impl Drop for Cleanup {
    fn drop(&mut self) {
        if self.1 {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}
fn partial(src: &str, dst: &Path, size: u64, hash: &str) -> std::path::PathBuf {
    let key = md5::compute(format!("{}\0{}\0{}\0{}", src, dst.display(), size, hash));
    dst.with_file_name(format!(".omni-{key:x}.part"))
}
fn bandwidth(cmd: &mut std::process::Command, m: &Meter) {
    let limit = m.limit.load(Relaxed);
    if limit > 0 {
        cmd.args(["--bwlimit", &format!("{limit}M")]);
    }
}
pub fn free_space(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            dir: *const u16,
            free: *mut u64,
            total: *mut u64,
            unused: *mut u64,
        ) -> i32;
    }
    let path: Vec<_> = p.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    (unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } != 0)
        .then_some(free)
}
fn relay(t: &Task, m: &Arc<Meter>) -> Result<()> {
    if !safe(&t.name)
        || t.name.contains('/')
        || super::shared::account(&t.src).eq_ignore_ascii_case(super::shared::account(&t.dst))
    {
        return Err("Choose another account and a Windows-compatible name.".into());
    }
    let dir = tempfile::Builder::new()
        .prefix("Omni-relay-")
        .tempdir()
        .map_err(err)?;
    let mut stage = t.clone();
    stage.dst = dir.path().join(&t.name).display().to_string();
    download(&stage, m)?;
    wait(m)?;
    m.sending.store(true, Relaxed);
    m.done.store(0, Relaxed);
    m.files.store(0, Relaxed);
    let mut send = t.clone();
    send.src = stage.dst;
    send.down = false;
    upload(&send, m)
}
#[cfg(test)]
mod restart_tests {
    use super::*;
    #[test]
    fn restart_and_replace() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("in.txt");
        let dst = tmp.path().join("out.txt");
        let data = b"resume after restart";
        std::fs::write(&src, data).unwrap();
        let from = src.to_str().unwrap();
        let hash = format!("{:x}", md5::compute(data));
        let part = partial(from, &dst, data.len() as u64, &hash);
        std::fs::write(&part, &data[..6]).unwrap();
        let m = Meter::default();
        receive(from, &dst, Some(data.len() as u64), Some(&hash), &m).unwrap();
        assert_eq!(m.offset.load(Relaxed), 6);
        assert_eq!(std::fs::read(&dst).unwrap(), data);
        assert!(!part.exists());
        std::fs::write(&dst, b"before").unwrap();
        m.replace.store(true, Relaxed);
        receive(from, &dst, Some(data.len() as u64), Some("bad"), &m).unwrap_err();
        assert_eq!(std::fs::read(&dst).unwrap(), b"before");
        receive(from, &dst, Some(data.len() as u64), Some(&hash), &m).unwrap();
        assert_eq!(std::fs::read(&dst).unwrap(), data);
        assert!(free_space(tmp.path()).unwrap() > 0);
    }
}

#[cfg(test)]
mod paired {
    use super::*;
    #[test]
    fn relay_between_separate_connections() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let names = ["TestSource", "TestTarget"];
        for (name, root) in names.into_iter().zip([a.path(), b.path()]) {
            vault::create(name, "alias", None).unwrap();
            let out = vault::command(name)
                .unwrap()
                .args(["config", "create", name, "alias", "remote"])
                .arg(root)
                .arg("--no-output")
                .output()
                .unwrap();
            assert!(out.status.success());
            vault::activate(name).unwrap();
        }
        std::fs::write(a.path().join("cut.txt"), b"test clip").unwrap();
        let t = Task {
            src: "TestSource:/cut.txt".into(),
            dst: "TestTarget:/copy.txt".into(),
            name: "cut.txt".into(),
            dir: false,
            down: true,
            size: 9,
        };
        let mut j = Job::new(t.clone());
        j.m.limit.store(1, Relaxed);
        j.start();
        let result = j.worker.take().unwrap().join().unwrap();
        let preview = super::super::media::check_text(&t);
        for name in names {
            vault::forget(name).unwrap();
        }
        result.unwrap();
        assert_eq!(preview.unwrap(), "test clip");
        assert!(j.m.sending.load(Relaxed));
        assert_eq!(
            std::fs::read(b.path().join("copy.txt")).unwrap(),
            b"test clip"
        );
    }
    #[test]
    fn linked_partial_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let keep = dir.path().join("keep.txt");
        let dst = dir.path().join("out.txt");
        std::fs::write(&keep, b"original").unwrap();
        std::fs::hard_link(&keep, partial("sample", &dst, 0, "")).unwrap();
        assert!(receive("sample", &dst, Some(0), None, &Meter::default()).is_err());
        assert_eq!(std::fs::read(keep).unwrap(), b"original");
    }
}
