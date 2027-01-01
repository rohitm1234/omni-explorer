use super::*;
const SURFACE: Color32 = Color32::from_rgb(28, 38, 45);
const TILE: Color32 = Color32::from_rgb(39, 52, 61);
const BASE: Color32 = Color32::from_rgb(19, 28, 34);
fn row(u: &mut Ui, h: f32) -> Rect {
    let (r, _) = u.allocate_exact_size(vec2(u.available_width(), h), Sense::hover());
    r
}
pub fn panel(
    c: &Context,
    title: &str,
    icon: &str,
    width: f32,
    open: &mut bool,
    content: impl FnOnce(&mut Ui),
) {
    let size = c.screen_rect().size();
    let w = width.min(size.x - 80.);
    let id = Id::new(("omni-panel", title));
    // Track each opening independently so a reopened panel animates again.
    let eased = open_progress(c, id, 0.20);
    let response = Modal::new(id)
        .area(
            Modal::default_area(id)
                .fade_in(false)
                .anchor(Align2::CENTER_CENTER, vec2(0., 14. * (1. - eased)))
                .default_size(vec2(w + 42., size.y - 40.)),
        )
        .backdrop_color(Color32::from_black_alpha((152. * eased).round() as u8))
        .frame(
            Frame::NONE
                .fill(SURFACE.gamma_multiply(eased))
                .corner_radius(22.)
                .stroke(Stroke::new(1_f32, LINE.gamma_multiply(eased)))
                .inner_margin(20),
        )
        .show(c, |u| {
            u.set_opacity(eased.max(0.01));
            u.set_width(w);
            u.spacing_mut().item_spacing = vec2(8., 9.);
            u.spacing_mut().button_padding = vec2(13., 9.);
            u.set_max_height(size.y - 84.);
            let head = row(u, 40.);
            let center = head.left_center() + vec2(19., 0.);
            u.painter().circle_filled(center, 19., ACTIVE);
            glyph(u, center, icon, 18., MINT);
            label(u, head.shrink2(vec2(51., 0.)), title, 21., TEXT, true);
            if action(
                u,
                rect(head.right() - 34., head.top() + 3., 34., 34.),
                "\u{e711}",
                "",
                "Close",
                TEXT,
                TILE,
            ) {
                *open = false;
            }
            u.add_space(5.);
            ScrollArea::vertical()
                .id_salt(title)
                .auto_shrink([false, true])
                .max_height(size.y - 151.)
                .show(u, |u| {
                    u.set_width(w - 6.);
                    content(u);
                });
        });
    if response.should_close() {
        *open = false
    }
}
fn info(u: &Ui, r: Rect, title: &str, sub: &str) {
    label(
        u,
        rect(r.left(), r.center().y - 22., r.width(), 23.),
        title,
        15.,
        TEXT,
        true,
    );
    label(
        u,
        rect(r.left(), r.center().y + 1., r.width(), 20.),
        sub,
        12.5,
        MUTED,
        false,
    );
}
fn tile(u: &mut Ui, h: f32) -> Rect {
    let r = row(u, h);
    u.painter().rect_filled(r, 13., TILE);
    r.shrink2(vec2(15., 0.))
}
pub fn link(u: &mut Ui, icon: &str, text: &str) -> bool {
    let r = row(u, 39.);
    let a = u
        .interact(r, u.auto_id_with(("open", text)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let mix = u
        .ctx()
        .animate_bool_with_time_and_easing(a.id.with("hover"), a.hovered(), 0.14, ease_out_cubic);
    let press = u.ctx().animate_bool_with_time_and_easing(
        a.id.with("press"),
        a.is_pointer_button_down_on(),
        0.08,
        ease_out_cubic,
    );
    u.painter().rect_filled(
        r,
        10.,
        TILE.lerp_to_gamma(ACTIVE, mix).gamma_multiply(1. - 0.08 * press),
    );
    if mix > 0.01 {
        u.painter().rect_stroke(
            r,
            10.,
            Stroke::new(1_f32, MINT.gamma_multiply(0.18 * mix)),
            StrokeKind::Inside,
        );
    }
    glyph(u, r.left_center() + vec2(20., 0.), icon, 15., MINT);
    label(u, r.shrink2(vec2(40., 0.)), text, 14., TEXT, false);
    glyph(
        u,
        r.right_center() - vec2(19. - 2.5 * mix, 0.),
        "\u{e76c}",
        11.,
        MUTED.lerp_to_gamma(TEXT, mix),
    );
    a.on_hover_text(text).clicked()
}
fn toggle(u: &mut Ui, title: &str, sub: &str, value: &mut bool, tint: Color32) {
    let r = row(u, 60.);
    let id = u.id().with(title);
    let response = u
        .interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hover = u.ctx().animate_bool_with_time_and_easing(
        id.with("hover"),
        response.hovered(),
        0.14,
        ease_out_cubic,
    );
    u.painter()
        .rect_filled(r, 13., TILE.lerp_to_gamma(HOVER, hover * 0.55));
    let r = r.shrink2(vec2(15., 0.));
    if response.clicked() {
        *value = !*value
    }
    info(
        u,
        rect(r.left(), r.top(), r.width() - 58., r.height()),
        title,
        sub,
    );
    let t = u.ctx().animate_bool_with_time_and_easing(
        id.with("switch"),
        *value,
        0.18,
        ease_out_cubic,
    );
    let track = Rect::from_center_size(r.right_center() - vec2(22., 0.), vec2(44., 24.));
    u.painter().rect_filled(
        track,
        12.,
        Color32::from_rgb(79, 94, 104).lerp_to_gamma(tint, t),
    );
    u.painter().circle_filled(
        track.left_center() + vec2(12. + 20. * t, 0.),
        9.,
        TEXT.lerp_to_gamma(BASE, t),
    );
}
impl App {
    pub fn preferences(&mut self, c: &Context) {
        let mut open = true;
        panel(c, "Settings", "\u{e713}", 610., &mut open, |u| {
            let name = shared::account(&self.panes[0].path).to_owned();
            let tint = self.color(&name);
            let tabs = row(u, 42.);
            u.painter().rect_filled(tabs, 14., BASE);
            let slot = (tabs.width() - 8.) / 4.;
            let pill_pos = smooth_target(
                u.ctx(),
                u.id().with("pref-pill"),
                self.st.section as f32,
                0.20,
            );
            u.painter().rect_filled(
                rect(tabs.left() + 4. + slot * pill_pos, tabs.top() + 4., slot, 34.),
                11.,
                ACTIVE,
            );
            for (i, text) in ["Appearance", "Transfers", "Bookmarks", "Shortcuts"]
                .iter()
                .enumerate()
            {
                let active = self.st.section == i;
                let r = rect(
                    tabs.left() + 4. + slot * i as f32,
                    tabs.top() + 4.,
                    slot,
                    34.,
                );
                let a = u
                    .interact(r, u.id().with(("pref", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if a.clicked() {
                    self.st.section = i
                }
                let hover = u.ctx().animate_bool_with_time_and_easing(
                    a.id.with("hover"),
                    a.hovered() && !active,
                    0.14,
                    ease_out_cubic,
                );
                if hover > 0.01 {
                    u.painter()
                        .rect_filled(r, 11., TILE.gamma_multiply(hover));
                }
                let on = u.ctx().animate_bool_with_time_and_easing(
                    a.id.with("on"),
                    active,
                    0.16,
                    ease_out_cubic,
                );
                u.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    *text,
                    face("strong", 14.),
                    MUTED.lerp_to_gamma(TEXT, on),
                );
            }
            u.add_space(5.);
            let section_fade = open_progress(u.ctx(), u.id().with(("pref-sec", self.st.section)), 0.18);
            u.scope(|u| {
            u.set_opacity(section_fade.max(0.01));
            u.add_space(6. * (1. - section_fade));
            match self.st.section {
                0 => {
                    if !name.is_empty() {
                        let r = tile(u, 72.);
                        self.accounts.profiles.draw(
                            u,
                            &name,
                            r.left_center() + vec2(20., 0.),
                            20.,
                            tint,
                        );
                        let left = r.left() + 54.;
                        let mut chosen = self.st.tint.get(&name).copied().unwrap_or_default();
                        let captions = ["Auto", "Lagoon", "Iris", "Ember", "Moss"];
                        info(
                            u,
                            rect(left, r.top(), r.right() - left - 206., r.height()),
                            &self.accounts.label(&name),
                            &format!("Account colour   ·   {}", captions[chosen.min(4)]),
                        );
                        for (i, color) in [
                            MUTED,
                            Color32::from_rgb(120, 216, 240),
                            Color32::from_rgb(201, 173, 249),
                            Color32::from_rgb(250, 178, 143),
                            Color32::from_rgb(156, 219, 183),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let at = r.right_center() - vec2(17. + (4 - i) as f32 * 39., 0.);
                            let a = u
                                .interact(
                                    Rect::from_center_size(at, Vec2::splat(36.)),
                                    u.id().with(("swatch", i)),
                                    Sense::click(),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(captions[i]);
                            if a.clicked() {
                                chosen = i;
                                self.st.tint.insert(name.clone(), i);
                            }
                            let ring = u.ctx().animate_bool_with_time_and_easing(
                                a.id.with("ring"),
                                chosen == i || a.hovered(),
                                0.15,
                                ease_out_cubic,
                            );
                            u.painter()
                                .circle_filled(at, 12., if i == 0 { HOVER } else { color });
                            if ring > 0.01 {
                                u.painter().circle_stroke(
                                    at,
                                    14.5 + ring,
                                    Stroke::new(
                                        1.6_f32,
                                        (if i == 0 { TEXT } else { color }).gamma_multiply(ring),
                                    ),
                                );
                            }
                            if i == 0 {
                                glyph(u, at, "\u{e777}", 13., TEXT)
                            } else if chosen == i {
                                glyph(u, at, "\u{e73e}", 12., BASE)
                            }
                        }
                    }
                    let before = self.st.auto;
                    toggle(
                        u,
                        "Auto-hide sidebar",
                        "Move to the left edge to reveal shared folders.",
                        &mut self.st.auto,
                        tint,
                    );
                    if self.st.auto != before {
                        self.shares.hidden = false;
                    }
                    toggle(
                        u,
                        "Focus mode",
                        "Hide the header and sidebar. Press F11 to restore them.",
                        &mut self.st.focus,
                        tint,
                    );
                    toggle(
                        u,
                        "Video details",
                        "Show resolution, duration, frame rate and codec on this PC.",
                        &mut self.panes[1].gallery.details,
                        tint,
                    );
                    if link(u, "\u{e714}", "Compare selected videos") {
                        self.st.inspector.start(self.panes[1].tasks(1).items);
                        self.st.tool = false;
                    }
                }
                1 => {
                    toggle(
                        u,
                        "Resume downloads on startup",
                        "Requeue interrupted downloads. Unsupported files may restart.",
                        &mut self.st.resume_downloads,
                        tint,
                    );
                    toggle(
                        u,
                        "Check for updates at startup",
                        "Ask before downloading a newer Windows release.",
                        &mut self.st.check_updates,
                        tint,
                    );
                    toggle(
                        u,
                        "Chrome Drive integration",
                        "Show Download with Omni in Google Drive and send folders to Downloads.",
                        &mut self.st.chrome_integration,
                        tint,
                    );
                    if u.button("Set up Chrome extension").clicked() {
                        if companion("chrome-setup").is_err() {
                            self.msg = "Reinstall Omni Explorer to restore Chrome setup.".into();
                        }
                    }
                    if link(u, "\u{e72c}", "Check for updates now") && companion("check").is_err() {
                        self.msg = "OmniTools.exe is missing from the app folder.".into();
                    }
                    if u.button("Download public Drive link").clicked() {
                        self.link.open = true;
                        self.st.tool = false;
                    }
                    let r = tile(u, 73.);
                    info(
                        u,
                        rect(r.left(), r.top(), r.width() - 166., 73.),
                        "Bandwidth limit",
                        "Applies to each new transfer. Zero is unlimited.",
                    );
                    let mut part = box_ui(
                        u,
                        rect(r.right() - 147., r.center().y - 17., 147., 38.),
                        "rate",
                    );
                    part.horizontal(|u| {
                        u.add(
                            DragValue::new(&mut self.st.limit)
                                .range(0..=10000)
                                .suffix(" MiB/s"),
                        );
                    });
                    toggle(
                        u,
                        "Hold queue",
                        "Pause waiting jobs while active transfers continue.",
                        &mut self.paused,
                        tint,
                    );
                    toggle(
                        u,
                        "Expand transfers",
                        "Show transfer details and recent history.",
                        &mut self.expanded,
                        tint,
                    );
                    if link(u, "\u{e8ab}", "Copy selected items to another drive") {
                        self.st.relay = true;
                        self.st.tool = false;
                    }
                }
                2 => {
                    u.horizontal(|u| {
                        for i in 0..2 {
                            if u.add_enabled(
                                self.panes[i].ready(),
                                Button::new(if i == 0 {
                                    "+   Cloud folder"
                                } else {
                                    "+   PC folder"
                                }),
                            )
                            .clicked()
                            {
                                let path = self.panes[i].path.clone();
                                self.st.bookmarks.insert(
                                    path.clone(),
                                    path.rsplit('/').next().unwrap_or("").into(),
                                );
                            }
                        }
                    });
                    if self.st.bookmarks.is_empty() {
                        u.add_space(18.);
                        u.label("Save the current folder in either pane to find it here.");
                    }
                    for (path, title) in self.st.bookmarks.clone() {
                        let r = tile(u, 57.);
                        let dest = if Path::new(&path).is_absolute() {
                            path.clone()
                        } else {
                            format!(
                                "{}   {}",
                                self.accounts.label(shared::account(&path)),
                                path.split_once(':').map(|v| v.1).unwrap_or("")
                            )
                        };
                        let area = rect(r.left(), r.top(), r.width() - 42., 57.);
                        let short = path.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or(
                            if title.contains("   /   ") {
                                title.rsplit("   /   ").next().unwrap_or("Folder")
                            } else {
                                "Root folder"
                            },
                        );
                        info(u, area, short, &dest);
                        if u.interact(area, u.id().with(&path), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(&dest)
                            .clicked()
                        {
                            self.jump(path.clone());
                            self.st.tool = false
                        }
                        if action(
                            u,
                            rect(r.right() - 30., r.center().y - 15., 30., 30.),
                            "\u{e711}",
                            "",
                            "Remove bookmark",
                            MUTED,
                            BASE,
                        ) {
                            self.st.bookmarks.remove(&path);
                        }
                    }
                }
                _ => {
                    for (title, key) in [
                        ("Commands", "Ctrl + K"),
                        ("Switch account", "Ctrl + 1–9"),
                        ("Close tab", "Ctrl + W"),
                        ("Reopen tab", "Ctrl + Shift + T"),
                        ("Quick Look", "Space"),
                        ("Focus mode", "F11"),
                        ("Refresh", "F5"),
                    ] {
                        let r = tile(u, 40.);
                        label(u, r, title, 14., TEXT, false);
                        u.painter().text(
                            r.right_center(),
                            Align2::RIGHT_CENTER,
                            key,
                            face("strong", 14.),
                            tint,
                        );
                    }
                }
            }
            });
        });
        self.st.tool &= open;
    }
    pub fn connected_names(&self) -> Vec<String> {
        self.roots
            .iter()
            .filter_map(|p| p.strip_suffix(':'))
            .filter(|&n| !self.google.iter().any(|s| s == n) || self.accounts.profiles.available(n))
            .map(str::to_owned)
            .collect()
    }
    pub fn account_picker(&mut self, u: &mut Ui) {
        let current = shared::account(&self.panes[0].path).to_owned();
        let names = self.connected_names();
        if names.is_empty() {
            if self
                .google
                .iter()
                .any(|n| !self.accounts.profiles.failed(n))
            {
                u.spinner();
                u.label("Checking accounts…");
            } else {
                u.label("Connect an account or press F5 to check again.");
            }
        }
        for n in names {
            let r = tile(u, 69.);
            let active = current == n;
            let managed = vault::managed(&n);
            let tint = self.color(&n);
            if active {
                u.painter().rect_stroke(
                    r.expand2(vec2(15., 0.)),
                    13.,
                    Stroke::new(1_f32, tint),
                    StrokeKind::Inside,
                );
            }
            self.accounts
                .profiles
                .draw(u, &n, r.left_center() + vec2(19., 0.), 19., tint);
            let area = rect(
                r.left(),
                r.top(),
                r.width() - if managed { 158. } else { 113. },
                r.height(),
            );
            let title = self.accounts.label(&n);
            let subtitle = self.accounts.profiles.subtitle(&n);
            info(
                u,
                rect(r.left() + 52., r.top(), area.width() - 52., r.height()),
                &title,
                &subtitle,
            );
            let click = u
                .interact(area, u.id().with(("account", &n)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(format!("{title}\n{subtitle}"))
                .clicked();
            let x = area.right();
            if action(
                u,
                rect(x, r.center().y - 16., 78., 32.),
                "",
                if active {
                    "Current"
                } else if self.st.hidden.contains(&n) {
                    "Reopen"
                } else {
                    "Open"
                },
                "Switch account",
                if active { BASE } else { TEXT },
                if active { tint } else { ACTIVE },
            ) || click
            {
                self.switch(&n)
            }
            if self.google.contains(&n)
                && action(
                    u,
                    rect(x + 81., r.center().y - 15., 30., 30.),
                    "\u{e72c}",
                    "",
                    "Refresh Google profile",
                    MUTED,
                    Color32::TRANSPARENT,
                )
            {
                self.accounts.profiles.refresh(&n);
            }
            if managed
                && action(
                    u,
                    rect(r.right() - 33., r.center().y - 16., 32., 32.),
                    "\u{e74d}",
                    "",
                    "Remove account from this PC",
                    Color32::from_rgb(252, 169, 152),
                    BASE,
                )
            {
                self.removing = Some(n);
                self.picker = false;
            }
        }
        u.add_space(6.);
        u.label(RichText::new("Add account").size(16.).strong());
        if link(u, "\u{e753}", "Google Drive") {
            self.begin_drive()
        }
        for (name, provider) in [("OneDrive", "onedrive"), ("Dropbox", "dropbox")] {
            if link(u, "\u{e710}", name) {
                self.connect(name, provider)
            }
        }
        u.hyperlink_to(
            "Manage Google permissions ↗",
            "https://myaccount.google.com/connections",
        );
    }
}

fn action(
    u: &mut Ui,
    r: Rect,
    ico: &str,
    title: &str,
    tip: &str,
    tint: Color32,
    fill: Color32,
) -> bool {
    let id = u.next_auto_id();
    u.skip_ahead_auto_ids(1);
    layout::action(&mut box_ui(u, r, id), r, ico, title, tip, tint, fill)
}

