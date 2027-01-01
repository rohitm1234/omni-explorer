use super::*;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::{Duration, Instant},
};

#[cfg(test)]
pub fn home() -> PathBuf {
    env::temp_dir()
        .join(format!("Omni-Test-{}", std::process::id()))
        .join("Omni Explorer")
}
#[cfg(not(test))]
pub fn home() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Omni Explorer")
}
pub fn legacy() -> PathBuf {
    home().with_file_name("RZE Explorer").join("clients")
}
pub fn clients() -> PathBuf {
    home().join("clients")
}
pub fn is_native(name: &str) -> bool {
    let s = name.to_ascii_uppercase();
    ["RZEDRIVE", "OMNIDRIVE"].iter().any(|prefix| {
        s.strip_prefix(prefix)
            .is_some_and(|tail| tail.bytes().all(|c| c.is_ascii_digit()))
    })
}
pub fn saved() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for dir in [clients(), legacy()] {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for f in entries.flatten() {
                let path = f.path();
                if path.extension().is_none_or(|s| s != "json")
                    || !is_native(&path.file_stem().unwrap_or_default().to_string_lossy())
                {
                    continue;
                }
                if let Some((id, _)) = client(&path) {
                    if ids.insert(id) {
                        paths.push(path)
                    }
                }
            }
        }
    }
    for (name, provider) in vault::list() {
        if provider == "drive" {
            if let Some((id, _)) = vault::saved_client(&name) {
                if ids.insert(id) {
                    paths.push(vault::home().join(format!("{name}.vault")))
                }
            }
        }
    }
    if let Ok(exe) = env::current_exe() {
        let bundled = exe.with_file_name("google-desktop.json");
        if let Some((id, _)) = client(&bundled) {
            if ids.insert(id) {
                paths.insert(0, bundled);
            }
        }
    }
    paths.sort();
    paths
}
pub fn unused(base: &str, remotes: &str, dir: &Path) -> String {
    let mut n = 1;
    loop {
        let name = if n == 1 {
            base.to_string()
        } else {
            format!("{base}{n}")
        };
        if !vault::home().join(&name).exists()
            && !dir.join(format!("{name}.json")).exists()
            && !remotes
                .lines()
                .any(|x| x.eq_ignore_ascii_case(&format!("{name}:")))
        {
            return name;
        }
        n += 1;
    }
}
#[derive(Default)]
pub struct Accounts {
    pub profiles: identity::Profiles,
    pub saved: Vec<PathBuf>,
    pub previous: BTreeMap<String, String>,
    pub reveal: bool,
    quota: Option<(u64, u64)>,
    checked: Option<Instant>,
    which: String,
    worker: Option<JoinHandle<Option<(u64, u64)>>>,
}
impl Accounts {
    pub fn load(&mut self) {
        self.saved = saved();
    }
    pub fn label(&self, name: &str) -> String {
        self.profiles.name(name)
    }
    fn poll(&mut self, c: &Context, account: &str, force: bool) {
        if self.which != account
            || force
            || self
                .checked
                .is_none_or(|t| t.elapsed() > Duration::from_secs(120))
        {
            if self.which != account {
                self.quota = None
            }
            self.which = account.into();
            self.checked = Some(Instant::now());
            let name = format!("{account}:");
            self.worker = if account.is_empty() {
                None
            } else {
                Some(spawn(move || {
                    let text = run(&["about", &name, "--json", "--retries", "1"]).ok()?;
                    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
                    let total = v["total"].as_u64()?;
                    let free = v["free"].as_u64()?;
                    Some((total.saturating_sub(free), total))
                }))
            }
        }
        if self.worker.as_ref().is_some_and(|j| j.is_finished()) {
            self.quota = self.worker.take().unwrap().join().unwrap_or_default()
        }
        if self.worker.is_some() {
            c.request_repaint_after(Duration::from_millis(180));
        }
    }
}
impl App {
    pub fn switch(&mut self, name: &str) {
        self.st.hidden.remove(name);
        if self.st.closed.as_deref() == Some(name) {
            self.st.closed = None
        }
        let current = shared::account(&self.panes[0].path).to_owned();
        if current != name {
            if !current.is_empty() {
                self.accounts
                    .previous
                    .insert(current, self.panes[0].path.clone());
            }
            self.panes[0] = Pane::default();
            let path = self
                .accounts
                .previous
                .get(name)
                .cloned()
                .unwrap_or_else(|| format!("{name}:/"));
            self.panes[0].go(path);
            self.accounts.reveal = true;
        }
        self.picker = false;
        self.menu = None;
        self.shares.popup = false;
    }
    pub fn tabs(&self) -> Vec<String> {
        let current = shared::account(&self.panes[0].path);
        let mut result: Vec<_> = self
            .roots
            .iter()
            .filter_map(|r| r.strip_suffix(':'))
            .filter(|n| {
                is_native(n)
                    || *n == current
                    || self.google.iter().any(|s| s == *n)
                    || self.accounts.previous.contains_key(*n)
            })
            .map(str::to_string)
            .collect();
        result.sort_by_key(|n| (!n.starts_with("RZEDrive"), n.to_lowercase()));
        result.retain(|s| !self.st.hidden.contains(s) && !self.accounts.profiles.failed(s));
        result.sort_by_key(|s| {
            self.st
                .order
                .iter()
                .position(|n| s == n)
                .unwrap_or(usize::MAX)
        });
        result
    }
    pub fn begin_drive(&mut self) {
        self.accounts.saved = saved();
        self.advanced = self.accounts.saved.is_empty();
        self.oauth_path.clear();
        self.imported = None;
        self.picker = false;
        self.setup = true;
        self.shares.popup = false;
        self.menu = None;
    }
    pub fn account_bar(&mut self, u: &mut Ui, r: Rect) {
        let current = shared::account(&self.panes[0].path).to_string();
        self.accounts
            .poll(u.ctx(), &current, u.input(|i| i.key_pressed(Key::F5)));
        let wide = r.width() > 835.;
        let qw = if wide { 240. } else { 172. };
        let add = if wide { 163. } else { 40. };
        let bar = rect(r.left(), r.top(), r.width() - qw - add - 18., r.height());
        let names = self.tabs();
        let mut choice = None;
        let mut strip = box_ui(u, bar, "account-tabs");
        let reveal = std::mem::take(&mut self.accounts.reveal);
        let mut close = None;
        let mut movement = None;
        let mut step = 0;
        if u.ctx().pointer_hover_pos().is_some_and(|p| bar.contains(p)) {
            let scroll = u.input(|i| i.raw_scroll_delta.x);
            if scroll.abs() > 0.5 && self.st.wheel.is_none_or(|t| t.elapsed().as_millis() > 360) {
                step = if scroll < 0. { 1 } else { -1 };
                self.st.wheel = Some(Instant::now());
            }
        }
        for e in u.input(|i| i.events.clone()) {
            if let Event::Touch { phase, pos, .. } = e {
                match phase {
                    TouchPhase::Start if bar.contains(pos) => {
                        self.st.swipe = Some((pos, u.input(|i| i.time)))
                    }
                    TouchPhase::End | TouchPhase::Cancel => {
                        if let Some((orig, t)) = self.st.swipe.take() {
                            if phase == TouchPhase::End
                                && (orig.x - pos.x).abs() > 40.
                                && u.input(|i| i.time) - t < 0.48
                            {
                                step = if pos.x < orig.x { 1 } else { -1 };
                                self.st.drag = None
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        ScrollArea::horizontal()
            .auto_shrink([false, false])
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut strip, |u| {
                u.horizontal(|u| {
                    for (i, name) in names.iter().enumerate() {
                        let title = self.accounts.label(name);
                        let active = *name == current;
                        let width = (u
                            .painter()
                            .layout_no_wrap(title.clone(), face("strong", 13.), TEXT)
                            .size()
                            .x
                            + 81.)
                            .clamp(150., 260.);
                        let (tab, _) = u.allocate_exact_size(vec2(width, 36.), Sense::hover());
                        let body = rect(tab.left(), tab.top(), width - 32., 36.);
                        let res =
                            u.interact(body, u.id().with(("tab", name)), Sense::click_and_drag());
                        let mix = u.ctx().animate_bool_with_time_and_easing(
                            res.id.with("on"),
                            active,
                            0.18,
                            ease_out_cubic,
                        );
                        let hover = u.ctx().animate_bool_with_time_and_easing(
                            res.id.with("hover"),
                            res.hovered(),
                            0.13,
                            ease_out_cubic,
                        );
                        let bg = Color32::from_black_alpha(46).lerp_to_gamma(HOVER, hover);
                        u.painter()
                            .rect_filled(tab, 19., bg.lerp_to_gamma(TEXT, mix));
                        let col = TEXT.lerp_to_gamma(BG, mix);
                        let center = tab.left_center() + vec2(18., 0.);
                        self.accounts
                            .profiles
                            .draw(u, name, center, 13., self.color(name));
                        label(
                            u,
                            rect(tab.left() + 37., tab.top(), width - 69., 36.),
                            &title,
                            13.,
                            col,
                            true,
                        );
                        if active && reveal {
                            u.scroll_to_rect(tab, None)
                        }
                        if res.drag_started() {
                            self.st.drag = Some(name.to_owned())
                        }
                        if res.clicked() {
                            choice = Some(name.clone())
                        }
                        if res.middle_clicked()
                            || action(
                                u,
                                rect(tab.right() - 31., tab.top() + 5., 26., 26.),
                                "\u{e711}",
                                "",
                                "Close tab · Account stays connected",
                                col,
                                Color32::TRANSPARENT,
                            )
                        {
                            close = Some(name.clone())
                        }
                        res.on_hover_cursor(CursorIcon::Grab).on_hover_text(format!(
                            "{title}   ·   Ctrl + {}\n{}\nDrag to reorder",
                            i + 1,
                            self.accounts.profiles.subtitle(name)
                        ));
                        if let Some(src) = self.st.drag.clone() {
                            if u.ctx()
                                .pointer_hover_pos()
                                .is_some_and(|p| tab.contains(p) && bar.contains(p))
                            {
                                let x = if names.iter().position(|n| n == &src).unwrap_or(0) < i {
                                    tab.right()
                                } else {
                                    tab.left()
                                };
                                u.painter()
                                    .vline(x, tab.y_range(), Stroke::new(3_f32, MINT));
                                if u.input(|i| i.pointer.primary_released()) {
                                    movement = Some((src, i))
                                }
                            }
                        }
                    }
                    if names.is_empty() {
                        u.label("Open a drive in Accounts");
                    }
                });
            });
        if u.input(|i| !i.pointer.primary_down()) {
            self.st.drag = None
        }
        if step != 0 {
            self.change(step)
        } else if let Some((n, i)) = movement {
            self.move_tab(n, i)
        } else if let Some(n) = close {
            self.hide_tab(n)
        } else if let Some(n) = choice {
            self.switch(&n)
        }

        if action(
            u,
            rect(bar.right() + 8., r.top(), add, 37.),
            "\u{e710}",
            if wide { "Add Google Drive" } else { "" },
            "Connect another Google account",
            LILAC,
            ACTIVE,
        ) {
            self.begin_drive()
        }
        let area = rect(r.right() - qw + 12., r.top(), qw - 16., 37.);
        if let Some((used, total)) = self.accounts.quota {
            let frac = used as f32 / total.max(1) as f32;
            let value = format!("{} / {}", bytes(used), bytes(total));
            label(
                u,
                rect(area.left(), area.top(), area.width() - 43., 22.),
                &value,
                12.5,
                TEXT,
                true,
            );
            u.painter().text(
                pos2(area.right(), area.top() + 11.),
                Align2::RIGHT_CENTER,
                format!("{:.0}%", frac * 100.),
                face("strong", 12.),
                MUTED,
            );
            let track = rect(area.left(), area.top() + 27., area.width(), 4.);
            u.painter().rect_filled(track, 2., LINE);
            if used > 0 {
                gradient(
                    u,
                    rect(track.left(), track.top(), track.width() * frac, 4.),
                    LILAC,
                    MINT,
                )
            }
            u.allocate_rect(area, Sense::hover()).on_hover_text(format!(
                "{} free across this account",
                bytes(total.saturating_sub(used))
            ));
        } else {
            label(
                u,
                area,
                if self.accounts.worker.is_some() {
                    "Checking storage…"
                } else if current.is_empty() {
                    "No account selected"
                } else {
                    "Storage unavailable"
                },
                13.,
                MUTED,
                false,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_drives() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(
            unused("OmniDrive", "RZEDrive:\nOmniDrive:\n", tmp.path()),
            "OmniDrive2"
        );
        std::fs::write(tmp.path().join("OmniDrive2.json"), "").unwrap();
        assert_eq!(
            unused("OmniDrive", "OmniDrive:\n", tmp.path()),
            "OmniDrive3"
        );
        let mut app = App::default();
        app.roots = vec!["RZEDrive:".into(), "OmniDrive:".into()];
        app.panes[0].path = "RZEDrive:/A".into();
        app.accounts
            .previous
            .insert("OmniDrive".into(), "OmniDrive:/B".into());
        app.switch("OmniDrive");
        assert_eq!(app.panes[0].path, "OmniDrive:/B");
        app.switch("RZEDrive");
        assert_eq!(app.panes[0].path, "RZEDrive:/A");
    }
}

#[cfg(test)]
mod interaction {
    use super::*;
    #[test]
    fn account_controls_work_at_two_widths() {
        for width in [680., 1240.] {
            let mut app = App::default();
            app.roots = vec!["OmniDrive:".into(), "OmniDrive2:".into()];
            app.google = vec!["OmniDrive".into(), "OmniDrive2".into()];
            app.panes[0].path = "OmniDrive:/".into();
            let ctx = Context::default();
            let mut fonts = FontDefinitions::default();
            for family in ["strong", "symbols"] {
                fonts.families.insert(
                    FontFamily::Name(family.into()),
                    fonts.families[&FontFamily::Proportional].clone(),
                );
            }
            ctx.set_fonts(fonts);
            let frame = |events: Vec<Event>, app: &mut App| {
                let input = RawInput {
                    screen_rect: Some(rect(0., 0., width, 720.)),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(input, |c| {
                    CentralPanel::default().frame(Frame::NONE).show(c, |u| {
                        let strip = rect(12., 73., width - 24., 44.);
                        app.account_bar(&mut box_ui(u, strip, "account-bar"), strip);
                        let head = rect(12., 0., width - 24., 75.);
                        app.header(&mut box_ui(u, head, "header"), head);
                    });
                });
            };
            frame(vec![], &mut app);
            let click = |x, app: &mut App| {
                let pos = pos2(x, 90.);
                for pressed in [true, false] {
                    frame(
                        vec![
                            Event::PointerMoved(pos),
                            Event::PointerButton {
                                pos,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                        app,
                    )
                }
            };
            click(140., &mut app);
            assert_eq!(app.tabs(), vec!["OmniDrive2"]);
            assert_eq!(app.panes[0].path, "OmniDrive2:/");
            assert!(app.roots.contains(&"OmniDrive:".into()));
            app.switch("OmniDrive");
            app.move_tab("OmniDrive".into(), 1);
            assert_eq!(app.tabs(), vec!["OmniDrive2", "OmniDrive"]);
            app.move_tab("OmniDrive".into(), 0);
            frame(vec![], &mut app);
            click(216., &mut app);
            assert_eq!(app.panes[0].path, "OmniDrive2:/");
            click(65., &mut app);
            assert_eq!(app.panes[0].path, "OmniDrive:/");
            click(
                if width > 900. {
                    width - 312.
                } else {
                    width - 209.
                },
                &mut app,
            );
            assert!(app.setup);
        }
    }
}
