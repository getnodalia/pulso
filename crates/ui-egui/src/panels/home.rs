//! The Home screen (shown over the whole workspace at launch, from the Tools bar's Home button and
//! by the Learn workspace): the Creator Home (`nodalia_theme::creator_start`), with blank sheets in
//! the sizes a composition starts at and the recent projects (File ▸ Open Recent) on a tray under
//! them. Templates is the New from Template gallery (`templates`), Learn the guided tutorials
//! (`learn`); both have tabs back to Home.
//!
//! Thumbnails: when a project is opened or saved and the viewer has its frame, a PNG of it is
//! stored in the config store (`thumb-<hash>.txt`) and shown here.
//!
//! Automation ids: `home.sheet.<n>` (a blank sheet), `home.app.newComp` (a size of one's own),
//! `home.file.open`, `home.file.openDemoProject`, `home.file.import`, `home.file.newProject`,
//! `home.templates`, `home.tab.templates`, `home.tab.learn`, `home.recent.<index>`, and on the
//! Templates and Learn pages `home.tab.home`.

use std::hash::{Hash, Hasher};

use egui::{Align2, FontFamily, Rect, Sense, pos2, vec2};
use nodalia_theme::creator_start as start;
use serde::Serialize;
use serde_json::json;

use crate::PulsoApp;
use crate::i18n::tr;
use crate::theme::Tokens;

/// The longest side of a stored thumbnail (smaller in the browser, whose storage is small).
const THUMB_SIDE: usize = if cfg!(target_arch = "wasm32") { 320 } else { 640 };
/// The longest stored text a thumbnail is read from.
const THUMB_TEXT_MAX: usize = 4 * 1024 * 1024;
/// The frame thumbnails saved before they were PNGs had: raw RGB, hex.
const RAW_W: usize = 96;
const RAW_H: usize = 54;

/// One row of the recent projects list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RecentEntry {
    pub index: usize,
    pub path: String,
    pub name: String,
    pub folder: String,
    /// Last modified (`2026-10-02 14:05`, UTC), when the file is readable.
    pub modified: Option<String>,
    /// Last modified, Unix seconds.
    pub modified_secs: Option<i64>,
    /// File size in bytes.
    pub size: Option<u64>,
    pub exists: bool,
}

/// The recent projects, most recent first (Settings ▸ General ▸ recent items).
pub fn recent_entries(prefs: &pulso_engine::prefs::Prefs) -> Vec<RecentEntry> {
    prefs
        .recent_projects
        .iter()
        .enumerate()
        .map(|(index, p)| {
            let path = std::path::Path::new(p);
            let meta = std::fs::metadata(path).ok();
            let modified_secs = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
            RecentEntry {
                index,
                path: p.clone(),
                name: path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.clone()),
                folder: path.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default(),
                modified: modified_secs.map(format_utc),
                modified_secs,
                size: meta.as_ref().filter(|m| m.is_file()).map(|m| m.len()),
                exists: meta.is_some(),
            }
        })
        .collect()
}

/// Unix seconds → (proleptic Gregorian year, the same wall-clock instant moved into chrono's range
/// by whole 400-year cycles). The Gregorian calendar repeats every 400 years (146_097 days), so
/// month, day and time of day come from chrono and only the year is carried, which keeps every
/// `i64` exact instead of collapsing out-of-range years to the epoch.
fn utc_parts(secs: i64) -> (i64, chrono::NaiveDateTime) {
    use chrono::Datelike;
    let (days, sod) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (cycles, rest) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    // `rest + 719_163` (1970-01-01 is CE day 719_163) is always a valid CE day, and `sod` < 86_400.
    let date = i32::try_from(rest + 719_163).ok().and_then(chrono::NaiveDate::from_num_days_from_ce_opt);
    let time = u32::try_from(sod).ok().and_then(|s| chrono::NaiveTime::from_num_seconds_from_midnight_opt(s, 0));
    match (date, time) {
        (Some(d), Some(t)) => {
            let y = i128::from(d.year()) + i128::from(cycles) * 400;
            (i64::try_from(y).unwrap_or(if y < 0 { i64::MIN } else { i64::MAX }), d.and_time(t))
        }
        _ => (1970, chrono::NaiveDateTime::default()), // unreachable
    }
}

/// Unix seconds → `YYYY-MM-DD HH:MM` (UTC). Years far outside chrono's own range are preserved
/// (the old hand-rolled conversion kept them) rather than collapsing to the epoch.
pub fn format_utc(secs: i64) -> String {
    let (y, t) = utc_parts(secs);
    // `{:04}` rather than `%Y`, which writes a `+` before years past 9999.
    format!("{y:04}-{}", t.format("%m-%d %H:%M"))
}

/// The config-store name of a project's thumbnail.
pub fn thumb_name(path: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    format!("thumb-{:016x}.txt", h.finish())
}

/// The picture as stored: a PNG no larger than [`THUMB_SIDE`], as `png:` and hex.
pub fn encode_thumb(img: &egui::ColorImage) -> Option<String> {
    let [w, h] = img.size;
    if w == 0 || h == 0 {
        return None;
    }
    let rgb = img.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
    let full = image::RgbImage::from_raw(u32::try_from(w).ok()?, u32::try_from(h).ok()?, rgb)?;
    let scale = (THUMB_SIDE as f64 / w.max(h) as f64).min(1.0);
    let side = |n: usize| ((n as f64 * scale) as u32).max(1);
    let small = image::imageops::resize(&full, side(w), side(h), image::imageops::FilterType::Triangle);
    let mut png = std::io::Cursor::new(Vec::new());
    small.write_to(&mut png, image::ImageFormat::Png).ok()?;
    let mut out = String::from("png:");
    for byte in png.into_inner() {
        use std::fmt::Write as _;
        write!(out, "{byte:02x}").ok()?;
    }
    Some(out)
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect()
}

/// Decode a stored thumbnail, rejecting malformed, oversized or non-ASCII text.
pub fn decode_thumb(text: &str) -> Option<egui::ColorImage> {
    let t = text.trim();
    if t.len() > THUMB_TEXT_MAX {
        return None;
    }
    if let Some(png) = t.strip_prefix("png:") {
        let mut reader = image::ImageReader::with_format(std::io::Cursor::new(unhex(png)?), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(1280);
        limits.max_image_height = Some(1280);
        reader.limits(limits);
        let img = reader.decode().ok()?.to_rgb8();
        let size = [img.width() as usize, img.height() as usize];
        return Some(egui::ColorImage::from_rgb(size, img.as_raw()));
    }
    if t.len() != RAW_W * RAW_H * 6 {
        return None;
    }
    Some(egui::ColorImage::from_rgb([RAW_W, RAW_H], &unhex(t)?))
}

/// Store the viewer's frame as the open project's thumbnail after it is opened or saved (once per
/// saved revision, when the viewer shows that revision).
pub fn capture_thumbnail(app: &mut PulsoApp) {
    let s = &app.session;
    let (Some(path), Some(_)) = (s.path.clone(), s.config.as_ref()) else { return };
    if s.is_dirty() {
        return;
    }
    let key = (path.clone(), s.saved_revision);
    if app.home_thumb_saved.as_ref() == Some(&key) {
        return;
    }
    if app.viewer_shown.as_ref().map(|(_, k)| k.revision) != Some(s.revision) {
        return;
    }
    let Some(img) = app.viewer_pixels() else { return };
    let Some(text) = encode_thumb(&img) else { return };
    if let Some(c) = &app.session.config
        && let Err(e) = c.write(&thumb_name(&path), &text)
    {
        log::warn!("project thumbnail: {e}");
    }
    app.home_thumbs.remove(&path);
    app.home_thumb_saved = Some(key);
}

fn thumb_texture(app: &mut PulsoApp, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
    if let Some(t) = app.home_thumbs.get(path) {
        return t.clone();
    }
    let tex = app
        .session
        .config
        .as_ref()
        .and_then(|c| c.read(&thumb_name(path)))
        .and_then(|t| decode_thumb(&t))
        .map(|img| ctx.load_texture(format!("home-thumb-{path}"), img, egui::TextureOptions::LINEAR));
    app.home_thumbs.insert(path.to_string(), tex.clone());
    tex
}

/// The composition sizes the blank sheets start at.
const SIZES: [(&str, u32, u32); 5] = [("HD", 1920, 1080), ("4K UHD", 3840, 2160), ("DCI 4K", 4096, 2160), ("Vertical", 1080, 1920), ("Square", 1080, 1080)];

/// The tray's buttons beside Open: their label, and the command or page each one opens.
const EXTRAS: [(&str, &str); 5] = [
    ("Open Demo Project", "file.openDemoProject"),
    ("Import Footage…", "file.import"),
    ("New Project", "file.newProject"),
    ("New from Template", "templates"),
    ("Learn", "learn"),
];

/// Height of the tabs over the Templates and Learn pages.
const TABS_H: f32 = 52.0;

/// Draw the Home screen over `rect` (the whole workspace).
pub fn show(app: &mut PulsoApp, ui: &mut egui::Ui, rect: Rect) {
    let ctx = ui.ctx().clone();
    let mut actions: Vec<(&str, serde_json::Value)> = vec![];
    if app.ui.home_learn || app.ui.home_templates {
        let t = app.tokens;
        ui.painter().with_clip_rect(rect).rect_filled(rect, 0.0, t.app_bg);
        tabs(app, ui, rect);
        let main = Rect::from_min_max(pos2(rect.min.x + 40.0, rect.min.y + TABS_H + 24.0), pos2(rect.max.x - 40.0, rect.max.y - 16.0));
        if app.ui.home_learn {
            super::learn::home_tab(app, ui, main);
        } else {
            super::templates::home_tab(app, ui, main);
        }
    } else {
        home_page(app, ui, rect, &mut actions);
    }
    run_actions(app, &ctx, actions);
}

fn open_page(app: &mut PulsoApp, learn: bool, templates: bool) {
    app.ui.home_learn = learn;
    app.ui.home_templates = templates;
}

/// The tabs over the Templates and Learn pages: Home, Templates, Learn.
fn tabs(app: &mut PulsoApp, ui: &mut egui::Ui, rect: Rect) {
    let t = app.tokens;
    let width = 120.0;
    let pages = [("Home", false, false), ("Templates", false, true), ("Learn", true, false)];
    for (k, (label, learn, templates)) in pages.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.min.x + 40.0 + k as f32 * (width + 4.0), rect.min.y + 16.0), vec2(width, 32.0));
        let resp = ui.interact(r, egui::Id::unique(("home-tab", label)), Sense::click());
        let on = (app.ui.home_learn, app.ui.home_templates) == (learn, templates);
        if on || resp.hovered() {
            ui.painter().rect_filled(r, 16.0, if on { t.row_selected } else { t.hover });
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, tr(label), Tokens::medium(13.0), if on { t.tab_text_active } else { t.text_dim });
        app.auto.add(&format!("home.tab.{}", label.to_ascii_lowercase()), r, label);
        if resp.clicked() {
            open_page(app, learn, templates);
        }
    }
}

/// The Home's colours and fonts.
fn style(t: &Tokens) -> nodalia_theme::shell::Style {
    let mut colors = nodalia_theme::shell::Colors::new(t.dark(), crate::theme::PULSO);
    colors.bg = nodalia_theme::Rgba::new(t.app_bg.r(), t.app_bg.g(), t.app_bg.b(), 255);
    nodalia_theme::shell::Style::new(colors).strong_family(FontFamily::Name("semibold".into())).medium_family(FontFamily::Name("medium".into()))
}

/// The Creator Home: blank sheets and the recent projects.
fn home_page(app: &mut PulsoApp, ui: &mut egui::Ui, area: Rect, actions: &mut Vec<(&'static str, serde_json::Value)>) {
    let entries = recent_entries(&app.session.prefs);
    let ctx = ui.ctx().clone();
    let menu = [tr("Clear list")];
    let works: Vec<start::Work> = entries
        .iter()
        .map(|e| {
            let thumb = thumb_texture(app, &ctx, &e.path).map(|t| (t.id(), t.size_vec2()));
            start::Work {
                title: &e.name,
                path: &e.path,
                thumb,
                size: Some(thumb.map_or_else(|| vec2(16.0, 9.0), |(_, size)| size)),
                menu: &menu,
                missing: !e.exists,
                ..start::Work::default()
            }
        })
        .collect();

    let details = SIZES.map(|(_, w, h)| format!("{w} × {h}"));
    let sheets: Vec<start::Sheet> = SIZES.iter().zip(&details).map(|(&(name, w, h), detail)| start::Sheet { name: tr(name), detail, size: (w, h) }).collect();

    let words = start::words(crate::i18n::language(app));
    let shelves = [start::Shelf { title: "", works: &works, empty: tr("Your recent files will show here") }];
    let extras = EXTRAS.map(|(label, _)| tr(label));
    let page = start::Home { words, kind: start::Kind::Motion, sheets: &sheets, custom: true, shelves: &shelves, extras: &extras };
    let mut state = std::mem::take(&mut app.home_start);
    let picked = start::view(ui, &style(&app.tokens), crate::theme::PULSO, area, &page, &mut state);

    for &(spot, r) in state.spots() {
        match spot {
            start::Pick::Sheet(i) => {
                if let Some(s) = sheets.get(i) {
                    app.auto.add(&format!("home.sheet.{i}"), r, s.name);
                }
            }
            start::Pick::Custom => app.auto.add("home.app.newComp", r, words.custom),
            start::Pick::Open => app.auto.add("home.file.open", r, words.open),
            start::Pick::Extra(i) => {
                if let Some(((label, target), _)) = EXTRAS.get(i).zip(extras.get(i)) {
                    match *target {
                        "templates" => {
                            app.auto.add("home.templates", r, label);
                            app.auto.add("home.tab.templates", r, label);
                        }
                        "learn" => app.auto.add("home.tab.learn", r, label),
                        command => app.auto.add(&format!("home.{command}"), r, label),
                    }
                }
            }
            start::Pick::Work { index, .. } => {
                if let Some(e) = entries.get(index) {
                    app.auto.add(&format!("home.recent.{}", e.index), r, &e.path);
                }
            }
            start::Pick::Menu { .. } => {}
        }
    }
    app.home_start = state;

    match picked {
        Some(start::Pick::Sheet(i)) => {
            if let Some(&(_, width, height)) = SIZES.get(i) {
                actions.push(("comp.new", json!({"width": width, "height": height})));
            }
        }
        Some(start::Pick::Custom) => actions.push(("app.newComp", json!({}))),
        Some(start::Pick::Open) => actions.push(("file.open", json!({}))),
        Some(start::Pick::Extra(i)) => match EXTRAS.get(i).map(|(_, target)| *target) {
            Some("templates") => open_page(app, false, true),
            Some("learn") => open_page(app, true, false),
            Some(command) => actions.push((command, json!({}))),
            None => {}
        },
        Some(start::Pick::Work { index, .. }) => {
            if let Some(e) = entries.get(index) {
                actions.push(("file.openRecent", json!({"index": e.index})));
            }
        }
        // The one row of a recent project's menu.
        Some(start::Pick::Menu { .. }) => actions.push(("file.clearRecent", json!({}))),
        None => {}
    }
}

/// Run the commands the Home screen's buttons and recent files asked for, and leave Home once one
/// opened something (not while a dialog it opened waits, nor when only the list changed).
fn run_actions(app: &mut PulsoApp, ctx: &egui::Context, actions: Vec<(&str, serde_json::Value)>) {
    for (id, params) in actions {
        let before = (app.session.path.clone(), app.session.revision);
        match crate::menus::invoke(app, ctx, id, params) {
            Err(e) => app.ui.status = e,
            // Asking to save the open project first: Home stays until it is answered.
            Ok(r) if crate::menus::waits_on_dialog(&r) => {}
            // Leave Home unless only the list changed or a file dialog was cancelled.
            Ok(_) => {
                let cancelled = matches!(id, "file.open" | "file.import") && (app.session.path.clone(), app.session.revision) == before;
                if id != "file.clearRecent" && !cancelled {
                    app.ui.start_screen = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn non_ascii_thumbnail_is_rejected_without_panicking() {
        let malformed = format!("aé{}", "0".repeat(RAW_W * RAW_H * 6 - 3));
        assert!(decode_thumb(&malformed).is_none());
    }

    #[test]
    fn recent_list_comes_from_settings() {
        let mut prefs = pulso_engine::prefs::Prefs::default();
        prefs.push_recent("/projects/a/Alpha.pul");
        prefs.push_recent("/projects/b/Beta.pul");
        let e = recent_entries(&prefs);
        assert_eq!(e.len(), 2);
        assert_eq!((e[0].name.as_str(), e[0].folder.as_str(), e[0].index), ("Beta", "/projects/b", 0));
        assert_eq!(e[1].name, "Alpha");
        assert!(!e[0].exists && e[0].modified.is_none());
        // A real file has a date.
        let dir = std::env::temp_dir().join(format!("ec-home-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("Real.pul");
        std::fs::write(&f, "{}").unwrap();
        prefs.push_recent(&f.to_string_lossy());
        let e = recent_entries(&prefs);
        assert!(e[0].exists && e[0].modified.as_ref().is_some_and(|d| d.len() == 16), "{:?}", e[0]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn dates_and_thumbnails() {
        assert_eq!(format_utc(0), "1970-01-01 00:00");
        assert_eq!(format_utc(1_790_000_000), "2026-09-21 14:13");
        assert_eq!(format_utc(951_782_400), "2000-02-29 00:00");
        // Years far outside chrono's own range are preserved (the old hand-rolled conversion kept
        // them), including negatives and the i64 extremes, rather than collapsing to the epoch.
        assert_eq!(format_utc(10_000_000_000_000), "318857-05-20 17:46");
        assert_eq!(format_utc(-10_000_000_000_000), "-314918-08-13 06:13");
        assert_eq!(format_utc(i64::MAX), "292277026596-12-04 15:30");
        assert_eq!(format_utc(i64::MIN), "-292277022657-01-27 08:29");
        let img = egui::ColorImage::new([1280, 720], vec![Color32::from_rgb(10, 200, 30); 1280 * 720]);
        let text = encode_thumb(&img).unwrap();
        // A PNG of the frame's own shape, no larger than the stored side.
        let back = decode_thumb(&text).unwrap();
        assert_eq!(back.size, [THUMB_SIDE, THUMB_SIDE * 9 / 16]);
        assert_eq!(back.pixels[back.pixels.len() / 2], Color32::from_rgb(10, 200, 30));
        // A thumbnail saved before they were PNGs still shows.
        let raw = decode_thumb(&"0ac81e".repeat(RAW_W * RAW_H)).unwrap();
        assert_eq!((raw.size, raw.pixels[0]), ([RAW_W, RAW_H], Color32::from_rgb(10, 200, 30)));
        for junk in ["abc", "png:zz", "png:89504e47", ""] {
            assert!(decode_thumb(junk).is_none(), "{junk}");
        }
        assert!(encode_thumb(&egui::ColorImage::new([0, 0], vec![])).is_none());
        assert_ne!(thumb_name("/a.pul"), thumb_name("/b.pul"));
    }

    #[test]
    fn home_screen_registers_its_controls() {
        // A recent project that is there: a missing one cannot be opened, so it is not offered.
        let file = std::env::temp_dir().join(format!("pulso-home-{}.pul", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        let mut s = pulso_engine::Session::default();
        s.prefs.push_recent(&file.to_string_lossy());
        let mut app = PulsoApp::new(s);
        let ctx = egui::Context::default();
        crate::theme::install(&ctx, &app.tokens, crate::i18n::language(&app));
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        ctx.run_ui(Default::default(), |ui| {
            app.auto.begin_frame();
            show(&mut app, ui, Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0)));
        })
        .textures_delta
        .clear();
        for id in [
            "home.sheet.0",
            "home.sheet.4",
            "home.app.newComp",
            "home.file.open",
            "home.file.openDemoProject",
            "home.file.import",
            "home.file.newProject",
            "home.templates",
            "home.tab.templates",
            "home.tab.learn",
            "home.recent.0",
        ] {
            assert!(app.auto.find(id).is_some(), "{id}");
        }
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_blank_sheet_starts_a_composition_of_its_size() {
        let mut app = PulsoApp::new(pulso_engine::Session::default());
        app.ui.start_screen = true;
        run_actions(&mut app, &egui::Context::default(), vec![("comp.new", json!({"width": 1080, "height": 1920}))]);
        let comp = app.session.active_comp().unwrap();
        assert_eq!((comp.width, comp.height, app.ui.start_screen), (1080, 1920, false));
    }

    #[test]
    fn learn_tab_lists_and_starts_tutorials() {
        let mut app = PulsoApp::new(pulso_engine::Session::default());
        app.ui.start_screen = true;
        app.ui.home_learn = true;
        let ctx = egui::Context::default();
        crate::theme::install(&ctx, &app.tokens, crate::i18n::language(&app));
        let frame = |app: &mut PulsoApp| {
            ctx.run_ui(Default::default(), |ui| {
                app.auto.begin_frame();
                show(app, ui, Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0)));
                crate::panels::learn::coach(app, ui.ctx());
            })
            .textures_delta
            .clear();
        };
        frame(&mut app);
        frame(&mut app);
        for t in pulso_engine::learn::tutorials() {
            assert!(app.auto.find(&format!("home.learn.{}.start", t.id)).is_some(), "{}", t.id);
        }
        assert!(app.auto.find("home.recent.0").is_none());
        // Start through the session (as the Start button does); the coach card appears.
        app.session.execute("learn.start", json!({"id": "animate-title"})).unwrap();
        app.ui.start_screen = false;
        frame(&mut app);
        frame(&mut app);
        for id in ["learn.coach", "learn.showMe", "learn.next", "learn.close"] {
            assert!(app.auto.find(id).is_some(), "{id}");
        }
        // Show me performs the step and the coach moves on.
        app.session.execute("learn.step", json!({"action": "showMe"})).unwrap();
        assert_eq!(app.session.learn.as_ref().unwrap().step, 1);
        assert!(app.session.active_comp().is_some());
    }
}
