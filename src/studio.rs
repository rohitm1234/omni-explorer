use super::*;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    time::{Duration, Instant},
};
type Results = Vec<(String, String, bool)>;
#[derive(Default)]
pub struct Studio {
    pub order: Vec<String>,
    pub hidden: BTreeSet<String>,
    pub tint: BTreeMap<String, usize>,
    pub closed: Option<String>,
    pub drag: Option<String>,
    pub wheel: Option<Instant>,
    pub swipe: Option<(Pos2, f64)>,
    pub focus: bool,
    pub auto: bool,
    pub resume_downloads: bool,
    pub check_updates: bool,
    pub chrome_integration: bool,
    pub palette: bool,
    pub query: String,
    pub find: bool,
    pub term: String,
    results: Results,
    workers: Vec<JoinHandle<Result<Results, String>>>,
    errors: usize,
    pub tool: bool,
    pub section: usize,
    pub relay: bool,
    pub bookmarks: BTreeMap<String, String>,
    pub limit: u64,
    pub look: media::Look,
    pub inspector: media::Inspector,
    pub side: usize,
    pub conflicts: VecDeque<(Task, i64)>,
    compare: Option<JoinHandle<String>>,
    comparison: String,
    pub stash: String,
    pub failed: bool,
    pub shade: Option<Color32>,
    pub note: Option<Instant>,
}
fn store() -> std::path::PathBuf {
    accounts::home().join("workspace.bin")
}
impl App {
    pub fn restore(&mut self) {
        self.st.chrome_integration = true;
        let Ok(data) = fs::read(store()) else { return };
        let Some(v) = vault::protect(&data, false)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            self.st.failed = true;
            self.msg = "Workspace could not be unlocked. Saving disabled.".into();
            return;
        };
        macro_rules! get {($($k:ident),*)=>{$(self.st.$k=serde_json::from_value(v[stringify!($k)].clone()).unwrap_or_default();)*}}
        get!(
            order,
            hidden,
            tint,
            bookmarks,
            limit,
            auto,
            resume_downloads,
            check_updates
        );
        if v["chrome_integration_version"].as_u64().unwrap_or(0) < 1 {
            self.st.chrome_integration = true;
        } else {
            self.st.chrome_integration = v["chrome_integration"].as_bool().unwrap_or(true);
        }
        self.paused = v["hold_queue"] == true;
        self.panes[1].gallery.details = v["details"] == true;
        for row in v["jobs"].as_array().into_iter().flatten() {
            let task = Task {
                src: row[0].as_str().unwrap_or_default().into(),
                dst: row[1].as_str().unwrap_or_default().into(),
                name: row[2].as_str().unwrap_or_default().into(),
                dir: row[3] == true,
                down: row[4] == true,
                size: row[5].as_u64().unwrap_or_default(),
            };
            let mut j = Job::new(task);
            j.status = match row[6].as_str().unwrap_or("") {
                "Queued" | "Transferring" | "Interrupted" => "Interrupted".into(),
                s => s.to_owned(),
            };
            j.m.done.store(row[7].as_u64().unwrap_or(0), Relaxed);
            j.m.total
                .store(row[8].as_u64().unwrap_or(j.task.size), Relaxed);
            if self.st.resume_downloads
                && j.status == "Interrupted"
                && j.task.down
                && Path::new(&j.task.dst).is_absolute()
                && !Path::new(&j.task.dst).exists()
                && !self.jobs.iter().any(|old| {
                    matches!(old.status.as_str(), "Queued" | "On hold" | "Interrupted")
                        && old.task.dst.eq_ignore_ascii_case(&j.task.dst)
                })
            {
                j = Job::new(j.task.clone());
            }
            self.jobs.push(j)
        }
        if self
            .jobs
            .iter()
            .any(|j| matches!(j.status.as_str(), "Interrupted" | "On hold"))
        {
            self.msg = "Saved transfers · Open the queue to resume".into();
            self.expanded = true
        }
    }
    pub fn persist(&mut self) {
        if self.st.failed {
            return;
        }
        let st = &self.st;
        let mut rows = vec![];
        let mut finished = 0;
        for j in self.jobs.iter().rev() {
            if !j.active() && !matches!(j.status.as_str(), "Queued" | "On hold" | "Interrupted") {
                finished += 1;
                if finished > 100 {
                    continue;
                }
            }
            let t = &j.task;
            rows.push(json!([
                t.src,
                t.dst,
                t.name,
                t.dir,
                t.down,
                t.size,
                if j.m.pause.load(Relaxed) && (j.active() || j.status == "Interrupted") {
                    "On hold"
                } else {
                    j.status.as_str()
                },
                if j.active() {
                    0
                } else {
                    j.m.done.load(Relaxed)
                },
                if j.active() {
                    t.size
                } else {
                    j.m.total.load(Relaxed)
                }
            ]));
        }
        rows.reverse();
        let raw=json!({"details":self.panes[1].gallery.details,"order":st.order,"hidden":st.hidden,"tint":st.tint,"bookmarks":st.bookmarks,"limit":st.limit,"auto":st.auto,"resume_downloads":st.resume_downloads,"check_updates":st.check_updates,"chrome_integration":st.chrome_integration,"chrome_integration_version":1,"hold_queue":self.paused,"jobs":rows}).to_string();
        if raw == self.st.stash {
            return;
        }
        let save = || -> Result<(), String> {
            use std::io::Write;
            fs::create_dir_all(accounts::home()).map_err(|e| e.to_string())?;
            let mut f =
                tempfile::NamedTempFile::new_in(accounts::home()).map_err(|e| e.to_string())?;
            f.write_all(&vault::protect(raw.as_bytes(), true)?)
                .map_err(|e| e.to_string())?;
            f.as_file().sync_all().map_err(|e| e.to_string())?;
            f.persist(store()).map_err(|e| e.to_string())?;
            Ok(())
        };
        if save().is_ok() {
            self.st.stash = raw
        } else {
            self.msg = "Could not save the transfer queue".into()
        }
    }
    pub fn hide_tab(&mut self, n: String) {
        let tabs = self.tabs();
        let idx = tabs.iter().position(|s| s == &n).unwrap_or_default();
        self.st.order = tabs
            .iter()
            .cloned()
            .chain(self.st.order.iter().filter(|k| !tabs.contains(k)).cloned())
            .collect();
        self.st.hidden.insert(n.clone());
        self.st.closed = Some(n.clone());
        self.st.note = Some(Instant::now());
        if shared::account(&self.panes[0].path) == n {
            if let Some(other) = tabs
                .get(idx + 1)
                .or_else(|| idx.checked_sub(1).and_then(|i| tabs.get(i)))
            {
                self.switch(other)
            } else {
                self.accounts.previous.insert(n, self.panes[0].path.clone());
                self.panes[0] = Pane::default();
                self.picker = true
            }
        }
    }
    pub fn move_tab(&mut self, n: String, dst: usize) {
        let mut tabs = self.tabs();
        tabs.retain(|k| k != &n);
        tabs.insert(dst.min(tabs.len()), n);
        tabs.extend(self.st.hidden.iter().cloned());
        self.st.order = tabs;
        self.accounts.reveal = true;
    }
    pub fn change(&mut self, d: isize) {
        let names = self.tabs();
        if let Some(i) = names
            .iter()
            .position(|n| n == shared::account(&self.panes[0].path))
        {
            if let Some(n) = names.get(i.saturating_add_signed(d)) {
                self.switch(n)
            }
        }
    }
    fn search_all(&mut self) {
        if !self.st.workers.is_empty() {
            return;
        }
        let term = self.st.term.trim().to_lowercase();
        if term.is_empty() {
            return;
        }
        self.st.results.clear();
        self.st.errors = 0;
        let pc = &self.panes[1];
        if pc.ready() {
            self.st.results.extend(
                pc.rows
                    .iter()
                    .filter(|r| r.1.to_lowercase().contains(&term))
                    .take(250)
                    .map(|r| (r.1.clone(), child(&pc.path, &r.1), r.0)),
            );
        }
        for root in self.roots.iter().filter(|n| {
            n.ends_with(':')
                && !self.accounts.profiles.failed(shared::account(n))
                && self.google.contains(&shared::account(n).to_owned())
        }) {
            let root = root.clone();
            let term = term.clone();
            self.st.workers.push(spawn(move || {
                let mut found = vec![];
                let pattern = term
                    .chars()
                    .map(|c| {
                        if "*?[]{}\\,".contains(c) {
                            format!("\\{c}")
                        } else {
                            c.to_string()
                        }
                    })
                    .collect::<String>();
                let data = run(&[
                    "lsjson",
                    &root,
                    "--recursive",
                    "--no-modtime",
                    "--no-mimetype",
                    "--ignore-case",
                    "--include",
                    &format!("*{pattern}*"),
                    "--retries",
                    "1",
                ])?;
                for f in serde_json::from_str::<Vec<Value>>(&data).map_err(|e| e.to_string())? {
                    let name = f["Name"].as_str().unwrap_or("");
                    if name.to_lowercase().contains(&term) {
                        let rel = f["Path"].as_str().unwrap_or(name);
                        found.push((name.to_owned(), child(&root, rel), f["IsDir"] == true));
                        if found.len() == 250 {
                            break;
                        }
                    }
                }
                Ok(found)
            }))
        }
    }
    pub fn jump(&mut self, path: String) {
        if Path::new(&path).is_absolute() {
            self.panes[1].go(path)
        } else {
            let a = shared::account(&path);
            if !self.roots.contains(&format!("{a}:")) {
                self.msg = "That account is no longer available.".into();
                return;
            }
            self.switch(a);
            self.panes[0].go(path)
        }
    }
    pub fn extras(&mut self, c: &Context) {
        let escape = c.input(|i| i.key_pressed(Key::Escape));
        if escape {
            self.st.find = false;
            self.st.tool = false;
            self.st.palette = false;
            self.st.relay = false;
            self.st.note = None;
        }
        for i in 0..2 {
            if let Some(cmd) = self.panes[i].popup.take() {
                let d = self.panes[i].tasks(i);
                match cmd {
                    menus::FileAction::Explorer => {
                        if let Some(t) = d.items.first() {
                            self.explore_local(&t.src);
                        }
                    }
                    menus::FileAction::Relay => self.st.relay = true,
                    menus::FileAction::Compare => self.st.inspector.start(d.items),
                    menus::FileAction::Bookmark => {
                        if let Some(t) = d.items.first() {
                            let title = if i == 0 {
                                self.accounts.label(shared::account(&t.src))
                            } else {
                                "PC".into()
                            };
                            self.st
                                .bookmarks
                                .insert(t.src.clone(), format!("{title}   /   {}", t.name));
                            self.msg = format!("Bookmarked {}", t.name);
                        }
                    }
                    _ => {}
                }
            }
            if self.panes[i].gallery.picked {
                self.st.side = i;
                self.panes[i].gallery.picked = false
            }
            if let Some(task) = self.panes[i].gallery.request.take() {
                self.st.look.open(task, false)
            }
            if std::mem::take(&mut self.panes[i].gallery.reconnect) {
                self.begin_drive()
            }
        }
        if !c.wants_keyboard_input()
            && !self.st.look.visible()
            && !self.picker
            && !self.setup
            && !self.confirm
            && c.input(|i| i.key_pressed(Key::Space))
        {
            if let Some(t) = self.panes[self.st.side]
                .tasks(self.st.side)
                .items
                .into_iter()
                .find(|t| !t.dir)
            {
                self.st.look.open(t, false)
            }
        }
        self.st.look.show(c);
        self.st.inspector.show(c);
        if self.st.palette {
            let mut open = true;
            panels::panel(c, "Commands", "\u{e756}", 465., &mut open, |u| {
                u.add(
                    TextEdit::singleline(&mut self.st.query)
                        .hint_text("Find a command")
                        .desired_width(f32::INFINITY)
                        .margin(12),
                )
                .request_focus();
                let mut first = true;
                for (i, name) in [
                    "Search drives and open PC folder",
                    "Accounts",
                    "Copy selection to another drive",
                    "Settings and bookmarks",
                    "Toggle focus mode   F11",
                    "Toggle transfer queue",
                    "Add Google Drive",
                    "Reopen closed tab",
                    "Toggle media details",
                    "Quick Look   Space",
                    "Compare selected PC videos",
                    "Buy me a coffee   ·   Support Rohit",
                ]
                .iter()
                .enumerate()
                {
                    if !name.to_lowercase().contains(&self.st.query.to_lowercase()) {
                        continue;
                    }
                    if panels::link(
                        u,
                        [
                            "\u{e721}", "\u{e77b}", "\u{e8ab}", "\u{e713}", "\u{e740}", "\u{e8fd}",
                            "\u{e710}", "\u{e7a7}", "\u{e946}", "\u{e890}", "\u{e714}", "\u{eb51}",
                        ][i],
                        name,
                    ) || first && c.input(|i| i.key_pressed(Key::Enter))
                    {
                        self.st.palette = false;
                        self.st.query.clear();
                        match i {
                            0 => self.st.find = true,
                            1 => self.picker = true,
                            2 => self.st.relay = true,
                            3 => self.st.tool = true,
                            4 => self.st.focus = !self.st.focus,
                            5 => self.expanded = !self.expanded,
                            6 => self.begin_drive(),
                            7 => {
                                if let Some(n) = self.st.closed.take() {
                                    self.switch(&n)
                                }
                            }
                            11 => c.open_url(OpenUrl::new_tab(menus::COFFEE)),
                            10 => self.st.inspector.start(self.panes[1].tasks(1).items),
                            8 => self.panes[1].gallery.details = !self.panes[1].gallery.details,
                            _ => {
                                if let Some(t) = self.panes[self.st.side]
                                    .tasks(self.st.side)
                                    .items
                                    .into_iter()
                                    .find(|t| !t.dir)
                                {
                                    self.st.look.open(t, false)
                                }
                            }
                        }
                        break;
                    }
                    first = false;
                }
            });
            self.st.palette &= open;
        }
        if self.st.find {
            let mut open = true;
            panels::panel(
                c,
                "Search drives and PC",
                "\u{e721}",
                575.,
                &mut open,
                |u| {
                    u.horizontal(|u| {
                        let r = u.add(
                            TextEdit::singleline(&mut self.st.term)
                                .margin(10)
                                .desired_width(u.available_width() - 115.)
                                .hint_text("File or folder name, or Google Drive link"),
                        );
                        let drive = drive_link::parse(&self.st.term);
                        if u.button(if drive.is_some() { "Download" } else { "Search" }).clicked()
                            || r.lost_focus() && c.input(|i| i.key_pressed(Key::Enter))
                        {
                            if let Some((url, _)) = drive {
                                self.link.url = url;
                                self.link.open = true;
                                self.st.find = false;
                                c.request_repaint();
                            } else {
                                self.search_all()
                            }
                        }
                    });
                    while let Some(i) = self.st.workers.iter().position(|w| w.is_finished()) {
                        match self.st.workers.swap_remove(i).join() {
                            Ok(Ok(rows)) => self.st.results.extend(rows),
                            _ => self.st.errors += 1,
                        }
                    }
                    if !self.st.workers.is_empty() {
                        u.spinner();
                        c.request_repaint_after(Duration::from_millis(200))
                    }
                    u.label(format!(
                        "{} matches    ·    {} drives unavailable    ·    Up to 250 per location",
                        self.st.results.len(),
                        self.st.errors
                    ));
                    let mut dest = None;
                    ScrollArea::vertical().max_height(320.).show(u, |u| {
                        for (n, path, dir) in &self.st.results {
                            if u.link(format!(
                                "{}   /   {}",
                                if Path::new(path).is_absolute() {
                                    "PC".into()
                                } else {
                                    self.accounts.label(shared::account(path))
                                },
                                n
                            ))
                            .on_hover_text(path)
                            .clicked()
                            {
                                dest = Some((
                                    if *dir { path.clone() } else { parent(path) },
                                    if *dir { None } else { Some(n.clone()) },
                                ))
                            }
                        }
                    });
                    if let Some((path, filter)) = dest {
                        let side = Path::new(&path).is_absolute() as usize;
                        self.jump(path);
                        if let Some(n) = filter {
                            self.panes[side].search = true;
                            self.panes[side].filter = n;
                        }
                        self.st.find = false
                    }
                },
            );
            self.st.find &= open
        }
        if self.st.tool {
            self.preferences(c);
        }
        if self.st.relay {
            let mut open = true;
            panels::panel(
                c,
                "Copy to another drive",
                "\u{e8ab}",
                520.,
                &mut open,
                |u| {
                    let d = self.panes[0].tasks(0);
                    u.label(format!("{} items selected. Each item is staged in Windows Temp, then uploaded. Both directions use bandwidth. Existing files are skipped. Choose a regular drive folder first to change its destination.",d.items.len()));
                    if d.items.is_empty() {
                        u.label("Select files in the cloud pane first.");
                        return;
                    }
                    let current = shared::account(&self.panes[0].path).to_owned();
                    if self.tabs().len() < 2 {
                        u.label("Open a second account in Accounts to choose a destination.");
                    }
                    for n in self.tabs().into_iter().filter(|n| n != &current) {
                        let dst = self
                            .accounts
                            .previous
                            .get(&n)
                            .cloned()
                            .filter(|p| !p.split_once(':').is_some_and(|(a, _)| a.contains(',')))
                            .unwrap_or_else(|| format!("{n}:/"));
                        if panels::link(
                            u,
                            "\u{e753}",
                            &format!(
                                "{}    {}",
                                self.accounts.label(&n),
                                dst.split_once(':').map(|v| v.1).unwrap_or("/")
                            ),
                        ) {
                            for mut task in d.items.clone() {
                                task.dst = child(&dst, &task.name);
                                self.add_job(task, false)
                            }
                            self.st.relay = false;
                            self.expanded = true;
                        }
                    }
                },
            );
            self.st.relay &= open
        }
        self.conflict_dialog(c);
        if self.st.note.is_some_and(|a| a.elapsed().as_secs_f32() < 7.) && self.st.closed.is_some() {
            let name = self.st.closed.clone().unwrap();
            let elapsed = self.st.note.unwrap().elapsed().as_secs_f32();
            let enter = ease_out_cubic((elapsed / 0.20).clamp(0., 1.));
            let exit = ((7. - elapsed) / 0.28).clamp(0., 1.);
            let vis = enter * exit;
            if enter < 1. || exit < 1. {
                c.request_repaint();
            }
            Area::new("undo".into())
                .order(Order::Foreground)
                .fade_in(false)
                .anchor(Align2::CENTER_BOTTOM, vec2(0., -80. + 10. * (1. - enter)))
                .show(c, |u| {
                    u.set_opacity(vis.max(0.01));
                    Frame::popup(u.style()).show(u, |u| {
                        u.horizontal(|u| {
                            u.label(format!("{} closed", self.accounts.label(&name)));
                            if u.button("Undo").clicked() {
                                self.st.note = None;
                                self.switch(&name)
                            }
                        });
                    });
                });
            c.request_repaint_after(Duration::from_millis(250));
        }
    }
    pub fn add_job(&mut self, t: Task, replace: bool) {
        if self.jobs.iter().any(|j| {
            (j.active() || matches!(j.status.as_str(), "Queued" | "On hold"))
                && j.task.dst.eq_ignore_ascii_case(&t.dst)
        }) {
            return;
        }
        let j = Job::new(t);
        j.m.replace.store(replace, Relaxed);
        self.jobs.push(j);
        self.expanded = true
    }
    fn conflict_dialog(&mut self, c: &Context) {
        let Some((mut t, size)) = self.st.conflicts.front().cloned() else {
            return;
        };
        let mut done = false;
        let mut open = true;
        panels::panel(c, "File already exists", "\u{e7ba}", 510., &mut open, |u| {
            u.strong(&t.name);
            u.label(format!(
                "Incoming {}    ·    Existing {}",
                bytes(t.size),
                bytes(size.max(0) as u64)
            ));
            u.label(&t.dst);
            if self.st.compare.as_ref().is_some_and(|x| x.is_finished()) {
                self.st.comparison = self.st.compare.take().unwrap().join().unwrap_or_default()
            }
            if self.st.compare.is_some() {
                u.spinner();
                c.request_repaint_after(Duration::from_millis(150));
            } else if u.button("Compare checksums").clicked() {
                let job = t.clone();
                self.st.compare = Some(spawn(move || {
                    let hash = |p: &str| {
                        run(&["md5sum", p, "--retries", "1"])
                            .ok()?
                            .split_whitespace()
                            .next()
                            .filter(|s| s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                            .map(str::to_owned)
                    };
                    match (hash(&job.src), hash(&job.dst)) {
                        (Some(a), Some(b)) => {
                            if a == b {
                                "Matching MD5"
                            } else {
                                "Different contents"
                            }
                        }
                        _ => "Checksum unavailable",
                    }
                    .into()
                }))
            }
            u.label(&self.st.comparison);
            u.horizontal(|u| {
                if u.button("Skip").clicked() {
                    done = true
                }
                if u.button("Keep both").clicked() {
                    let stem = Path::new(&t.name)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let ext = Path::new(&t.name)
                        .extension()
                        .map(|e| format!(".{}", e.to_string_lossy()))
                        .unwrap_or_default();
                    for i in 2..10000 {
                        let n = format!("{stem} ({i}){ext}");
                        let dst = child(&parent(&t.dst), &n);
                        if !self.panes[t.down as usize]
                            .rows
                            .iter()
                            .any(|r| r.1.eq_ignore_ascii_case(&n))
                            && !self
                                .jobs
                                .iter()
                                .any(|j| j.task.dst.eq_ignore_ascii_case(&dst))
                        {
                            t.name = n;
                            t.dst = dst;
                            self.add_job(t.clone(), false);
                            done = true;
                            break;
                        }
                    }
                }
                if u.button("Replace file")
                    .on_hover_text("Overwrite the existing destination")
                    .clicked()
                {
                    self.add_job(t.clone(), true);
                    done = true
                }
                if u.button("Skip all").clicked() {
                    self.st.conflicts.clear();
                    done = true
                }
            });
        });
        if done || !open {
            self.st.conflicts.pop_front();
            self.st.compare = None;
            self.st.comparison.clear()
        }
    }
}

impl Studio {
    pub fn reset_removed(&mut self, name: &str) {
        self.conflicts.retain(|(task, _)| {
            shared::account(&task.src) != name && shared::account(&task.dst) != name
        });
        self.compare = None;
        self.comparison.clear();
        self.results.clear();
        self.workers.clear();
        self.look = Default::default();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_round_trip() {
        let mut app = App::default();
        app.st.hidden.insert("OmniDrive2".into());
        app.st.limit = 8;
        app.st
            .bookmarks
            .insert("OmniDrive:/Sample".into(), "Example bookmark".into());
        app.jobs.push(Job::new(Task {
            src: "OmniDrive:/clip.mp4".into(),
            dst: "C:/Temp/clip.mp4".into(),
            name: "clip.mp4".into(),
            dir: false,
            down: true,
            size: 154,
        }));
        app.persist();
        let raw = fs::read(store()).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("clip.mp4"));
        let mut fresh = App::default();
        fresh.restore();
        assert!(fresh.st.hidden.contains("OmniDrive2"));
        assert_eq!(fresh.st.bookmarks, app.st.bookmarks);
        assert_eq!(fresh.st.limit, 8);
        assert_eq!(fresh.jobs[0].status, "Interrupted");
        assert!(!fresh.jobs[0].active());
        fs::remove_file(store()).unwrap();
    }
}
