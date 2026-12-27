use super::*;
pub const BG: Color32 = Color32::from_rgb(14, 18, 22);
pub const PANEL: Color32 = Color32::from_rgb(32, 41, 48);
pub const LINE: Color32 = Color32::from_rgb(66, 78, 86);
pub const MUTED: Color32 = Color32::from_rgb(195, 205, 214);
pub const TEXT: Color32 = Color32::from_rgb(235, 237, 246);
pub const LILAC: Color32 = Color32::from_rgb(191, 227, 245);
pub const MINT: Color32 = Color32::from_rgb(138, 221, 237);
pub const HOVER: Color32 = Color32::from_rgb(57, 71, 81);
pub const ACTIVE: Color32 = Color32::from_rgb(70, 90, 102);
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(1.), h.max(1.)))
}
pub fn box_ui(u: &mut Ui, r: Rect, salt: impl std::hash::Hash) -> Ui {
    let mut a = u.new_child(
        UiBuilder::new()
            .id_salt(salt)
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    a.set_clip_rect(r.intersect(u.clip_rect()));
    a
}
pub fn gradient(u: &Ui, r: Rect, start: Color32, end: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), start);
    m.colored_vertex(r.right_top(), end);
    m.colored_vertex(r.right_bottom(), end);
    m.colored_vertex(r.left_bottom(), start);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    u.painter().add(Shape::mesh(m));
}
pub fn card(u: &Ui, r: Rect) {
    u.painter()
        .rect(r, 12., PANEL, Stroke::new(1_f32, LINE), StrokeKind::Inside);
}
pub fn rule(u: &Ui, r: Rect, y: f32) {
    u.painter().hline(r.x_range(), y, Stroke::new(1_f32, LINE));
}
pub fn face(name: &str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(name.into()))
}
pub fn label(u: &Ui, r: Rect, s: &str, n: f32, c: Color32, bold: bool) {
    let font = if bold {
        face("strong", n)
    } else {
        FontId::proportional(n)
    };
    let job = epaint::text::LayoutJob::simple_singleline(s.replace(['\r', '\n'], " "), font, c);
    let mut job = job;
    job.wrap = epaint::text::TextWrapping {
        max_width: r.width(),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    let g = u.fonts(|f| f.layout_job(job));
    u.painter()
        .with_clip_rect(r.intersect(u.clip_rect()))
        .galley(pos2(r.left(), r.center().y - g.size().y / 2.), g, c);
}
pub fn glyph(u: &Ui, at: Pos2, ch: &str, size: f32, color: Color32) {
    u.painter()
        .text(at, Align2::CENTER_CENTER, ch, face("symbols", size), color);
}
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (1. - t).powi(3)
}
pub fn open_progress(c: &Context, id: Id, duration: f32) -> f32 {
    let now = c.input(|i| i.time);
    let frame = c.cumulative_pass_nr();
    let p = c.data_mut(|data| {
        let key = id.with("open-transition");
        let (last, start) = data.get_temp::<(u64, f64)>(key).unwrap_or((u64::MAX, now));
        let start = if last == u64::MAX || frame.saturating_sub(last) > 1 {
            now
        } else {
            start
        };
        data.insert_temp(key, (frame, start));
        ((now - start) / duration.max(0.01) as f64).clamp(0., 1.) as f32
    });
    if p < 1. {
        c.request_repaint();
    }
    ease_out_cubic(p)
}
pub fn smooth_target(c: &Context, id: Id, target: f32, duration: f32) -> f32 {
    let now = c.input(|i| i.time);
    let dur = duration.max(0.01) as f64;
    let (value, animating) = c.data_mut(|data| {
        let key = id.with("smooth-target");
        let (from, to, start) = data
            .get_temp::<(f32, f32, f64)>(key)
            .unwrap_or((target, target, now - dur));
        let (from, to, start) = if (to - target).abs() > 0.001 {
            let p = ((now - start) / dur).clamp(0., 1.) as f32;
            let cur = from + (to - from) * ease_out_cubic(p);
            (cur, target, now)
        } else {
            (from, to, start)
        };
        data.insert_temp(key, (from, to, start));
        let p = ((now - start) / dur).clamp(0., 1.) as f32;
        (from + (to - from) * ease_out_cubic(p), p < 1.)
    });
    if animating {
        c.request_repaint();
    }
    value
}
pub fn action(
    u: &mut Ui,
    r: Rect,
    ico: &str,
    title: &str,
    tip: &str,
    tint: Color32,
    fill: Color32,
) -> bool {
    action_state(u, r, ico, title, tip, tint, fill, false, tint)
}
pub fn action_state(
    u: &mut Ui,
    r: Rect,
    ico: &str,
    title: &str,
    tip: &str,
    tint: Color32,
    fill: Color32,
    active: bool,
    active_tint: Color32,
) -> bool {
    let a = u
        .allocate_rect(r, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let mix = u
        .ctx()
        .animate_bool_with_time_and_easing(a.id.with("hover"), a.hovered(), 0.14, ease_out_cubic);
    let on = u
        .ctx()
        .animate_bool_with_time_and_easing(a.id.with("active-state"), active, 0.18, ease_out_cubic);
    let press = u.ctx().animate_bool_with_time_and_easing(
        a.id.with("press"),
        a.is_pointer_button_down_on(),
        0.08,
        ease_out_cubic,
    );
    let base = fill.lerp_to_gamma(ACTIVE, on);
    let end = if base == Color32::TRANSPARENT {
        HOVER
    } else {
        base.gamma_multiply(1.22)
    };
    let bg = base.lerp_to_gamma(end, mix).gamma_multiply(1. - 0.10 * press);
    let draw_r = r.shrink(0.75 * press);
    u.painter().rect_filled(draw_r, 20., bg);
    let fg = tint.lerp_to_gamma(active_tint, on);
    let ring = mix.max(on * 0.7);
    if ring > 0.01 {
        u.painter().rect_stroke(
            draw_r,
            20.,
            Stroke::new(1_f32, fg.gamma_multiply(0.24 * ring)),
            StrokeKind::Inside,
        );
    }
    if title.is_empty() {
        glyph(u, r.center(), ico, 15., fg)
    } else {
        let start = if ico.is_empty() {
            10.
        } else {
            glyph(u, r.left_center() + vec2(17., 0.), ico, 14., fg);
            32.
        };
        label(
            u,
            rect(
                r.left() + start,
                r.top(),
                r.width() - start - 4.,
                r.height(),
            ),
            title,
            13.5,
            fg,
            true,
        );
    }
    a.on_hover_text(tip).clicked()
}
pub fn bytes(n: u64) -> String {
    let mut x = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if x < 1000. || unit == "TB" {
            return if x >= 100. || unit == "B" {
                format!("{x:.0} {unit}")
            } else {
                format!("{x:.1} {unit}")
            };
        }
        x /= 1000.
    }
    String::new()
}
pub fn speed(n: f64) -> String {
    if n < 1. {
        "0 MB/s".into()
    } else {
        format!("{}/s", bytes(n as u64))
    }
}
fn file_icon(u: &Ui, p: Pos2, dir: bool, n: &str, cloud: bool) {
    let paint = u.painter();
    if dir {
        let (base, top) = if cloud {
            (
                Color32::from_rgb(117, 170, 195),
                Color32::from_rgb(187, 223, 241),
            )
        } else {
            (
                Color32::from_rgb(190, 157, 120),
                Color32::from_rgb(242, 217, 181),
            )
        };
        paint.rect_filled(
            Rect::from_min_size(p + vec2(0., -8.), vec2(9., 7.)),
            2.,
            base,
        );
        paint.rect_filled(
            Rect::from_min_size(p + vec2(0., -6.), vec2(20., 14.)),
            2.,
            base,
        );
        paint.rect_filled(
            Rect::from_min_size(p + vec2(0., -3.5), vec2(20., 12.)),
            2.,
            top,
        );
    } else {
        let (s, c) = match n.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
            "jpg" | "jpeg" | "webp" | "gif" | "png" | "svg" => ("\u{eb9f}", MINT),
            "mp4" | "mkv" | "mov" | "webm" | "avi" => {
                ("\u{e714}", Color32::from_rgb(246, 152, 181))
            }
            "wav" | "mp3" | "m4a" => ("\u{e8d6}", LILAC),
            "zip" | "7z" | "rar" => ("\u{e7b8}", Color32::LIGHT_YELLOW),
            "prproj" | "prfpset" => {
                paint.text(
                    p + vec2(10., 0.),
                    Align2::CENTER_CENTER,
                    "Pr",
                    face("strong", 16.),
                    Color32::from_rgb(195, 180, 255),
                );
                return;
            }
            "aep" | "aepx" | "ffx" => {
                paint.text(
                    p + vec2(10., 0.),
                    Align2::CENTER_CENTER,
                    "Ae",
                    face("strong", 16.),
                    Color32::from_rgb(166, 175, 255),
                );
                return;
            }
            "pdf" => ("\u{ea90}", Color32::LIGHT_RED),
            _ => ("\u{e8a5}", Color32::from_rgb(132, 192, 247)),
        };
        glyph(u, p + vec2(10., 0.), s, 18., c)
    }
}
#[derive(Default)]
pub struct Pane {
    pub gallery: media::Gallery,
    pub popup: Option<menus::FileAction>,
    pub drive_title: String,
    pub portrait: Option<TextureId>,
    pub location: String,
    pub path: String,
    input: String,
    pub filter: String,
    pub rows: Vec<Item>,
    sel: std::collections::BTreeSet<usize>,
    anchor: Option<usize>,
    pub error: String,
    pub loading: Option<JoinHandle<Result<Vec<Item>, String>>>,
    history: Vec<(String, Option<String>)>,
    pub owner: Option<String>,
    sort_size: bool,
    reverse: bool,
    pub search: bool,
    editing: bool,
    focus: bool,
}
#[derive(Clone)]
pub struct Drag {
    pub side: usize,
    pub items: Vec<Task>,
}
impl Pane {
    pub fn select_owner(&mut self, p: String, owner: Option<String>, rows: Vec<Item>) {
        if (self.path != p || self.owner != owner) && !self.path.is_empty() {
            self.history.push((self.path.clone(), self.owner.clone()))
        }
        self.owner = owner;
        self.path = p;
        self.input = "/".into();
        self.loading = None;
        self.gallery.reset();
        self.rows = rows;
        self.error.clear();
        self.sel.clear();
        self.anchor = None;
        self.filter.clear();
        self.search = false;
    }
    pub fn go(&mut self, p: String) {
        if self.path != p && !self.path.is_empty() {
            self.history.push((self.path.clone(), self.owner.take()));
        }
        self.open(p)
    }
    fn open(&mut self, p: String) {
        let p = if p.ends_with(':') {
            format!("{p}/")
        } else {
            p.replace('\\', "/")
        };
        self.input = shared::display_path(&p);
        self.editing = false;
        self.search = false;
        self.path = p.clone();
        self.gallery.reset();
        self.rows.clear();
        self.error.clear();
        self.sel.clear();
        self.anchor = None;
        self.filter.clear();
        self.loading = None;
        if !p.is_empty() {
            self.loading = Some(spawn(move || list(&p)))
        }
    }
    pub fn ready(&self) -> bool {
        !self.path.is_empty() && self.loading.is_none() && self.error.is_empty()
    }
    pub fn tasks(&self, id: usize) -> Drag {
        Drag {
            side: id,
            items: self
                .sel
                .iter()
                .map(|&i| {
                    let (dir, n, s, key, _) = &self.rows[i];
                    Task {
                        src: key.clone().unwrap_or_else(|| child(&self.path, n)),
                        dst: String::new(),
                        name: n.clone(),
                        dir: *dir,
                        down: id == 0,
                        size: if *dir { 0 } else { (*s).max(0) as u64 },
                    }
                })
                .collect(),
        }
    }
    pub fn show(
        &mut self,
        u: &mut Ui,
        r: Rect,
        id: usize,
        menu: &mut Option<usize>,
        send: &mut Option<Drag>,
    ) {
        if self.loading.as_ref().is_some_and(|t| t.is_finished()) {
            match self
                .loading
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Folder unavailable".into()))
            {
                Ok(rows) => self.rows = rows,
                Err(e) => self.error = e,
            }
        }
        let (x, y, w) = (r.left(), r.top(), r.width());
        let cloud = id == 0;
        let accent = if cloud { LILAC } else { MINT };
        let clear = Color32::TRANSPARENT;
        let mut dest = None;
        u.painter()
            .rect_filled(r, 15., Color32::from_black_alpha(16));
        let badge = rect(x + 16., y + 15., 36., 36.);
        if let Some(tex) = self.portrait.filter(|_| cloud) {
            u.painter()
                .image(tex, badge, rect(0., 0., 1., 1.), Color32::WHITE);
        } else {
            u.painter().rect_filled(
                badge,
                12.,
                if cloud {
                    ACTIVE
                } else {
                    Color32::from_rgb(27, 62, 60)
                },
            );
            glyph(
                u,
                badge.center(),
                if cloud { "\u{e77b}" } else { "\u{e7f4}" },
                21.,
                accent,
            );
        }
        let title = if cloud {
            if !self.drive_title.is_empty() {
                self.drive_title.as_str()
            } else if accounts::is_native(shared::account(&self.path)) {
                "Google Drive"
            } else {
                self.path.split(':').next().unwrap_or("")
            }
        } else {
            "This PC"
        };
        let title = if title.is_empty() {
            "Cloud storage"
        } else {
            title
        };
        let bw = if w > 396. { 119. } else { 34. };
        let head = rect(x + 62., y + 6., w - bw - 86., 53.);
        let a = u
            .allocate_rect(head, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let head_hover = u.ctx().animate_bool_with_time_and_easing(
            a.id.with("hover"),
            a.hovered(),
            0.14,
            ease_out_cubic,
        );
        label(
            u,
            rect(x + 64., y + 10., head.width() - 22., 24.),
            title,
            20.,
            TEXT.lerp_to_gamma(accent, head_hover),
            true,
        );
        glyph(u, pos2(head.right() - 10., y + 23.), "\u{e70d}", 11., MUTED);
        let desc = if cloud && !self.location.is_empty() {
            self.location.clone()
        } else if cloud {
            if self.path.is_empty() {
                "Add an account".into()
            } else {
                self.path.split(':').next().unwrap_or("").to_owned()
            }
        } else {
            format!(
                "Local disk  ·  {}",
                self.path.split('/').next().unwrap_or("")
            )
        };
        label(
            u,
            rect(x + 64., y + 33., head.width(), 19.),
            &desc,
            12.5,
            MUTED,
            false,
        );
        if a.on_hover_text("Change location").clicked() {
            *menu = Some(id)
        }
        let act = if cloud { "Download" } else { "Upload" };
        if action(
            u,
            rect(r.right() - bw - 14., y + 17., bw, 32.),
            if cloud { "\u{e896}" } else { "\u{e898}" },
            if bw < 40. { "" } else { act },
            act,
            if cloud { BG } else { TEXT },
            if cloud {
                TEXT
            } else {
                Color32::from_white_alpha(6)
            },
        ) {
            *send = Some(self.tasks(id))
        }
        rule(u, r, y + 64.);
        if action(
            u,
            rect(x + 8., y + 73., 30., 30.),
            "\u{e72b}",
            "",
            "Back",
            MUTED,
            clear,
        ) {
            if let Some((p, o)) = self.history.pop() {
                self.owner = o;
                self.open(p)
            }
        }
        if action(
            u,
            rect(x + 38., y + 73., 30., 30.),
            "\u{e74a}",
            "",
            "Parent folder",
            MUTED,
            clear,
        ) {
            dest = Some(
                if cloud && self.path.contains(",root_folder_id=") && self.path.ends_with(":/") {
                    shared::shared_root(shared::account(&self.path))
                } else {
                    parent(&self.path)
                },
            )
        }
        if action(
            u,
            rect(r.right() - 74., y + 73., 30., 30.),
            "\u{e72c}",
            "",
            "Refresh",
            MUTED,
            clear,
        ) {
            dest = Some(self.path.clone())
        }
        if action(
            u,
            rect(r.right() - 42., y + 73., 30., 30.),
            "\u{e721}",
            "",
            "Filter files",
            if self.search { accent } else { MUTED },
            clear,
        ) {
            self.search = !self.search;
            self.focus = self.search;
            self.editing = false;
            self.filter.clear();
            self.sel.clear();
        }
        let field = rect(x + 75., y + 73., w - 155., 30.);
        u.painter()
            .rect_filled(field, 13., Color32::from_white_alpha(4));
        let mut line = box_ui(u, field.shrink2(vec2(8., 4.)), ("field", id));
        if self.search {
            let res = line.add(
                TextEdit::singleline(&mut self.filter)
                    .hint_text("Filter this folder")
                    .frame(false)
                    .desired_width(f32::INFINITY),
            );
            if self.focus {
                res.request_focus();
                self.focus = false;
            }
            if res.changed() {
                self.sel.clear();
                self.anchor = None
            }
        } else if !self.editing {
            let mut root = self.path.clone();
            let mut crumbs = Vec::new();
            while !root.is_empty() {
                let previous = parent(&root);
                if previous == root {
                    break;
                }
                let part = root
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_string();
                if !part.is_empty() {
                    crumbs.push((part, root.clone()))
                }
                root = previous;
            }
            let start = if !cloud {
                root.clone()
            } else if shared::is_shared(&root) {
                "Shared with me".to_string()
            } else if root.contains(',') {
                self.location.clone()
            } else {
                "My Drive".to_owned()
            };
            crumbs.push((start, root));
            let end = field.right() - 27.;
            let mut remaining = field.width() - 34.;
            let mut segments = vec![];
            for (i, (name, path)) in crumbs.iter().enumerate() {
                let want = u.fonts(|f| {
                    f.layout_no_wrap(name.to_owned(), face("strong", 13.), TEXT)
                        .size()
                        .x
                }) + 9.;
                if i > 0 && want + 14. > remaining {
                    break;
                }
                let width = want.min(remaining);
                segments.push((name, path, width));
                remaining -= width + 14.;
            }
            let mut left = field.left() + 6.;
            for (j, (name, path, width)) in segments.iter().rev().enumerate() {
                if j > 0 {
                    glyph(u, pos2(left + 6., field.center().y), "\u{e76c}", 9., MUTED);
                    left += 14.;
                }
                let item = rect(left, field.top() + 2., *width, 26.);
                let resp = u
                    .allocate_rect(item, Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let last = j == segments.len() - 1;
                let crumb_hover = u.ctx().animate_bool_with_time_and_easing(
                    resp.id.with("hover"),
                    resp.hovered(),
                    0.12,
                    ease_out_cubic,
                );
                if crumb_hover > 0.01 {
                    u.painter()
                        .rect_filled(item, 4., HOVER.gamma_multiply(crumb_hover));
                }
                label(
                    u,
                    item.shrink2(vec2(3., 0.)),
                    name,
                    13.,
                    if last { TEXT } else { MUTED },
                    true,
                );
                if resp.on_hover_text(name.as_str()).clicked() {
                    if last {
                        self.editing = true;
                        self.focus = true;
                    } else {
                        dest = Some((*path).clone());
                    }
                }
                left += width;
            }
            if action(
                u,
                rect(end, field.top() + 2., 25., 26.),
                "\u{e70f}",
                "",
                "Edit path",
                MUTED,
                clear,
            ) {
                self.editing = true;
                self.focus = true
            }
        } else {
            let res = line.add(
                TextEdit::singleline(&mut self.input)
                    .frame(false)
                    .desired_width(f32::INFINITY),
            );
            if self.focus {
                res.request_focus();
                self.focus = false;
            }
            if res.lost_focus() {
                self.editing = false;
                let mut value = self.input.trim().replace('\\', "/");
                if cloud && value.starts_with('/') && !shared::is_shared(&self.path) {
                    if let Some((root, _)) = self.path.split_once(':') {
                        value = format!("{root}:{value}")
                    }
                }
                if u.input(|i| i.key_pressed(Key::Enter))
                    && (if cloud {
                        !self.path.is_empty()
                            && value
                                .split_once(':')
                                .is_some_and(|(root, _)| self.path.starts_with(&format!("{root}:")))
                    } else {
                        Path::new(&value).is_absolute()
                    })
                {
                    dest = Some(value)
                }
                self.input = shared::display_path(&self.path)
            }
        }
        let bar = rect(x + 1., y + 112., w - 2., 31.);
        u.painter()
            .rect_filled(bar, 0., Color32::from_black_alpha(18));
        let mut order: Option<bool> = None;
        for (sz, caption, left) in [(false, "Name", x + 17.), (true, "Size", r.right() - 102.)] {
            let rr = rect(left, bar.top(), 70., 31.);
            if u.allocate_rect(rr, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                order = Some(sz)
            }
            label(u, rr, caption, 13., MUTED, true);
            if sz == self.sort_size {
                glyph(
                    u,
                    rr.left_center() + vec2(if sz { 36. } else { 48. }, 0.),
                    if self.reverse { "\u{e70d}" } else { "\u{e70e}" },
                    10.,
                    accent,
                )
            }
        }
        if let Some(sz) = order {
            self.reverse = sz == self.sort_size && !self.reverse;
            self.sort_size = sz;
        }
        let which = self.gallery.filter;
        let mut typ = box_ui(
            u,
            rect(x + 90., bar.top() + 3., (w - 210.).min(165.), 28.),
            ("type", id),
        );
        typ.visuals_mut().widgets.inactive.weak_bg_fill = Color32::from_black_alpha(38);
        typ.visuals_mut().widgets.inactive.bg_fill = Color32::from_black_alpha(38);
        typ.spacing_mut().button_padding = vec2(6., 3.);
        ComboBox::from_id_salt(("type-filter", id))
            .width((w - 215.).clamp(76., 145.))
            .selected_text(media::FILTERS[which])
            .show_ui(&mut typ, |u| {
                for (i, t) in media::FILTERS.iter().enumerate() {
                    u.selectable_value(&mut self.gallery.filter, i, *t);
                }
            });
        if which != self.gallery.filter {
            self.sel.clear();
            self.anchor = None
        }
        let body = rect(x + 5., y + 146., w - 10., r.height() - 182.);
        let mut area = box_ui(u, body, ("list", id));
        area.spacing_mut().item_spacing.y = 0.;
        let q = self.filter.to_lowercase();
        let typ = self.gallery.filter;
        let mut indices: Vec<_> = (0..self.rows.len())
            .filter(|i| {
                self.owner.as_ref().is_none_or(|email| {
                    if email == "Owner unavailable" {
                        self.rows[*i].4.is_empty()
                    } else {
                        email == &self.rows[*i].4
                    }
                })
            })
            .filter(|i| {
                typ == 0
                    || if self.rows[*i].0 {
                        typ == 1
                    } else {
                        media::kind(&self.rows[*i].1) == media::FILTERS[typ]
                    }
            })
            .filter(|i| q.is_empty() || self.rows[*i].1.to_lowercase().contains(&q))
            .collect();
        if self.sort_size {
            indices.sort_by_key(|&i| (!self.rows[i].0, self.rows[i].2))
        }
        if self.reverse {
            indices.reverse()
        }
        if self.loading.is_some() {
            area.centered_and_justified(|u| {
                u.spinner();
            });
        } else if !self.error.is_empty() {
            let mut block = box_ui(&mut area, body.shrink(7.), "error");
            ScrollArea::vertical().show(&mut block,|e|{
            e.colored_label(Color32::LIGHT_RED, "Couldn't open this folder");
            if self.error.contains("empty token") || self.error.contains("invalid_grant") {
                e.label("Sign-in incomplete or expired. Sign in again to create a new encrypted connection, or close this tab.");
                if e.button("Sign in again").clicked() {
                    self.gallery.reconnect = true
                }
            } else {
                e.add(Label::new(&self.error).wrap());
            }});
        } else if indices.is_empty() {
            let txt = if self.path.is_empty() {
                "Connect a cloud account"
            } else if q.is_empty() {
                "Empty folder · Drop items here"
            } else {
                "No matching files"
            };
            area.painter().text(
                body.center(),
                Align2::CENTER_CENTER,
                txt,
                FontId::proportional(14.),
                MUTED,
            );
        } else {
            let airy = self.gallery.details || (r.height() > 455. && w > 375.);
            let rh = if airy { 48. } else { 38. };
            ScrollArea::vertical()
                .id_salt((&self.path, id, &self.filter, &self.owner))
                .auto_shrink([false, false])
                .show_rows(&mut area, rh, indices.len(), |u, range| {
                    for k in range {
                        let i = indices[k];
                        let (d, n, s, key, email) = &self.rows[i];
                        let (_, row) = u.allocate_space(vec2(u.available_width(), rh));
                        let a = u.interact(
                            row,
                            u.id().with(("file", id, &self.path, i, n)),
                            Sense::click_and_drag(),
                        );
                        if a.secondary_clicked() {
                            if !self.sel.contains(&i) {
                                self.sel.clear();
                                self.sel.insert(i);
                                self.anchor = Some(i);
                            }
                            self.gallery.picked = true;
                        }
                        let mut chosen = None;
                        a.context_menu(|ui| {
                            chosen = menus::files(ui, &self.tasks(id));
                        });
                        if chosen.is_some() {
                            self.popup = chosen;
                        }
                        let selected = self.sel.contains(&i);
                        let row_hover = u.ctx().animate_bool_with_time_and_easing(
                            a.id.with("hover"),
                            a.hovered() && !selected,
                            0.11,
                            ease_out_cubic,
                        );
                        let row_sel = u.ctx().animate_bool_with_time_and_easing(
                            a.id.with("sel"),
                            selected,
                            0.15,
                            ease_out_cubic,
                        );
                        if row_sel > 0.01 || row_hover > 0.01 {
                            let sel_color = if cloud {
                                ACTIVE
                            } else {
                                Color32::from_rgb(69, 82, 89)
                            };
                            u.painter().rect_filled(
                                row.shrink2(vec2(1., 1.)),
                                5.,
                                HOVER
                                    .gamma_multiply(row_hover)
                                    .lerp_to_gamma(sel_color, row_sel),
                            );
                        }
                        if row_sel > 0.01 {
                            let bar_h = (row.height() - 12.) * row_sel;
                            u.painter().rect_filled(
                                rect(
                                    row.left() + 1.,
                                    row.center().y - bar_h / 2.,
                                    3.,
                                    bar_h,
                                ),
                                2.,
                                accent.gamma_multiply(row_sel),
                            );
                        }
                        let p = row.left_center();
                        if airy {
                            let tile = if *d {
                                if cloud {
                                    Color32::from_rgb(54, 80, 93)
                                } else {
                                    Color32::from_rgb(75, 70, 64)
                                }
                            } else {
                                Color32::from_black_alpha(40)
                            };
                            u.painter()
                                .rect_filled(rect(p.x + 4., p.y - 18., 36., 36.), 8., tile);
                        }
                        if *d || cloud || !self.gallery.thumbnail(u, &self.path, n, row) {
                            file_icon(u, p + vec2(12., 0.), *d, n, cloud)
                        }
                        if airy
                            && (!self.gallery.details
                                || cloud
                                || *d
                                || !matches!(media::kind(n), "Video" | "Image" | "Audio"))
                        {
                            let caption = if *d {
                                "Folder".to_string()
                            } else {
                                match media::kind(n) {
                                    "Video" | "Image" | "Audio" | "Other" => format!(
                                        "{} {}",
                                        n.rsplit_once('.')
                                            .map(|(_, e)| e.to_ascii_uppercase())
                                            .unwrap_or_default(),
                                        if media::kind(n) == "Other" {
                                            "file"
                                        } else {
                                            media::kind(n)
                                        }
                                    ),
                                    "Premiere" => "Premiere Pro project".into(),
                                    "After Effects" => "After Effects project".into(),
                                    k => k.into(),
                                }
                            };
                            label(
                                u,
                                rect(row.left() + 49., row.top() + 24., row.width() - 152., 18.),
                                &caption,
                                12.,
                                MUTED,
                                false,
                            )
                        }
                        if a.clicked() || a.drag_started() {
                            self.gallery.picked = true
                        }
                        if !*d && a.double_clicked() {
                            self.gallery.request = Some(Task {
                                src: key.clone().unwrap_or_else(|| child(&self.path, n)),
                                dst: String::new(),
                                name: n.clone(),
                                dir: false,
                                down: cloud,
                                size: (*s).max(0) as u64,
                            })
                        }

                        label(
                            u,
                            rect(
                                p.x + 49.,
                                row.top() + if airy { 3. } else { 0. },
                                row.width() - 153.,
                                if airy { 22. } else { rh },
                            ),
                            n,
                            14.5,
                            TEXT,
                            false,
                        );
                        let size = if *d || *s < 0 {
                            "—".to_string()
                        } else {
                            bytes(*s as u64)
                        };
                        label(
                            u,
                            rect(r.right() - 102., row.top(), 88., rh),
                            &size,
                            13.,
                            MUTED,
                            false,
                        );
                        if a.double_clicked() && *d {
                            dest = Some(key.clone().unwrap_or_else(|| child(&self.path, n)))
                        }
                        if a.clicked() || a.drag_started() && !self.sel.contains(&i) {
                            let mods = u.input(|i| i.modifiers);
                            if mods.shift && self.anchor.is_some() {
                                let j = indices
                                    .iter()
                                    .position(|&v| Some(v) == self.anchor)
                                    .unwrap_or(k);
                                self.sel = indices[j.min(k)..=j.max(k)].iter().copied().collect()
                            } else if mods.ctrl {
                                if !self.sel.insert(i) {
                                    self.sel.remove(&i);
                                }
                                self.anchor = Some(i)
                            } else {
                                self.sel.clear();
                                self.sel.insert(i);
                                self.anchor = Some(i)
                            }
                        }
                        if a.drag_started() {
                            DragAndDrop::set_payload(u.ctx(), self.tasks(id));
                        }
                        a.on_hover_text(if email.is_empty() {
                            n.clone()
                        } else {
                            format!("{n}\nOwner  {email}")
                        });
                    }
                });
        }
        let drop_ready = self.ready()
            && DragAndDrop::payload::<Drag>(u.ctx()).is_some_and(|d| d.side != id)
            && u.ctx().pointer_hover_pos().is_some_and(|p| r.contains(p));
        let drop_mix = u.ctx().animate_bool_with_time_and_easing(
            u.id().with(("drop-target", id)),
            drop_ready,
            0.14,
            ease_out_cubic,
        );
        if drop_mix > 0.01 {
            u.painter().rect_stroke(
                r,
                12.,
                Stroke::new(2_f32, accent.gamma_multiply(drop_mix)),
                StrokeKind::Inside,
            );
        }
        if drop_ready && u.input(|i| i.pointer.primary_released()) {
            *send = DragAndDrop::take_payload::<Drag>(u.ctx()).map(|p| (*p).clone())
        }
        rule(u, r, r.bottom() - 33.);
        let foot = if self.sel.is_empty() {
            if indices.len() == 1 {
                "1 item".into()
            } else {
                format!("{} items", indices.len())
            }
        } else {
            format!(
                "{} selected   ·   {}",
                self.sel.len(),
                bytes(
                    self.sel
                        .iter()
                        .map(|&i| if self.rows[i].0 {
                            0
                        } else {
                            self.rows[i].2.max(0) as u64
                        })
                        .sum()
                )
            )
        };
        label(
            u,
            rect(x + 17., r.bottom() - 33., w - 132., 32.),
            &foot,
            12.5,
            MUTED,
            false,
        );
        if action(
            u,
            rect(r.right() - 104., r.bottom() - 30., 94., 26.),
            "",
            if self.sel.is_empty() {
                "Select all"
            } else {
                "Clear"
            },
            "Change selection",
            accent,
            clear,
        ) {
            if self.sel.is_empty() {
                self.sel.extend(indices)
            } else {
                self.sel.clear()
            }
        }
        if let Some(cmd) = self.popup.take() {
            use menus::FileAction::*;
            let d = self.tasks(id);
            if let Some(first) = d.items.first() {
                match cmd {
                    Open if first.dir => dest = Some(first.src.clone()),
                    Open => self.gallery.request = Some(first.clone()),
                    Send => *send = Some(d),
                    Names | Paths => u.ctx().copy_text(
                        d.items
                            .iter()
                            .map(|t| {
                                if cmd == Names {
                                    t.name.as_str()
                                } else {
                                    t.src.as_str()
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("\r\n"),
                    ),
                    Refresh => dest = Some(self.path.clone()),
                    _ => self.popup = Some(cmd),
                }
            }
        }
        if let Some(p) = dest {
            self.go(p)
        }
    }
}

#[cfg(test)]
mod owner_tests {
    use super::*;
    #[test]
    fn owner_switch_resets_selection_and_limits_rows() {
        let rows: Vec<Item> = vec![
            (true, "First".into(), 0, None, "one@example.org".into()),
            (false, "Second".into(), 5, None, "two@example.org".into()),
            (false, "Unknown".into(), 5, None, String::new()),
        ];
        let mut pane = Pane::default();
        let path = shared::shared_root("RZEDrive");
        for (owner, expected) in [
            ("one@example.org", "First"),
            ("two@example.org", "Second"),
            ("Owner unavailable", "Unknown"),
        ] {
            pane.select_owner(path.clone(), Some(owner.into()), rows.clone());
            assert!(pane.sel.is_empty());
            let ctx = Context::default();
            let mut fonts = FontDefinitions::default();
            for family in ["strong", "symbols"] {
                fonts.families.insert(
                    FontFamily::Name(family.into()),
                    fonts.families[&FontFamily::Proportional].clone(),
                );
            }
            ctx.set_fonts(fonts);
            let _ = ctx.run(RawInput::default(), |c| {
                CentralPanel::default().show(c, |u| {
                    pane.show(u, rect(10., 10., 550., 500.), 0, &mut None, &mut None);
                });
            });
            let visible = ctx.run(RawInput::default(), |c| {
                CentralPanel::default().show(c, |u| {
                    pane.show(u, rect(10., 10., 550., 500.), 0, &mut None, &mut None);
                });
            });
            let labels: Vec<_> = visible
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some(t.galley.text()),
                    _ => None,
                })
                .collect();
            assert!(labels.contains(&expected) && labels.contains(&"1 item"));
            pane.sel.insert(0);
        }
    }
}

#[cfg(test)]
mod popup_tests {
    use super::*;
    fn harness() -> Context {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        for name in ["strong", "symbols"] {
            fonts.families.insert(
                FontFamily::Name(name.into()),
                fonts.families[&FontFamily::Proportional].clone(),
            );
        }
        ctx.set_fonts(fonts);
        ctx
    }
    fn click(
        ctx: &Context,
        button: PointerButton,
        pos: Pos2,
        mut render: impl FnMut(&mut Ui),
    ) -> FullOutput {
        let mut frame = |state: Option<bool>| {
            let mut input = RawInput {
                screen_rect: Some(rect(0., 0., 1050., 700.)),
                ..Default::default()
            };
            if let Some(pressed) = state {
                input.events = vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ];
            }
            ctx.run(input, |c| {
                CentralPanel::default().show(c, |u| render(u));
            })
        };
        frame(None);
        frame(Some(true));
        frame(Some(false));
        frame(None);
        frame(None)
    }
    fn button(out: &FullOutput, name: &str) -> Pos2 {
        let text: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| {
                if let Shape::Text(t) = &s.shape {
                    Some((t.galley.text(), t.pos))
                } else {
                    None
                }
            })
            .collect();
        text.iter()
            .find(|t| t.0 == name)
            .unwrap_or_else(|| panic!("{name} absent in {text:?}"))
            .1
            + vec2(12., 7.)
    }
    #[test]
    fn right_click_keeps_selected_files_and_targets_unselected_row() {
        let ctx = harness();
        let mut pane = Pane::default();
        pane.path = "Sample:/".into();
        pane.rows = vec![
            (true, "Footage".into(), 0, None, String::new()),
            (false, "One.txt".into(), 1, None, String::new()),
            (false, "Two.txt".into(), 2, None, String::new()),
        ];
        pane.sel.extend([1, 2]);
        let mut send = None;
        let mut render =
            |u: &mut Ui| pane.show(u, rect(10., 10., 550., 500.), 0, &mut None, &mut send);
        let menu = click(
            &ctx,
            PointerButton::Secondary,
            pos2(100., 228.),
            &mut render,
        );
        button(&menu, "2 selected");
        click(
            &ctx,
            PointerButton::Primary,
            button(&menu, "Download to PC"),
            &mut render,
        );
        let menu = click(
            &ctx,
            PointerButton::Secondary,
            pos2(100., 177.),
            &mut render,
        );
        button(&menu, "Bookmark folder");
        assert_eq!(send.unwrap().items.len(), 2);
        assert_eq!(pane.tasks(0).items[0].name, "Footage");
        assert_eq!(pane.sel.len(), 1);
    }
    #[test]
    fn right_click_pauses_resumes_and_cancels() {
        let ctx = harness();
        let mut app = App::default();
        let mut job = Job::new(Task {
            src: "Sample:/clip.mp4".into(),
            dst: "C:/Example/clip.mp4".into(),
            name: "clip.mp4".into(),
            dir: false,
            down: true,
            size: 23,
        });
        job.worker = Some(spawn(|| Ok(())));
        let meter = job.m.clone();
        app.jobs.push(job);
        let mut render = |u: &mut Ui| app.transfers(u, rect(10., 10., 850., 320.));
        for (name, paused) in [
            ("Pause download", true),
            ("Resume download", false),
            ("Cancel transfer", false),
        ] {
            let menu = click(&ctx, PointerButton::Secondary, pos2(125., 84.), &mut render);
            click(
                &ctx,
                PointerButton::Primary,
                button(&menu, name),
                &mut render,
            );
            assert_eq!(meter.pause.load(Relaxed), paused);
        }
        assert!(meter.cancel.load(Relaxed));
    }
    #[test]
    fn smooth_target_animates_without_deadlock() {
        let ctx = harness();
        let id = Id::new("test-smooth");
        let mut out = 0.;
        let _ = ctx.run(RawInput { time: Some(0.0), ..Default::default() }, |c| {
            out = smooth_target(c, id, 100., 0.2);
        });
        assert!((out - 100.).abs() < 0.01);
        let _ = ctx.run(RawInput { time: Some(0.1), ..Default::default() }, |c| {
            out = smooth_target(c, id, 0., 0.2);
        });
        assert!((out - 100.).abs() < 0.01);
        let _ = ctx.run(RawInput { time: Some(0.2), ..Default::default() }, |c| {
            out = smooth_target(c, id, 0., 0.2);
        });
        assert!(out > 0. && out < 100.);
        let _ = ctx.run(RawInput { time: Some(0.4), ..Default::default() }, |c| {
            out = smooth_target(c, id, 0., 0.2);
        });
        assert!((out - 0.).abs() < 0.01);
    }
}
