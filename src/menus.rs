use super::*;

pub const COFFEE: &str = "https://buymeacoffee.com/rohitmamodia";
pub fn support(u: &mut Ui, r: Rect) {
    let response = u
        .allocate_rect(r, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let tint = Color32::from_rgb(255, 218, 139);
    let ink = Color32::from_rgb(44, 34, 22);
    let hover = u.ctx().animate_bool_with_time_and_easing(
        response.id.with("hover"),
        response.hovered(),
        0.15,
        ease_out_cubic,
    );
    let press = u.ctx().animate_bool_with_time_and_easing(
        response.id.with("press"),
        response.is_pointer_button_down_on(),
        0.08,
        ease_out_cubic,
    );
    let p = u.painter();
    p.rect_filled(
        r.shrink(0.6 * press),
        18.,
        tint.lerp_to_gamma(Color32::from_rgb(255, 234, 184), hover)
            .gamma_multiply(1. - 0.08 * press),
    );
    let center = if r.width() > 90. {
        pos2(r.left() + 19., r.center().y)
    } else {
        r.center()
    };
    let line = Stroke::new(1.6_f32, ink);
    p.circle_stroke(center + vec2(5., 1.), 3., line);
    p.rect_filled(
        Rect::from_center_size(center + vec2(-1., 1.5), vec2(12., 9.)),
        CornerRadius {
            nw: 1,
            ne: 1,
            sw: 4,
            se: 4,
        },
        ink,
    );
    for dx in [-3., 1.] {
        p.line_segment([center + vec2(dx, -6.), center + vec2(dx + 0.7, -8.)], line);
    }
    p.line_segment([center + vec2(-8., 8.), center + vec2(7., 8.)], line);
    if r.width() > 90. {
        label(
            u,
            rect(r.left() + 34., r.top(), r.width() - 37., r.height()),
            "Buy me a coffee",
            13.5,
            ink,
            true,
        );
    }
    if response
        .on_hover_text("Buy me a coffee · Support Rohit on Buy Me a Coffee")
        .clicked()
    {
        u.ctx().open_url(OpenUrl::new_tab(COFFEE));
    }
}
fn heading(u: &mut Ui, text: &str) {
    u.set_min_width(202.);
    u.set_max_width(266.);
    u.spacing_mut().button_padding = vec2(9., 6.);
    u.spacing_mut().item_spacing.y = 2.;
    u.add(Label::new(RichText::new(text).color(MUTED).size(12.5)).truncate())
        .on_hover_text(text);
    u.separator();
}
fn animate_menu_layer(u: &Ui) {
    let eased = open_progress(u.ctx(), u.layer_id().id, 0.17);
    if eased < 1. {
        u.ctx().transform_layer_shapes(
            u.layer_id(),
            emath::TSTransform::from_translation(vec2(0., -5. * (1. - eased))),
        );
    }
}
fn option(u: &mut Ui, title: &str) -> bool {
    let text = if title.starts_with("Cancel") {
        RichText::new(title).color(Color32::from_rgb(255, 171, 155))
    } else {
        RichText::new(title)
    };
    let icon = match title.split_whitespace().next().unwrap_or("") {
        "Pause" => "\u{e769}",
        "Resume" | "Retry" => "\u{e768}",
        "Cancel" | "Remove" => "\u{e711}",
        "Open" => "\u{e8b7}",
        "Quick" => "\u{e890}",
        "Download" => "\u{e896}",
        "Upload" => "\u{e898}",
        "Bookmark" => "\u{e734}",
        "Compare" => "\u{e714}",
        "Refresh" => "\u{e72c}",
        _ => "\u{e8c8}",
    };
    let (r, a) = u.allocate_exact_size(vec2(u.available_width().max(211.), 32.), Sense::click());
    let a = a.on_hover_cursor(CursorIcon::PointingHand);
    let hover = u.ctx().animate_bool_with_time_and_easing(
        a.id.with("hover"),
        a.hovered(),
        0.13,
        ease_out_cubic,
    );
    let press = u.ctx().animate_bool_with_time_and_easing(
        a.id.with("press"),
        a.is_pointer_button_down_on(),
        0.08,
        ease_out_cubic,
    );
    if hover > 0.01 {
        u.painter().rect_filled(
            r.shrink(0.5 * press),
            8.,
            ACTIVE.gamma_multiply(hover * (1. - 0.1 * press)),
        );
    }
    let color = if title.starts_with("Cancel") {
        Color32::from_rgb(255, 171, 155)
    } else {
        TEXT
    };
    glyph(
        u,
        r.left_center() + vec2(16. + 1.8 * hover, 0.),
        icon,
        14.,
        if color == TEXT {
            LILAC.lerp_to_gamma(TEXT, hover * 0.4)
        } else {
            color
        },
    );
    label(
        u,
        rect(r.left() + 34., r.top(), r.width() - 36., 32.),
        text.text(),
        14.,
        color,
        false,
    );
    if a.clicked() {
        u.close_menu();
        true
    } else {
        false
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAction {
    Explorer,
    Open,
    Send,
    Relay,
    Compare,
    Bookmark,
    Names,
    Paths,
    Refresh,
}
pub fn files(u: &mut Ui, drag: &Drag) -> Option<FileAction> {
    let choice = files_inner(u, drag);
    animate_menu_layer(u);
    choice
}
fn files_inner(u: &mut Ui, drag: &Drag) -> Option<FileAction> {
    use FileAction::*;
    let list = &drag.items;
    let first = list.first()?;
    let one = list.len() == 1;
    let cloud = drag.side == 0;
    let name = if one {
        first.name.to_owned()
    } else {
        format!("{} selected", list.len())
    };
    heading(u, &name);
    if one
        && option(
            u,
            if first.dir {
                "Open folder"
            } else {
                "Quick Look"
            },
        )
    {
        return Some(Open);
    }
    if option(
        u,
        if cloud {
            "Download to PC"
        } else {
            "Upload to cloud"
        },
    ) {
        return Some(Send);
    }
    if one && !cloud && option(u, "Open in Explorer") {
        return Some(Explorer);
    }
    if cloud && option(u, "Copy to another drive") {
        return Some(Relay);
    }
    if !cloud
        && list
            .iter()
            .any(|f| !f.dir && media::kind(&f.name) == "Video")
        && option(u, "Compare videos")
    {
        return Some(Compare);
    }
    if one && first.dir && option(u, "Bookmark folder") {
        return Some(Bookmark);
    }
    u.separator();
    if option(u, if one { "Copy name" } else { "Copy names" }) {
        return Some(Names);
    }
    if option(u, if one { "Copy path" } else { "Copy paths" }) {
        return Some(Paths);
    }
    if option(u, "Refresh folder") {
        return Some(Refresh);
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobAction {
    Explorer,
    Pause,
    Resume,
    Hold,
    Continue,
    Cancel,
    Retry,
    Restart,
    Source,
    Destination,
    CopyPath,
    Remove,
}
impl JobAction {
    fn title(self) -> &'static str {
        use JobAction::*;
        match self {
            Pause => "Pause download",
            Resume => "Resume download",
            Hold => "Pause in queue",
            Continue => "Resume in queue",
            Cancel => "Cancel transfer",
            Retry => "Retry",
            Restart => "Resume transfer",
            Source => "Open source folder",
            Destination => "Open destination folder",
            Explorer => "Open in Explorer",
            CopyPath => "Copy destination path",
            Remove => "Remove from history",
        }
    }
}
impl Job {
    pub fn actions(&self) -> Vec<JobAction> {
        use JobAction::*;
        let mut list = vec![];
        if self.active() {
            if !self.m.cancel.load(Relaxed) {
                if self.task.down && !self.m.sending.load(Relaxed) {
                    list.push(if self.m.pause.load(Relaxed) {
                        Resume
                    } else {
                        Pause
                    });
                }
                list.push(Cancel)
            }
        } else {
            match self.status.as_str() {
                "Queued" => list.extend([Hold, Cancel]),
                "On hold" => list.extend([Continue, Cancel]),
                "Interrupted" => list.push(Restart),
                s if s == "Cancelled" || s.starts_with("Failed") => list.push(Retry),
                _ => {}
            }
        }
        if self.local_endpoint().is_some() {
            list.push(Explorer);
        }
        list.extend([Destination, Source, CopyPath]);
        if !self.active() && !matches!(self.status.as_str(), "Queued" | "On hold" | "Interrupted") {
            list.push(Remove)
        }
        list
    }
    pub fn menu(&self, r: &Response) -> Option<JobAction> {
        let mut choice = None;
        r.context_menu(|u| {
            heading(u, &self.task.name);
            for a in self.actions() {
                if a == JobAction::Explorer
                    || (a == JobAction::Destination && self.local_endpoint().is_none())
                    || a == JobAction::Remove
                {
                    u.separator();
                }
                if option(u, a.title()) {
                    choice = Some(a);
                }
            }
            animate_menu_layer(u);
        });
        choice
    }
}
impl App {
    pub fn apply_job(&mut self, c: &Context, index: usize, choice: JobAction) {
        use JobAction::*;
        let Some(j) = self.jobs.get(index) else {
            return;
        };
        if !j.actions().contains(&choice) {
            return;
        }
        match choice {
            Pause | Resume => j.m.pause.store(choice == Pause, Relaxed),
            Hold => self.jobs[index].status = "On hold".into(),
            Continue => self.jobs[index].status = "Queued".into(),
            Cancel if j.active() => j.m.cancel.store(true, Relaxed),
            Cancel => self.jobs[index].status = "Cancelled".into(),
            Restart | Retry => {
                if self.jobs.iter().enumerate().any(|(i, x)| {
                    i != index
                        && (x.active() || matches!(x.status.as_str(), "Queued" | "On hold"))
                        && x.task.dst.eq_ignore_ascii_case(&j.task.dst)
                }) {
                    self.msg = "That destination is already queued".into();
                    return;
                }
                self.jobs[index] = Job::new(j.task.clone());
                self.msg = if self.paused {
                    "Queue is on hold · Choose Start queue to continue".into()
                } else {
                    String::new()
                };
            }
            Explorer => {
                if let Some(p) = j.local_endpoint().map(str::to_owned) {
                    self.explore_local(&p);
                }
            }
            CopyPath => c.copy_text(j.task.dst.clone()),
            Destination | Source => self.jump(parent(if choice == Source {
                &j.task.src
            } else {
                &j.task.dst
            })),
            Remove => {
                self.jobs.remove(index);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use JobAction::*;
    fn sample() -> Job {
        Job::new(Task {
            src: "Demo:/file.mp4".into(),
            dst: "C:/Example/file.mp4".into(),
            dir: false,
            name: "file.mp4".into(),
            down: true,
            size: 23,
        })
    }
    #[test]
    fn queue_and_history() {
        let c = Context::default();
        let mut a = App::default();
        a.jobs.push(sample());
        a.apply_job(&c, 0, Hold);
        assert_eq!(a.jobs[0].status, "On hold");
        a.apply_job(&c, 0, Continue);
        assert_eq!(a.jobs[0].status, "Queued");
        a.apply_job(&c, 0, Cancel);
        assert_eq!(a.jobs[0].status, "Cancelled");
        assert!(!a.jobs[0].actions().contains(&Resume));
        a.apply_job(&c, 0, Retry);
        assert_eq!(a.jobs[0].status, "Queued");
        a.jobs[0].status = "Interrupted".into();
        a.apply_job(&c, 0, Restart);
        assert_eq!(a.jobs[0].status, "Queued");
        a.jobs[0].status = "Completed".into();
        a.apply_job(&c, 0, Remove);
        assert!(a.jobs.is_empty());
    }
    #[test]
    fn active_actions_follow_direction() {
        let c = Context::default();
        let mut a = App::default();
        let mut j = sample();
        j.worker = Some(spawn(|| Ok(())));
        a.jobs.push(j);
        a.apply_job(&c, 0, Pause);
        assert!(a.jobs[0].m.pause.load(Relaxed));
        a.apply_job(&c, 0, Resume);
        assert!(!a.jobs[0].m.pause.load(Relaxed));
        a.jobs[0].task.down = false;
        assert!(!a.jobs[0].actions().contains(&Pause));
        a.apply_job(&c, 0, Cancel);
        assert!(a.jobs[0].m.cancel.load(Relaxed));
        assert!(!a.jobs[0].actions().contains(&Remove));
    }
    #[test]
    fn support_button_opens_only_the_supplied_url() {
        let c = Context::default();
        let mut events = vec![];
        for phase in [None, Some(true), Some(false)] {
            let pos = pos2(25., 25.);
            let mut input = RawInput::default();
            if let Some(pressed) = phase {
                input.events = vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    },
                ];
            }
            let out = c.run(input, |ctx| {
                CentralPanel::default().show(ctx, |u| support(u, rect(10., 10., 36., 34.)));
            });
            for cmd in out.platform_output.commands {
                if let OutputCommand::OpenUrl(url) = cmd {
                    events.push(url.url)
                }
            }
        }
        assert_eq!(events, ["https://buymeacoffee.com/rohitmamodia"]);
    }
}

impl Job {
    fn local_endpoint(&self) -> Option<&str> {
        let p = if self.task.down {
            &self.task.dst
        } else {
            &self.task.src
        };
        Path::new(p).is_absolute().then_some(p.as_str())
    }
}
fn explorer_target(p: &str) -> Option<(std::path::PathBuf, bool)> {
    let path = std::path::PathBuf::from(p.replace('/', "\\"));
    if !path.is_absolute() {
        return None;
    }
    if path.is_file() {
        return Some((path, true));
    }
    if path.is_dir() {
        return Some((path, false));
    }
    path.parent()
        .filter(|p| p.is_dir())
        .map(|folder| (folder.to_owned(), false))
}
impl App {
    pub fn explore_local(&mut self, path: &str) {
        let Some((target, select)) = explorer_target(path) else {
            self.msg = "The local folder is unavailable.".into();
            return;
        };
        let root = env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut cmd = Command::new(Path::new(&root).join("explorer.exe"));
        if select {
            cmd.arg("/select,");
        }
        if cmd.arg(target).spawn().is_err() {
            self.msg = "Could not open Windows File Explorer.".into();
        }
    }
}
#[cfg(test)]
#[test]
fn explorer_paths_and_transfers() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("Project A, cut");
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("Clip one.mp4");
    let path = file.to_str().unwrap();
    assert_eq!(explorer_target(path), Some((dir.clone(), false)));
    std::fs::write(&file, b"test").unwrap();
    assert_eq!(explorer_target(path), Some((file.clone(), true)));
    assert_eq!(
        explorer_target(dir.to_str().unwrap()),
        Some((dir.clone(), false))
    );
    assert!(explorer_target("OmniDrive:/Clip").is_none());
    let mut job = Job::new(Task {
        src: "Cloud:/Clip".into(),
        dst: path.into(),
        name: "Clip".into(),
        dir: false,
        down: true,
        size: 4,
    });
    assert!(job.actions().contains(&JobAction::Explorer));
    job.task.dst = "Cloud2:/Clip".into();
    assert!(!job.actions().contains(&JobAction::Explorer));
    job.task.down = false;
    job.task.src = path.into();
    assert_eq!(job.local_endpoint(), Some(path));
}
