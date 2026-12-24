//! The loading banner: Pulso's icon beside a plate of Muybridge's *Animal Locomotion* while the
//! window gets ready. The Nodalia apps share it (`nodalia-splash`).

use nodalia_splash::{Colors, Splash};
use pulso_engine::config::ConfigStore;
use pulso_engine::prefs::{PREFS_FILE, Prefs};
use pulso_ui_egui::theme::Tokens;

const BACKDROP: &[u8] = include_bytes!("../../../assets/splash/pulso.jpg");
/// Who took the pictures, as the banner prints it.
const CREDIT: &str = "Eadweard Muybridge, 1887";

/// The banner in the saved theme and language, or `None` when it was switched off.
pub fn banner(ctx: &egui::Context, config: Option<&impl ConfigStore>) -> Option<Splash> {
    let prefs = config.and_then(|c| c.read(PREFS_FILE)).map(|t| Prefs::from_json(&t)).unwrap_or_default();
    if !prefs.startup.show_loading_banner {
        return None;
    }
    let (t, status) = Tokens::for_loading(&prefs, ctx.system_theme());
    let colors = Colors::new(t.app_bg, t.panel_bg, t.text, t.text_dim, t.accent, t.separator);
    let icon = crate::app_icon().picture(256);
    let mut splash = Splash::new("Pulso", env!("CARGO_PKG_VERSION"), colors).with_status(&status).with_backdrop_jpeg(BACKDROP).with_credit(CREDIT);
    if icon.width > 0 && icon.height > 0 {
        splash = splash.with_icon_rgba(icon.rgba, icon.width, icon.height);
    }
    splash = splash.with_home(config.and_then(|_| pulso_host::config_dir()), &[PREFS_FILE], pulso_ui_egui::theme::loading_language(&prefs));
    // Preferences: keep the banner at least this long.
    if let Some(seconds) = prefs.startup.loading_banner_stay.parse::<u64>().ok().filter(|s| *s > 0) {
        splash = splash.with_min_visible(std::time::Duration::from_secs(seconds.min(10)));
    }
    Some(splash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulso_engine::config::DirConfig;

    #[test]
    fn the_banner_shows_until_it_is_switched_off() {
        let ctx = egui::Context::default();
        assert!(banner(&ctx, None::<&DirConfig>).is_some());
        let dir = std::env::temp_dir().join(format!("pulso-splash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut prefs = Prefs::default();
        prefs.set("startup.showLoadingBanner", serde_json::json!(false)).unwrap();
        std::fs::write(dir.join(PREFS_FILE), prefs.to_json()).unwrap();
        assert!(banner(&ctx, Some(&DirConfig::new(dir.clone()))).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
