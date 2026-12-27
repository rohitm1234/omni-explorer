use super::*;
use std::{collections::HashMap, path::PathBuf, process::Stdio, time::Instant};
pub fn kind(s: &str) -> &'static str {
    match s
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "prproj" | "prfpset" | "prel" => "Premiere",
        "aep" | "aepx" | "aet" | "ffx" => "After Effects",
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "mxf" | "m4v" | "mts" | "mpg" | "wmv" => "Video",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tiff" | "avif" => "Image",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => "Audio",
        "txt" | "md" | "srt" | "vtt" | "csv" | "json" | "xml" | "log" => "Text",
        "pdf" => "PDF",
        _ => "Other",
    }
}
fn executable(name: &str) -> Result<Command, String> {
    let file = format!("{name}.exe");
    let bin = env::current_exe().unwrap().with_file_name(&file);
    let mut candidates = vec![
        bin,
        PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join("Microsoft/WinGet/Links")
            .join(&file),
    ];
    for path in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        if path.is_absolute() {
            candidates.push(path.join(&file))
        }
    }
    let mut cmd = Command::new(
        candidates
            .into_iter()
            .find(|p| p.is_file())
            .ok_or("Install FFmpeg with FFprobe for media previews.")?,
    );
    cmd.creation_flags(0x08000000).stdin(Stdio::null()).args(["-v","error","-protocol_whitelist","file","-format_whitelist","mov,matroska,webm,avi,mxf,mpegts,mpeg,asf,mp3,wav,flac,ogg,aac,image2,png_pipe,jpeg_pipe,gif,webp_pipe,bmp_pipe,tiff_pipe"]);
    Ok(cmd)
}
#[derive(Default)]
struct Info {
    desc: String,
    text: String,
    frames: Vec<ColorImage>,
    fields: [String; 4],
}
fn probe(path: &str, k: &str, large: bool, clip: bool) -> Result<Info, String> {
    probe_file(path, k, large, clip, false)
}
fn probe_file(
    path: &str,
    k: &str,
    large: bool,
    clip: bool,
    metadata_only: bool,
) -> Result<Info, String> {
    use std::io::Read;
    let mut info = Info::default();
    if k == "Text" {
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(65536)
            .read_to_string(&mut info.text)
            .map_err(|_| "Only UTF-8 text is supported")?;
        return Ok(info);
    }
    if !matches!(k, "Video" | "Image" | "Audio") {
        info.desc = k.to_owned();
        return Ok(info);
    }
    let out = executable("ffprobe")?
        .args([
            "-show_entries",
            "stream=codec_name,width,height,avg_frame_rate:format=duration",
            "-select_streams",
            if k == "Audio" { "a:0" } else { "v:0" },
            "-of",
            "json",
            path,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Could not read this preview. Try the full local file.".into());
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
    let a = &v["streams"][0];
    let codec = a["codec_name"].as_str().unwrap_or("").to_uppercase();
    let time = v["format"]["duration"]
        .as_str()
        .and_then(|x| x.parse::<f64>().ok())
        .unwrap_or_default() as u64;
    let mut parts = vec![];
    info.fields[3] = codec.clone();
    if let (Some(w), Some(h)) = (a["width"].as_u64(), a["height"].as_u64()) {
        info.fields[0] = format!("{w}×{h}");
        parts.push(info.fields[0].clone())
    }
    if k != "Image" {
        parts.push(format!(
            "{:02}:{:02}:{:02}",
            time / 3600,
            time / 60 % 60,
            time % 60
        ));
    }
    if k == "Video" {
        info.fields[1] = parts.last().cloned().unwrap_or_default();
        if let Some((n, d)) = a["avg_frame_rate"].as_str().and_then(|x| x.split_once('/')) {
            let f = n.parse::<f64>().unwrap_or_default() / d.parse::<f64>().unwrap_or_default();
            if f.is_finite() && f > 0. {
                info.fields[2] = format!("{f:.2}");
                parts.push(format!("{f:.2} fps"))
            }
        }
    }
    parts.push(codec);
    info.desc = parts.join("   ·   ");
    if k == "Audio" || metadata_only {
        return Ok(info);
    }
    let (w, h, count) = if clip {
        (480usize, 270usize, 60)
    } else if large {
        (800, 450, 1)
    } else {
        (96, 54, 1)
    };
    let filter = format!(
        "{}scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=0x12191f",
        if clip { "fps=10," } else { "" }
    );
    let output = executable("ffmpeg")?
        .args([
            "-threads",
            "2",
            "-i",
            path,
            "-an",
            "-sn",
            "-vf",
            &filter,
            "-frames:v",
            &count.to_string(),
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    for frame in output.stdout.chunks_exact(w * h * 4) {
        info.frames
            .push(ColorImage::from_rgba_unmultiplied([w, h], frame))
    }
    if info.frames.is_empty() {
        return Err(
            "Preview unavailable. Try downloading the original for a local preview.".into(),
        );
    }
    Ok(info)
}
fn inspect(t: &Task, clip: bool) -> Result<Info, String> {
    let k = kind(&t.name);
    if Path::new(&t.src).is_absolute() {
        return probe(&t.src, k, true, clip);
    }
    if !matches!(k, "Text" | "Video" | "Audio" | "Image") {
        return Ok(Info {
            desc: k.into(),
            ..Default::default()
        });
    }
    let tmp = tempfile::Builder::new()
        .suffix(&format!(".{}", t.name.rsplit('.').next().unwrap_or("bin")))
        .tempfile()
        .map_err(|e| e.to_string())?;
    let mut cmd = vault::command(&t.src)?;
    let ok = cmd
        .args([
            "cat",
            &t.src,
            "--count",
            if k == "Text" { "65536" } else { "50331648" },
            "--retries",
            "1",
            "--timeout",
            "20s",
        ])
        .stdout(Stdio::from(tmp.reopen().map_err(|e| e.to_string())?))
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .creation_flags(0x08000000)
        .status()
        .map_err(|e| e.to_string())?;
    if !ok.success() {
        return Err("Could not read the cloud preview.".into());
    }
    probe(tmp.path().to_str().unwrap(), k, true, clip)
}
#[derive(Default)]
pub struct Gallery {
    pub details: bool,
    pub filter: usize,
    pub request: Option<Task>,
    pub picked: bool,
    pub reconnect: bool,
    cache: HashMap<String, (String, Option<TextureHandle>)>,
    pending: Option<(String, JoinHandle<Result<Info, String>>)>,
}
pub const FILTERS: [&str; 8] = [
    "All",
    "Folders",
    "Video",
    "Image",
    "Audio",
    "Premiere",
    "After Effects",
    "Text",
];
impl Gallery {
    pub fn reset(&mut self) {
        self.cache.clear();
        self.filter = 0;
    }
    pub fn thumbnail(&mut self, u: &Ui, path: &str, n: &str, row: Rect) -> bool {
        if !matches!(kind(n), "Video" | "Image" | "Audio") || !Path::new(path).is_absolute() {
            return false;
        }
        if self.pending.as_ref().is_some_and(|(_, j)| j.is_finished()) {
            let (key, h) = self.pending.take().unwrap();
            if self.cache.len() >= 180 {
                self.cache.clear()
            }
            let mut info = h.join().ok().and_then(Result::ok).unwrap_or_default();
            self.cache.insert(
                key,
                (
                    info.desc,
                    info.frames
                        .pop()
                        .map(|im| u.ctx().load_texture("thumb", im, TextureOptions::LINEAR)),
                ),
            );
        }
        if self.pending.is_some() {
            u.ctx()
                .request_repaint_after(std::time::Duration::from_millis(130))
        }
        let key = child(path, n);
        if let Some((desc, img)) = self.cache.get(&key) {
            if self.details {
                label(
                    u,
                    rect(row.left() + 49., row.top() + 24., row.width() - 60., 18.),
                    if desc.is_empty() {
                        "Details unavailable"
                    } else {
                        desc
                    },
                    11.5,
                    MUTED,
                    false,
                )
            }
            if let Some(img) = img {
                u.painter().image(
                    img.id(),
                    rect(row.left() + 3., row.center().y - 10., 36., 20.),
                    rect(0., 0., 1., 1.),
                    Color32::WHITE,
                );
                return true;
            }
        } else if self.pending.is_none() {
            let k = kind(n);
            self.pending = Some((key.clone(), spawn(move || probe(&key, k, false, false))));
            u.ctx().request_repaint()
        }
        false
    }
}
#[derive(Default)]
pub struct Look {
    item: Option<Task>,
    work: Option<JoinHandle<Result<Info, String>>>,
    info: Info,
    tex: Option<TextureHandle>,
    start: Option<Instant>,
    last: usize,
}
impl Look {
    pub fn open(&mut self, t: Task, clip: bool) {
        let task = t.clone();
        *self = Self {
            item: Some(t),
            work: Some(spawn(move || inspect(&task, clip))),
            last: usize::MAX,
            ..Default::default()
        }
    }
    pub fn visible(&self) -> bool {
        self.item.is_some()
    }
    pub fn show(&mut self, c: &Context) {
        let Some(t) = self.item.clone() else { return };
        let mut open = true;
        panels::panel(
            c,
            "Quick Look",
            "\u{e890}",
            (c.screen_rect().height() - 275.)
                .max(200.)
                .mul_add(16. / 9., 6.)
                .min(806.),
            &mut open,
            |u| {
                let w = u.available_width();
                u.heading(&t.name);
                u.label(format!("{}   ·   {}", kind(&t.name), bytes(t.size)));
                if self.work.as_ref().is_some_and(|h| h.is_finished()) {
                    match self.work.take().unwrap().join() {
                        Ok(Ok(info)) => self.info = info,
                        Ok(Err(e)) => self.info.text = e,
                        _ => self.info.text = "Preview stopped".into(),
                    }
                    self.start = Some(Instant::now())
                }
                if self.work.is_some() {
                    u.spinner();
                    u.label("Reading preview…");
                    c.request_repaint_after(std::time::Duration::from_millis(100));
                    return;
                }
                if !self.info.frames.is_empty() {
                    let n = self.info.frames.len();
                    let idx = (self.start.unwrap().elapsed().as_millis() / 100) as usize % n;
                    if idx != self.last {
                        self.last = idx;
                        self.tex = Some(c.load_texture(
                            "preview",
                            self.info.frames[idx].clone(),
                            TextureOptions::LINEAR,
                        ))
                    }
                    u.image((self.tex.as_ref().unwrap().id(), vec2(w, w * 9. / 16.)));
                    if n > 1 {
                        c.request_repaint_after(std::time::Duration::from_millis(95));
                    }
                }
                u.label(&self.info.desc);
                if !self.info.text.is_empty() {
                    ScrollArea::vertical().max_height(220.).show(u, |u| {
                        u.monospace(&self.info.text);
                    });
                }
                if kind(&t.name) == "Video"
                    && self.info.frames.len() == 1
                    && u.button("Play silent proxy · up to 6 s").clicked()
                {
                    self.open(t, true)
                }
            },
        );
        if !open || c.input(|i| i.key_pressed(Key::Escape)) {
            *self = Self::default()
        }
    }
}

#[cfg(test)]
pub fn check_text(t: &Task) -> Result<String, String> {
    Ok(inspect(t, false)?.text)
}
#[cfg(test)]
#[test]
fn video_preview() {
    if executable("ffmpeg").is_err() || executable("ffprobe").is_err() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let movie = d.path().join("movie.mp4");
    let cmd = executable("ffmpeg").unwrap();
    let output = Command::new(cmd.get_program())
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:r=25:d=1",
            "-c:v",
            "mpeg4",
        ])
        .arg(&movie)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let p = movie.to_str().unwrap();
    let info = probe(p, "Video", false, false).unwrap();
    assert!(
        info.desc.contains("320×180")
            && info.desc.contains("25.00 fps")
            && info.desc.contains("MPEG4"),
        "{}",
        info.desc
    );
    assert_eq!(info.frames[0].size, [96, 54]);
    assert_eq!(info.fields, ["320×180", "00:00:01", "25.00", "MPEG4"]);
    let clip = probe(p, "Video", true, true).unwrap();
    assert_eq!(clip.frames.len(), 10);
}

#[derive(Default)]
pub struct Inspector {
    results: Vec<(String, [String; 4])>,
    pending: Option<std::sync::mpsc::Receiver<(String, [String; 4])>>,
    open: bool,
}
impl Inspector {
    pub fn start(&mut self, items: Vec<Task>) {
        let (send, recv) = std::sync::mpsc::channel();
        self.results.clear();
        self.pending = Some(recv);
        self.open = true;
        spawn(move || {
            for t in items
                .into_iter()
                .filter(|t| !t.dir && kind(&t.name) == "Video" && Path::new(&t.src).is_absolute())
            {
                let fields = probe_file(&t.src, "Video", false, false, true)
                    .map(|i| i.fields)
                    .unwrap_or_else(|_| {
                        [
                            "Unavailable".into(),
                            String::new(),
                            String::new(),
                            String::new(),
                        ]
                    });
                if send.send((t.name, fields)).is_err() {
                    break;
                }
            }
        });
    }
    pub fn show(&mut self, c: &Context) {
        if !self.open {
            return;
        }
        if let Some(rx) = &self.pending {
            loop {
                match rx.try_recv() {
                    Ok(row) => self.results.push(row),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        c.request_repaint_after(std::time::Duration::from_millis(100));
                        break;
                    }
                    Err(_) => {
                        self.pending = None;
                        break;
                    }
                }
            }
        }
        panels::panel(c, "Compare videos", "\u{e714}", 760., &mut self.open, |u| {
            if self.pending.is_some() {
                u.spinner();
            }
            if self.results.is_empty() && self.pending.is_none() {
                u.label("Select videos in the PC pane first. Use Ctrl-click for multiple clips.");
                return;
            }
            ScrollArea::both()
                .max_height(c.screen_rect().height() - 180.)
                .show(u, |u| {
                    Grid::new("video-grid")
                        .striped(true)
                        .spacing([22., 9.])
                        .show(u, |u| {
                            for h in ["File", "Resolution", "Duration", "FPS", "Codec"] {
                                u.strong(h);
                            }
                            u.end_row();
                            for (n, fields) in &self.results {
                                u.label(n);
                                for f in fields {
                                    u.label(if f.is_empty() { "—" } else { f });
                                }
                                u.end_row();
                            }
                        });
                });
        });
        if !self.open || c.input(|i| i.key_pressed(Key::Escape)) {
            *self = Self::default();
        }
    }
}
