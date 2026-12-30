//! File extensions of Pulso projects.
//!
//! A project is saved as `.pul` (JSON) or `.pulx` (its XML copy). Projects saved before are
//! `.pulso` / `.pulsox`, or `.ecproj` / `.ecprojx`: they open like the new ones, and saving
//! writes the new extension. The format signature inside the file is unchanged.

/// The extension of a project (JSON), without the dot.
pub const EXTENSION: &str = "pul";
/// The extension of a project's XML copy, without the dot.
pub const XML_EXTENSION: &str = "pulx";
/// Older project extensions. They open like `.pul` files.
pub const OLDER_EXTENSIONS: &[&str] = &["pulso", "ecproj"];
/// Older XML project copy extensions. They open like `.pulx` files.
pub const OLDER_XML_EXTENSIONS: &[&str] = &["pulsox", "ecprojx"];

/// Is `ext` (no dot, any case) the extension of a JSON project, current or older?
pub fn is_json_extension(ext: &str) -> bool {
    ext.eq_ignore_ascii_case(EXTENSION) || OLDER_EXTENSIONS.iter().any(|old| ext.eq_ignore_ascii_case(old))
}

/// Is `ext` (no dot, any case) the extension of an XML project copy, current or older?
pub fn is_xml_extension(ext: &str) -> bool {
    ext.eq_ignore_ascii_case(XML_EXTENSION) || OLDER_XML_EXTENSIONS.iter().any(|old| ext.eq_ignore_ascii_case(old))
}

/// Is `ext` (no dot, any case) any project extension, JSON or XML, current or older?
pub fn is_project_extension(ext: &str) -> bool {
    is_json_extension(ext) || is_xml_extension(ext)
}

/// The text after the last `.` of the final path component, when there is a name before it.
fn extension_of(path: &str) -> Option<&str> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then_some(ext)
}

/// Does `path` name a project (JSON or XML copy, current or older extension)?
pub fn is_project_path(path: &str) -> bool {
    extension_of(path).is_some_and(is_project_extension)
}

/// Does `path` name a JSON project (`.pul`, or the older `.ecproj`)?
pub fn is_json_path(path: &str) -> bool {
    extension_of(path).is_some_and(is_json_extension)
}

/// Does `path` name an XML project copy by its extension (`.pulx`, or the older `.ecprojx`)?
pub fn is_xml_project_path(path: &str) -> bool {
    extension_of(path).is_some_and(is_xml_extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_and_older_extensions_are_projects_whatever_the_case() {
        for p in ["a.pul", "A.PULSO", "/x/y/a b.pulx", r"C:\w\Shot.ECPROJ", "scene.ecprojx", "scene.PulsoX"] {
            assert!(is_project_path(p), "{p}");
        }
        for p in ["", "pulso", ".pul", "a.mov", "a.pulso.png", "a.ecprojx.bak", "dir.pul/clip.mov", "a."] {
            assert!(!is_project_path(p), "{p}");
        }
    }

    #[test]
    fn xml_copies_are_told_apart_from_json_projects() {
        assert!(is_xml_project_path("a.pulx") && is_xml_project_path("a.ECPROJX"));
        assert!(!is_xml_project_path("a.pul") && !is_xml_project_path("a.ecproj"));
        assert!(is_json_extension("pul") && is_json_extension("ecproj") && !is_json_extension("pulsox"));
    }
}
