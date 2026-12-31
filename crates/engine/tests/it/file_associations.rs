//! The files Pulso opens are the files its installers say it opens: the Linux MIME package, the
//! macOS document types and the Windows registrations name the same extensions, and each of them
//! really opens, the JSON project and its XML copy alike, whatever the letter case.

use std::path::Path;

use pulso_engine::Session;
use serde_json::json;

/// The project (JSON) and its XML copy, with the names they had before Pulso: all four open.
const JSON_PROJECTS: &[&str] = &["pul", "pulso", "ecproj"];
const XML_PROJECTS: &[&str] = &["pulx", "pulsox", "ecprojx"];

fn packaging(path: &str) -> String {
    let full = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging").join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pulso-assoc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn every_installer_names_every_project_extension() {
    let mime = packaging("linux/dev.danielmiguelt.Pulso.mime.xml");
    let plist = packaging("macos/Info.plist.in");
    let wix = packaging("windows/pulso.wxs");
    for ext in JSON_PROJECTS.iter().chain(XML_PROJECTS) {
        assert!(mime.contains(&format!("pattern=\"*.{ext}\"")), "mime.xml: .{ext}");
        assert!(plist.contains(&format!("<string>{ext}</string>")), "Info.plist.in: .{ext}");
        assert!(wix.contains(&format!("Software\\Classes\\.{ext}\\OpenWithProgids")), "pulso.wxs: .{ext}");
    }
}

#[test]
fn the_desktop_entry_lists_every_declared_mime_type() {
    let mime = packaging("linux/dev.danielmiguelt.Pulso.mime.xml");
    let desktop = packaging("linux/dev.danielmiguelt.Pulso.desktop");
    assert!(desktop.lines().any(|l| l.starts_with("Exec=") && l.contains("%F")), "Exec= takes the files");
    let line = desktop.lines().find_map(|l| l.strip_prefix("MimeType=")).expect("MimeType=");
    for part in mime.split("<mime-type type=\"").skip(1) {
        let name = part.split('"').next().unwrap_or_default();
        assert!(line.split(';').any(|m| m == name), "{name}");
    }
}

#[test]
fn every_project_extension_is_recognised_in_any_case() {
    for ext in JSON_PROJECTS.iter().chain(XML_PROJECTS) {
        assert!(pulso_project::extensions::is_project_path(&format!("shot.{ext}")), ".{ext}");
        assert!(pulso_project::extensions::is_project_path(&format!("SHOT.{}", ext.to_uppercase())), ".{}", ext.to_uppercase());
    }
    assert!(!pulso_project::extensions::is_project_path("clip.mov"));
}

#[test]
fn every_project_extension_opens_the_saved_project_in_any_case() {
    let dir = temp_dir("open");
    let mut s = Session::default();
    s.execute("file.openDemoProject", json!({})).unwrap();
    let json_source = dir.join("source.pul");
    s.execute("file.saveAs", json!({"path": json_source.to_string_lossy()})).unwrap();
    let xml_source = dir.join("source.pulx");
    s.execute("file.saveCopyAsXml", json!({"path": xml_source.to_string_lossy()})).unwrap();
    for (exts, source) in [(JSON_PROJECTS, &json_source), (XML_PROJECTS, &xml_source)] {
        for ext in exts {
            for name in [format!("shot.{ext}"), format!("SHOT.{}", ext.to_uppercase())] {
                let copy = dir.join(&name);
                std::fs::copy(source, &copy).unwrap();
                let mut again = Session::default();
                again.execute("file.open", json!({"path": copy.to_string_lossy()})).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(again.project.items.len(), s.project.items.len(), "{name}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_project_of_any_extension_is_refused_without_a_crash() {
    let dir = temp_dir("junk");
    for ext in JSON_PROJECTS.iter().chain(XML_PROJECTS) {
        let path = dir.join(format!("junk.{ext}"));
        std::fs::write(&path, b"this is not a project").unwrap();
        let mut s = Session::default();
        assert!(s.execute("file.open", json!({"path": path.to_string_lossy()})).is_err(), ".{ext}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
