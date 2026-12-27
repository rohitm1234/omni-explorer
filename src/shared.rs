use super::*;
pub fn owner(f: &serde_json::Value) -> String {
    f["Metadata"]["owner"]
        .as_str()
        .map(str::trim)
        .filter(|s| s.contains('@'))
        .unwrap_or("")
        .to_lowercase()
}
fn friendly(email: &str) -> &str {
    if email.is_empty() {
        "Owner unavailable"
    } else {
        email
    }
}
pub fn account(path: &str) -> &str {
    path.split([',', ':']).next().unwrap_or("")
}
pub fn shared_root(a: &str) -> String {
    format!("{a},shared_with_me=true:/")
}
pub fn is_shared(p: &str) -> bool {
    p.ends_with(",shared_with_me=true:/")
}
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
pub fn folder(p: &str, f: &serde_json::Value) -> Option<String> {
    if !is_shared(p) || f["IsDir"] != true {
        return None;
    }
    let id = f["ID"].as_str()?;
    valid_id(id).then(|| format!("{},root_folder_id={id}:/", account(p)))
}
pub fn display_path(p: &str) -> String {
    if let Some((root, tail)) = p.split_once(':') {
        if root.contains(',') {
            return tail.to_string();
        }
    }
    p.to_string()
}
#[derive(Default)]
struct Index {
    owners: std::collections::BTreeMap<String, usize>,
    rows: Vec<Item>,
    places: Vec<(String, String, bool)>,
    errors: Vec<String>,
    count: usize,
}
fn discover(a: &str) -> Index {
    let mut idx = Index::default();
    match list(&shared_root(a)) {
        Ok(rows) => {
            idx.count = rows.len();
            idx.rows = rows.clone();
            for (dir, name, _, key, email) in rows {
                *idx.owners.entry(email).or_default() += 1;
                if dir {
                    if let Some(key) = key {
                        idx.places.push((name, key, false))
                    }
                }
            }
        }
        Err(_) => idx.errors.push("Could not load shared folders.".into()),
    }
    let drives = run(&["backend", "drives", &format!("{a}:")]).and_then(|s| {
        serde_json::from_str::<Vec<serde_json::Value>>(&s).map_err(|e| e.to_string())
    });
    match drives {
        Ok(drives) => {
            for d in drives {
                if let (Some(name), Some(id)) = (d["name"].as_str(), d["id"].as_str()) {
                    if valid_id(id) {
                        idx.places.push((
                            name.into(),
                            format!("{a},team_drive={id},root_folder_id=:/"),
                            true,
                        ))
                    }
                }
            }
        }
        Err(_) => idx.errors.push("Could not load Shared drives.".into()),
    }
    idx.places
        .sort_by_key(|(name, key, team)| (!team, name.to_lowercase(), key.clone()));
    let mut counts = std::collections::HashMap::new();
    for (name, _, team) in &mut idx.places {
        let n = counts.entry((name.to_lowercase(), *team)).or_insert(0);
        *n += 1;
        if *n > 1 {
            name.push_str(&format!("  ({n})"))
        }
    }
    idx
}
#[derive(Default)]
pub struct Shared {
    pub account: String,
    pub hidden: bool,
    pub popup: bool,
    query: String,
    folders: bool,
    idx: Index,
    job: Option<JoinHandle<Index>>,
}
impl Shared {
    pub fn sync(&mut self, c: &Context, a: &str, reload: bool) {
        if a != self.account || reload {
            if a != self.account {
                self.query.clear();
                self.idx = Index::default();
                self.popup = false;
            }
            self.account = a.to_owned();
            let acc = self.account.clone();
            self.job = if acc.is_empty() {
                None
            } else {
                Some(spawn(move || discover(&acc)))
            };
        }
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            self.idx = self.job.take().unwrap().join().unwrap_or_default();
        }
        if self.job.is_some() {
            c.request_repaint_after(std::time::Duration::from_millis(140))
        }
    }
    pub fn title(&self, p: &str) -> String {
        if self.account.is_empty() {
            return String::new();
        }
        if is_shared(p) {
            return "Shared with me".into();
        }
        if let Some((name, _, _)) = self
            .idx
            .places
            .iter()
            .find(|(_, key, _)| p.starts_with(key))
        {
            return name.clone();
        }
        if p.split(':').next().unwrap_or("").contains(',') {
            "Shared folder".into()
        } else {
            format!("My Drive  ·  {}", self.account)
        }
    }
    pub fn navigate(&self, pane: &mut Pane, key: String) {
        if let Some(email) = key.strip_prefix("owner:") {
            pane.select_owner(
                shared_root(&self.account),
                Some(friendly(email).into()),
                self.idx.rows.clone(),
            );
        } else if is_shared(&key) && !self.idx.rows.is_empty() {
            pane.select_owner(key, None, self.idx.rows.clone());
        } else {
            pane.go(key)
        }
    }
    pub fn show(
        &mut self,
        u: &mut Ui,
        r: Rect,
        current: &str,
        owner: &Option<String>,
    ) -> Option<String> {
        let (x, y, w) = (r.left(), r.top(), r.width());
        card(u, r);
        label(
            u,
            rect(x + 15., y + 6., w - 62., 34.),
            "Google Drive",
            16.,
            TEXT,
            true,
        );
        if action(
            u,
            rect(r.right() - 38., y + 7., 29., 29.),
            "\u{e72c}",
            "",
            "Refresh shared locations",
            MUTED,
            Color32::TRANSPARENT,
        ) {
            let acc = self.account.clone();
            self.sync(u.ctx(), &acc, true)
        }
        let mut choice = None;
        for (i, (name, key, ico)) in [
            ("My Drive", format!("{}:/", self.account), "\u{e753}"),
            ("Shared with me", shared_root(&self.account), "\u{e716}"),
        ]
        .iter()
        .enumerate()
        {
            let row = rect(x + 7., y + 45. + i as f32 * 34., w - 14., 32.);
            let on = current.starts_with(key) && owner.is_none();
            if action(
                u,
                row,
                ico,
                name,
                name,
                if on { LILAC } else { TEXT },
                if on { ACTIVE } else { Color32::TRANSPARENT },
            ) {
                choice = Some(key.clone())
            }
            if i == 1 && self.idx.count > 0 && w > 202. {
                label(
                    u,
                    rect(row.right() - 36., row.top(), 36., 32.),
                    &self.idx.count.to_string(),
                    12.,
                    MUTED,
                    false,
                );
            }
        }
        let tw = (w - 24.) / 2.;
        let tab_pill = smooth_target(
            u.ctx(),
            u.id().with("shared-tab-pill"),
            if self.folders { 1. } else { 0. },
            0.18,
        );
        u.painter().rect_filled(
            rect(x + 10., y + 118., w - 20., 29.),
            20.,
            HOVER.gamma_multiply(0.7),
        );
        u.painter().rect_filled(
            rect(x + 10. + (tw + 4.) * tab_pill, y + 118., tw, 29.),
            20.,
            ACTIVE,
        );
        for (k, caption, icon) in [(false, "Owners", "\u{e77b}"), (true, "Folders", "\u{e8b7}")] {
            let active = self.folders == k;
            let tr = rect(x + 10. + if k { tw + 4. } else { 0. }, y + 118., tw, 29.);
            let resp = u
                .allocate_rect(tr, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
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
                u.painter().rect_filled(tr, 20., HOVER.gamma_multiply(hover));
            }
            let fg = MUTED.lerp_to_gamma(LILAC, on);
            glyph(u, tr.left_center() + vec2(17., 0.), icon, 14., fg);
            label(
                u,
                rect(tr.left() + 32., tr.top(), tr.width() - 36., tr.height()),
                caption,
                13.5,
                fg,
                true,
            );
            if resp.on_hover_text(caption).clicked() {
                self.folders = k;
                self.query.clear()
            }
        }
        let field = rect(x + 10., y + 155., w - 20., 31.);
        u.painter().rect_filled(field, 6., BG);
        glyph(
            u,
            field.left_center() + vec2(15., 0.),
            "\u{e721}",
            13.,
            MUTED,
        );
        let mut line = box_ui(
            u,
            rect(
                field.left() + 29.,
                field.top() + 5.,
                field.width() - 34.,
                22.,
            ),
            "query",
        );
        line.add(
            TextEdit::singleline(&mut self.query)
                .hint_text(if self.folders {
                    "Find a folder"
                } else {
                    "Find owner by email"
                })
                .frame(false)
                .desired_width(f32::INFINITY),
        );
        let q = self.query.to_lowercase();
        let mut body = box_ui(
            u,
            rect(x + 7., y + 192., w - 14., r.height() - 200.),
            "places",
        );
        let tab_fade = open_progress(u.ctx(), body.id().with(("tab", self.folders)), 0.16);
        body.multiply_opacity(tab_fade.max(0.01));
        body.spacing_mut().item_spacing.y = 2.;
        let mut selected = None;
        ScrollArea::vertical()
            .id_salt((&self.account, &q, self.folders))
            .auto_shrink([false, false])
            .show(&mut body, |u| {
                if self.job.is_some() {
                    u.horizontal(|u| {
                        u.spinner();
                        u.label("Finding shared items");
                    });
                }
                for e in &self.idx.errors {
                    u.colored_label(Color32::LIGHT_RED, e);
                }
                if !self.folders {
                    let mut owners = self
                        .idx
                        .owners
                        .iter()
                        .filter(|(email, _)| friendly(email).to_lowercase().contains(&q))
                        .collect::<Vec<_>>();
                    if owners.first().is_some_and(|(email, _)| email.is_empty()) {
                        owners.rotate_left(1)
                    }
                    let (head, _) =
                        u.allocate_exact_size(vec2(u.available_width(), 25.), Sense::hover());
                    label(
                        u,
                        head.shrink2(vec2(8., 0.)),
                        &format!(
                            "Owners   {}",
                            owners.iter().filter(|(email, _)| !email.is_empty()).count()
                        ),
                        12.5,
                        MUTED,
                        true,
                    );
                    if owners.is_empty() && self.job.is_none() {
                        u.label("No matching owners");
                    }
                    for (email, count) in owners {
                        let text = friendly(email);
                        let (rr, a) =
                            u.allocate_exact_size(vec2(u.available_width(), 35.), Sense::click());
                        if !u.is_rect_visible(rr) {
                            continue;
                        }
                        let active = owner.as_deref() == Some(text);
                        let hover = u.ctx().animate_bool_with_time_and_easing(
                            a.id.with("hover"),
                            a.hovered() && !active,
                            0.12,
                            ease_out_cubic,
                        );
                        let on = u.ctx().animate_bool_with_time_and_easing(
                            a.id.with("on"),
                            active,
                            0.16,
                            ease_out_cubic,
                        );
                        if on > 0.01 || hover > 0.01 {
                            let fill = HOVER
                                .gamma_multiply(hover)
                                .lerp_to_gamma(ACTIVE, on);
                            u.painter().rect_filled(rr, 6., fill);
                        }
                        let center = rr.left_center() + vec2(17., 0.);
                        let tone = match text.bytes().fold(0u32, |n, v| n + v as u32) % 4 {
                            0 => MINT,
                            1 => LILAC,
                            2 => Color32::from_rgb(137, 198, 255),
                            _ => Color32::from_rgb(253, 188, 125),
                        };
                        u.painter()
                            .circle_filled(center, 12., tone.gamma_multiply(0.19));
                        let initial = if email.is_empty() {
                            "?".into()
                        } else {
                            text.chars()
                                .next()
                                .unwrap_or('?')
                                .to_uppercase()
                                .to_string()
                        };
                        u.painter().text(
                            center,
                            Align2::CENTER_CENTER,
                            initial,
                            face("strong", 12.),
                            tone,
                        );
                        label(
                            u,
                            rect(rr.left() + 36., rr.top(), rr.width() - 68., rr.height()),
                            text,
                            13.,
                            if active { LILAC } else { TEXT },
                            false,
                        );
                        u.painter().text(
                            rr.right_center() - vec2(9., 0.),
                            Align2::RIGHT_CENTER,
                            count.to_string(),
                            FontId::proportional(12.),
                            MUTED,
                        );
                        if a.on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(format!("{text}\n{count} shared items"))
                            .clicked()
                        {
                            selected = Some(format!("owner:{email}"));
                        }
                    }
                    return;
                }
                for team in [true, false] {
                    let entries = self
                        .idx
                        .places
                        .iter()
                        .filter(|(name, _, drive)| {
                            *drive == team && name.to_lowercase().contains(&q)
                        })
                        .collect::<Vec<_>>();
                    if entries.is_empty() && team {
                        continue;
                    }
                    let (header, _) =
                        u.allocate_exact_size(vec2(u.available_width(), 28.), Sense::hover());
                    let caption = if team {
                        "Shared drives"
                    } else {
                        "Shared folders"
                    };
                    label(
                        u,
                        header.shrink2(vec2(8., 0.)),
                        &format!("{caption}   {}", entries.len()),
                        12.5,
                        MUTED,
                        true,
                    );
                    u.spacing_mut().item_spacing.y = 0.;
                    u.allocate_space(vec2(1., 2.));
                    for (name, key, _) in entries {
                        let (rr, a) =
                            u.allocate_exact_size(vec2(u.available_width(), 31.), Sense::click());
                        let on = current.starts_with(key);
                        let hover = u.ctx().animate_bool_with_time_and_easing(
                            a.id.with("hover"),
                            a.hovered() && !on,
                            0.12,
                            ease_out_cubic,
                        );
                        let active_mix = u.ctx().animate_bool_with_time_and_easing(
                            a.id.with("on"),
                            on,
                            0.16,
                            ease_out_cubic,
                        );
                        if active_mix > 0.01 || hover > 0.01 {
                            let fill = HOVER
                                .gamma_multiply(hover)
                                .lerp_to_gamma(ACTIVE, active_mix);
                            u.painter().rect_filled(rr, 5., fill);
                        }
                        glyph(
                            u,
                            rr.left_center() + vec2(16., 0.),
                            if team { "\u{e753}" } else { "\u{e8b7}" },
                            15.,
                            if team { MINT } else { LILAC },
                        );
                        label(
                            u,
                            rect(rr.left() + 31., rr.top(), rr.width() - 36., rr.height()),
                            name,
                            13.5,
                            if on { LILAC } else { TEXT },
                            false,
                        );
                        if a.on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(name)
                            .clicked()
                        {
                            selected = Some(key.clone());
                        }
                    }
                }
            });
        selected.or(choice)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owner_index() {
        let v = serde_json::json!({"Metadata":{"owner":" Person@Example.com "}});
        assert_eq!(owner(&v), "person@example.com");
        assert_eq!(
            friendly(&owner(&serde_json::json!({}))),
            "Owner unavailable"
        );
    }
    #[test]
    fn distinct_roots() {
        let a = shared_root("RZEDrive");
        let f = |id: &str| folder(&a, &serde_json::json!({"ID":id,"IsDir":true,"Name":"Same"}));
        assert_ne!(f("abc"), f("def"));
        assert!(f("test,flag=1").is_none());
        assert_eq!(display_path(&child(&f("abc").unwrap(), "foo")), "/foo");
    }
}
