/// Settings ▸ General ▸ Language: (label, `general.language` value).
pub const LANGUAGES: &[(&str, &str)] = &[
    ("Match System", "system"),
    ("English", "en"),
    // By the language's own name after English: Latin scripts, then Cyrillic, Georgian, Hebrew,
    // Arabic and the CJK names.
    ("Bahasa Indonesia", "id"),
    ("Bosanski", "bs"),
    ("Čeština", "cs"),
    ("Dansk", "da"),
    ("Deutsch", "de"),
    ("Español", "es"),
    ("Français", "fr"),
    ("Italiano", "it"),
    ("Magyar", "hu"),
    ("Nederlands", "nl"),
    ("Norsk bokmål", "nb"),
    ("Polski", "pl"),
    ("Português (Brasil)", "pt-br"),
    ("Română", "ro"),
    ("Suomi", "fi"),
    ("Svenska", "sv"),
    ("Tiếng Việt", "vi"),
    ("Türkçe", "tr"),
    ("Български", "bg"),
    ("Русский", "ru"),
    ("Српски", "sr"),
    ("Українська", "uk"),
    ("ქართული", "ka"),
    ("עברית", "he"),
    ("العربية", "ar"),
    ("한국어", "ko"),
    ("日本語", "ja"),
    ("简体中文", "zh-hans"),
    ("繁體中文", "zh-hant"),
];

/// Settings ▸ Startup & Repair ▸ Window Graphics: (label, `startup.windowGraphics` value).
pub const BANNER_STAYS: &[(&str, &str)] =
    &[("Until the app is ready", "0"), ("At least 1 s", "1"), ("At least 2 s", "2"), ("At least 3 s", "3"), ("At least 5 s", "5")];
pub const WINDOW_GRAPHICS: &[(&str, &str)] = &[("Automatic", "auto"), ("OpenGL (compatibility)", "gl")];

/// Settings ▸ Appearance ▸ Appearance Mode: (label, `appearance.appearanceMode` value). Auto
/// follows the operating system's light or dark appearance.
pub const APPEARANCE_MODES: &[(&str, &str)] = &[("Sync with System", "auto"), ("Dark", "dark"), ("Light", "light")];

/// The dark family of themes: (label, `appearance.darkTheme` value).
pub const DARK_THEMES: &[(&str, &str)] = &[("Dark", "dark"), ("Darker", "darker")];

/// The light family of themes: (label, `appearance.lightTheme` value).
pub const LIGHT_THEMES: &[(&str, &str)] = &[("Light", "light")];

/// Every theme (the legacy single-theme `appearance.theme`).
pub const THEMES: &[(&str, &str)] = &[("Dark", "dark"), ("Darker", "darker"), ("Light", "light")];

/// The settings whose value must be one of their choices.
pub(super) fn choices(key: &str) -> Option<&'static [(&'static str, &'static str)]> {
    match key {
        "general.language" => Some(LANGUAGES),
        "startup.windowGraphics" => Some(WINDOW_GRAPHICS),
        "appearance.appearanceMode" => Some(APPEARANCE_MODES),
        "appearance.darkTheme" => Some(DARK_THEMES),
        "appearance.lightTheme" => Some(LIGHT_THEMES),
        "appearance.theme" => Some(THEMES),
        _ => None,
    }
}

pub(super) fn is_choice(choices: &[(&str, &str)], v: &str) -> bool {
    choices.iter().any(|(_, c)| *c == v)
}

/// The appearance mode and the per-mode setting a theme belongs to (`darker` → (`dark`,
/// `darkTheme`)); `None` for an unknown theme.
pub fn theme_family(theme: &str) -> Option<(&'static str, &'static str)> {
    if is_choice(DARK_THEMES, theme) {
        Some(("dark", "darkTheme"))
    } else if is_choice(LIGHT_THEMES, theme) {
        Some(("light", "lightTheme"))
    } else {
        None
    }
}
