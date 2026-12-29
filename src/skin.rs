use super::*;
use std::time::{Duration, Instant};
impl App {
    pub fn color(&self, n: &str) -> Color32 {
        let palette = [
            Color32::from_rgb(120, 216, 240),
            Color32::from_rgb(201, 173, 249),
            Color32::from_rgb(250, 178, 143),
            Color32::from_rgb(156, 219, 183),
        ];
        let which = self.st.tint.get(n).copied().unwrap_or(0);
        let idx = if which == 0 {
            if n.starts_with("RZE") {
                0
            } else {
                1 + n.bytes().map(|b| b as usize).sum::<usize>() % 3
            }
        } else {
            which - 1
        };
        palette[idx % 4]
    }
    pub fn backdrop(&mut self, u: &Ui, r: Rect) {
        let dest = self.color(shared::account(&self.panes[0].path));
        let old = self.st.shade.unwrap_or(dest);
        let mut a = old.lerp_to_gamma(dest, 0.16);
        if a == old {
            a = dest
        }
        if a != dest {
            u.ctx().request_repaint()
        }
        self.st.shade = Some(a);
        let mut m = Mesh::default();
        for (pt, base, t) in [
            (r.left_top(), [14, 20, 24], 0.25),
            (r.right_top(), [61, 62, 66], 0.15),
            (r.right_bottom(), [29, 31, 34], 0.025),
            (r.left_bottom(), [10, 16, 19], 0.065),
        ] {
            m.colored_vertex(
                pt,
                Color32::from_rgb(base[0], base[1], base[2]).lerp_to_gamma(a, t),
            )
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        u.painter().add(Shape::mesh(m));
    }
    pub fn header(&mut self, u: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.center().y;
        let w = r.width();
        let clear = Color32::TRANSPARENT;
        let shares_open = if w >= 944. {
            !self.shares.hidden && !self.shares.account.is_empty()
        } else {
            self.shares.popup
        };
        if action_state(
            u,
            rect(x, y - 16., 32., 32.),
            "\u{e700}",
            "",
            "Shared locations",
            TEXT,
            clear,
            shares_open,
            MINT,
        ) {
            if w >= 944. {
                self.shares.hidden = !self.shares.hidden;
                self.st.auto = false
            } else {
                self.shares.popup = !self.shares.popup
            }
        }
        if let Some(logo) = &self.logo {
            u.painter().image(
                logo.id(),
                rect(x + 43., y - 17., 34., 34.),
                rect(0., 0., 1., 1.),
                Color32::WHITE,
            );
        }
        label(
            u,
            rect(x + 84., y - 16., 144., 22.),
            if w < 855. { "Omni" } else { "Omni Explorer" },
            18.5,
            TEXT,
            true,
        );
        label(u, rect(x + 85., y + 5., 140., 14.), "v0.9.5", 10.5, MUTED, false);
        let start = x + if w < 855. { 150. } else { 232. };
        let edge = r.right() - if w < 850. { 169. } else { 245. };
        let gift = if w >= 1080. { 142. } else { 34. };
        menus::support(u, rect(edge - gift - 9., y - 17., gift, 34.));
        let search = rect(
            start + 9.,
            y - 19.,
            (edge - start - gift - 78.).min(520.),
            38.,
        );
        if action(
            u, rect(search.right() + 7., y - 19., 38., 38.),
            "\u{e77f}", "", "Paste a public Google Drive link and download to Downloads",
            MINT, Color32::from_white_alpha(12),
        ) {
            self.paste_download();
        }
        if action_state(
            u,
            search,
            "\u{e721}",
            if search.width() > 246. {
                "Search drives and PC folder"
            } else {
                "Search"
            },
            "Search Google Drives and the current PC folder",
            TEXT,
            Color32::from_white_alpha(6),
            self.st.find,
            MINT,
        ) {
            self.st.find = true
        }
        if action_state(
            u,
            rect(edge, y - 17., 34., 34.),
            "\u{e756}",
            "",
            "Commands   ·   Ctrl + K",
            TEXT,
            clear,
            self.st.palette,
            MINT,
        ) {
            self.st.palette = true
        }
        if action_state(
            u,
            rect(edge + 39., y - 17., 34., 34.),
            "\u{e740}",
            "",
            "Focus mode   ·   F11",
            TEXT,
            clear,
            self.st.focus,
            MINT,
        ) {
            self.st.focus = true
        }
        if action_state(
            u,
            rect(edge + 78., y - 17., 34., 34.),
            "\u{e713}",
            "",
            "Settings",
            TEXT,
            clear,
            self.st.tool,
            MINT,
        ) {
            self.st.tool = true
        }
        let bw = r.right() - edge - 119.;
        if action_state(
            u,
            rect(edge + 119., y - 17., bw, 34.),
            "\u{e77b}",
            if bw > 90. { "Accounts" } else { "" },
            "Manage accounts",
            TEXT,
            Color32::from_white_alpha(5),
            self.picker || self.setup || self.config.is_some(),
            MINT,
        ) {
            self.picker = true
        }
    }
    pub fn player(&mut self, u: &mut Ui, r: Rect) {
        let y = r.center().y;
        let center = r.center().x;
        let w = r.width();
        if self.checked.is_none_or(|t| t.elapsed().as_secs() > 5) {
            self.network = Self::adapter();
            self.checked = Some(Instant::now())
        }
        u.ctx().request_repaint_after(Duration::from_secs(2));
        let a = self.color(shared::account(&self.panes[0].path));
        u.painter().rect_filled(r, 0., BG);
        let mut name = "Transfers".to_string();
        let mut detail = if self.jobs.is_empty() {
            "Drag files between panes to copy".into()
        } else {
            format!(
                "{} {}   ·   Open history",
                self.jobs.len(),
                if self.jobs.len() == 1 {
                    "entry"
                } else {
                    "entries"
                }
            )
        };
        let mut ico = "\u{e70e}";
        let mut frac = 0.;
        let mut pause = None;
        let mut playing = None;
        if let Some((i, j)) = self
            .jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| j.active())
            .min_by_key(|(_, j)| !j.task.down || j.m.sending.load(Relaxed))
        {
            playing = Some(i);
            let paused = j.m.pause.load(Relaxed);
            let done = j.m.done.load(Relaxed);
            let total = j.m.total.load(Relaxed);
            frac = (done as f32 / total.max(1) as f32).min(1.);
            name = j.task.name.clone();
            let status = if paused {
                "Paused"
            } else if j.m.sending.load(Relaxed) {
                "Drive copy · sending"
            } else if j.m.relay.load(Relaxed) {
                "Drive copy · staging"
            } else if j.task.down {
                "Downloading"
            } else {
                "Uploading"
            };
            let eta = if j.speed > 0. && !paused {
                let n = (total.saturating_sub(done) as f64 / j.speed) as u64;
                format!("   ·   {}:{:02} left", n / 60, n % 60)
            } else {
                String::new()
            };
            detail = format!("{status}   ·   {:.0}%{eta}", frac * 100.);
            if j.task.down && !j.m.sending.load(Relaxed) {
                pause = Some((i, paused));
                ico = if paused { "\u{e768}" } else { "\u{e769}" }
            }
        }
        if !self.msg.is_empty() && !self.jobs.iter().any(Job::active) {
            detail = self.msg.clone()
        }
        if self.st.focus
            && action(
                u,
                rect(7., y - 18., 37., 36.),
                "\u{e73f}",
                "",
                "Exit focus mode",
                TEXT,
                HOVER,
            )
        {
            self.st.focus = false
        }
        let left = if self.st.focus { 53. } else { 21. };
        let lr = rect(left, y - 26., center - left - 33., 52.);
        let bar = u
            .allocate_rect(lr, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let lr_hover = u.ctx().animate_bool_with_time_and_easing(
            bar.id.with("hover"),
            bar.hovered(),
            0.14,
            ease_out_cubic,
        );
        if lr_hover > 0.01 {
            u.painter().rect_filled(
                lr.shrink2(vec2(0., 3.)),
                12.,
                HOVER.gamma_multiply(0.55 * lr_hover),
            );
        }
        if let Some(i) = playing {
            if let Some(choice) = self.jobs[i].menu(&bar) {
                self.apply_job(u.ctx(), i, choice);
            }
        }
        if bar.on_hover_text(&detail).clicked() {
            self.expanded = !self.expanded;
            if self.jobs.is_empty() {
                self.msg = "Queue is empty · Drag files between panes to copy".into();
                self.expanded = false
            }
        }
        glyph(u, pos2(left + 15., y), "\u{e8ab}", 22., a);
        label(
            u,
            rect(left + 43., y - 24., lr.width() - 46., 25.),
            &name,
            15.,
            TEXT,
            true,
        );
        label(
            u,
            rect(left + 43., y, lr.width() - 46., 22.),
            &detail,
            12.5,
            MUTED,
            false,
        );
        let center_rect = rect(center - 21., y - 21., 42., 42.);
        let center_resp = u
            .allocate_rect(center_rect, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let ch_hover = u.ctx().animate_bool_with_time_and_easing(
            center_resp.id.with("hover"),
            center_resp.hovered(),
            0.14,
            ease_out_cubic,
        );
        let ch_press = u.ctx().animate_bool_with_time_and_easing(
            center_resp.id.with("press"),
            center_resp.is_pointer_button_down_on(),
            0.08,
            ease_out_cubic,
        );
        let queue_open = self.expanded && !self.jobs.is_empty();
        let ch_open = u.ctx().animate_bool_with_time_and_easing(
            center_resp.id.with("open"),
            queue_open,
            0.22,
            ease_out_cubic,
        );
        let ch_queue_mode = u.ctx().animate_bool_with_time_and_easing(
            center_resp.id.with("queue-mode"),
            pause.is_none(),
            0.16,
            ease_out_cubic,
        );
        let is_paused = pause.is_some_and(|(_, p)| p);
        let ch_paused = u.ctx().animate_bool_with_time_and_easing(
            center_resp.id.with("paused"),
            is_paused,
            0.16,
            ease_out_cubic,
        );
        let mid = center_rect.center();
        let ring_r = 21. + 3.5 * ch_hover - 1.2 * ch_press;
        let ring_alpha = (0.30 * ch_hover + 0.18 * ch_open * ch_queue_mode).clamp(0., 0.45);
        if ring_alpha > 0.01 {
            u.painter().circle_stroke(
                mid,
                ring_r,
                Stroke::new(1.5_f32, a.gamma_multiply(ring_alpha)),
            );
        }
        let disc_fill = TEXT
            .lerp_to_gamma(Color32::WHITE, ch_hover * 0.85)
            .lerp_to_gamma(a, 0.22 * ch_open * ch_queue_mode);
        u.painter()
            .circle_filled(mid, 21. - 1.4 * ch_press, disc_fill);
        if ch_queue_mode > 0.02 {
            // Rotating chevron smoothly flips from up (collapsed) to down (expanded).
            let angle = std::f32::consts::PI * ch_open;
            let (sin, cos) = angle.sin_cos();
            let rot = |dx: f32, dy: f32| mid + vec2(dx * cos - dy * sin, dx * sin + dy * cos);
            let stroke = Stroke::new(2.0_f32, BG.gamma_multiply(ch_queue_mode));
            let pts = vec![rot(-6., 2.5), rot(0., -3.5), rot(6., 2.5)];
            u.painter().add(Shape::line(pts, stroke));
        }
        if ch_queue_mode < 0.98 {
            let play_mode = 1. - ch_queue_mode;
            if ch_paused > 0.02 {
                glyph(u, mid, "\u{e768}", 15., BG.gamma_multiply(play_mode * ch_paused));
            }
            if ch_paused < 0.98 {
                glyph(
                    u,
                    mid,
                    "\u{e769}",
                    15.,
                    BG.gamma_multiply(play_mode * (1. - ch_paused)),
                );
            }
        }
        let _ = ico;
        if center_resp
            .on_hover_text(if pause.is_some() {
                "Pause or resume download"
            } else if queue_open {
                "Hide transfer queue"
            } else {
                "Show transfer queue"
            })
            .clicked()
        {
            if let Some((idx, p)) = pause {
                self.jobs[idx].m.pause.store(!p, Relaxed)
            } else {
                self.expanded = !self.expanded;
                if self.jobs.is_empty() {
                    self.msg = "Queue is empty · Drag files between panes to copy".into();
                    self.expanded = false
                }
            }
        }
        let sample = self.last.is_none_or(|t| t.elapsed().as_millis() >= 550);
        if sample {
            self.last = Some(Instant::now())
        }
        let slot = if w > 950. { 162. } else { 108. };
        let end = r.right() - 58.;
        if w > 1060. {
            label(
                u,
                rect(center + 48., y - 12., end - 2. * slot - center - 57., 24.),
                &self.network,
                12.,
                MUTED,
                false,
            )
        }
        for i in 0..2 {
            let rate = self
                .jobs
                .iter()
                .filter(|j| (j.task.down && !j.m.sending.load(Relaxed)) == (i == 0))
                .map(|j| j.speed)
                .sum();
            let x = end - (2 - i) as f32 * slot;
            let history = &mut self.history[i];
            if sample {
                if history.len() >= 32 {
                    history.pop_front();
                }
                history.push_back(rate)
            }
            let tint = if i == 0 { a } else { TEXT };
            glyph(
                u,
                pos2(x + 9., y),
                if i == 0 { "\u{e896}" } else { "\u{e898}" },
                14.,
                tint,
            );
            label(
                u,
                rect(x + 21., y - 14., 88., 28.),
                &speed(rate),
                13.,
                TEXT,
                true,
            );
            if slot > 120. && history.len() > 1 {
                let peak = history.iter().copied().fold(1f64, f64::max);
                let points = history
                    .iter()
                    .rev()
                    .enumerate()
                    .map(|(k, v)| {
                        pos2(x + 150. - k as f32 * 1.5, y + 10. - (v / peak) as f32 * 23.)
                    })
                    .collect();
                u.painter()
                    .add(Shape::line(points, Stroke::new(1.4_f32, tint)));
            }
        }
        if action_state(
            u,
            rect(end + 8., y - 17., 36., 34.),
            "\u{e8fd}",
            "",
            "Queue and history",
            TEXT,
            HOVER,
            queue_open,
            a,
        ) {
            self.expanded = !self.expanded;
            if self.jobs.is_empty() {
                self.msg = "Queue is empty · Drag files between panes to copy".into();
                self.expanded = false
            }
        }
        let shown_frac = if frac <= 0. {
            0.
        } else {
            smooth_target(u.ctx(), Id::new("player-progress"), frac, 0.18)
        };
        u.painter().rect_filled(rect(0., r.top(), w, 3.), 0., LINE);
        if shown_frac > 0.001 {
            u.painter()
                .rect_filled(rect(0., r.top(), w * shown_frac, 3.), 0., a);
        }
    }
}
