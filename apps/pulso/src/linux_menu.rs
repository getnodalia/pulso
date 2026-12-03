//! The Linux desktop's global menu: Pulso's menus exported to the desktop's top bar through
//! `nodalia-global-menu`, the exporter every Nodalia app shares. The menus are the macOS bar's spec
//! ([`native_menu::build`], the engine's menu tree); this file maps it to the exporter's menus,
//! and a chosen item runs through [`native_menu::activate`] on the next frame, as a macOS menu
//! item does.
//!
//! Only a registrar that pairs a menu with its window by process (Nodalix's) shows it. With any
//! other registrar, none, or one that goes away, the menus stay in (or come back to) the window.
//! Keys stay with the window: the shortcuts run as they do without a global menu.

use std::sync::Arc;

use nodalia_global_menu::{Action, Entry, GlobalMenu as Exporter, Menu};
use pulso_ui_egui::PulsoApp;
use pulso_ui_egui::native_menu::{self, NativeMenu, NativeNode};

/// The exporter's entries for a level of the menu tree. macOS' own items (Services, Hide…) have no
/// place on Linux and are left out.
fn entries(nodes: &[NativeNode]) -> Vec<Entry> {
    nodes
        .iter()
        .filter_map(|node| match node {
            NativeNode::Item(i) => {
                let mut action = Action::new(i.id.clone(), i.label.clone()).enabled(i.enabled);
                if let Some(on) = i.checked {
                    action = action.checked(on);
                }
                Some(Entry::Action(action))
            }
            NativeNode::Separator => Some(Entry::Separator),
            NativeNode::Predefined { .. } => None,
            NativeNode::Submenu { label, children } => Some(Entry::Submenu(Menu::new(label.clone(), entries(children)))),
        })
        .collect()
}

/// The top-level menus of `spec`.
fn menus(spec: &NativeMenu) -> Vec<Menu> {
    spec.menus
        .iter()
        .filter_map(|node| match node {
            NativeNode::Submenu { label, children } => Some(Menu::new(label.clone(), entries(children))),
            _ => None,
        })
        .collect()
}

/// What the app keeps of the global menu.
pub struct GlobalMenu {
    exporter: Arc<Exporter>,
    /// The spec the desktop shows (chosen ids are looked up in it).
    spec: NativeMenu,
    /// The app state the published menus reflect.
    state: Option<u64>,
    /// Whether the desktop shows the menus now (the in-window bar hides while it does).
    pub shown: Box<dyn Fn() -> bool>,
}

/// Export the menus and register them with the desktop's registrar, now and whenever a registrar
/// appears. `None` (the menus stay in the window) without a session bus.
pub fn install(ctx: &egui::Context, app: &PulsoApp) -> Option<GlobalMenu> {
    let spec = native_menu::build(app);
    let wake = ctx.clone();
    let exporter = Arc::new(Exporter::start(&menus(&spec), move || wake.request_repaint())?);
    // `shown` is handed to the app's hooks, so it holds its own handle on the exporter.
    let reader = exporter.clone();
    Some(GlobalMenu { exporter, spec, state: None, shown: Box::new(move || reader.shown()) })
}

impl GlobalMenu {
    /// Runs the items chosen in the top bar and, when the app's menu state changed, publishes the
    /// menus again (call once per frame).
    pub fn update(&mut self, app: &mut PulsoApp, ctx: &egui::Context) {
        for id in self.exporter.take() {
            if let Err(err) = native_menu::activate(app, ctx, &self.spec, &id) {
                log::warn!("menu: {err}");
            }
            self.state = None;
        }
        let key = native_menu::state_key(app);
        if self.state == Some(key) {
            return;
        }
        self.state = Some(key);
        self.spec = native_menu::build(app);
        self.exporter.update(&menus(&self.spec));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulso_ui_egui::native_menu::NativeItem;

    fn item(id: &str, label: &str, enabled: bool) -> NativeNode {
        NativeNode::Item(NativeItem {
            id: id.into(),
            label: label.into(),
            command: format!("cmd.{id}"),
            params: serde_json::Value::Null,
            shortcut: None,
            accelerator: None,
            enabled,
            checked: None,
        })
    }

    fn spec() -> NativeMenu {
        NativeMenu {
            menus: vec![
                NativeNode::Submenu {
                    label: "File".into(),
                    children: vec![item("m.0.0", "New_Project", true), NativeNode::Separator, item("m.0.2", "Close", false)],
                },
                NativeNode::Submenu { label: "Help".into(), children: vec![item("m.1.0", "About", true)] },
            ],
        }
    }

    #[test]
    fn the_menu_tree_maps_to_the_exporters_menus() {
        let m = menus(&spec());
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].title, "File");
        assert_eq!(m[0].entries.len(), 3);
        assert_eq!(m[0].entries[1], Entry::Separator);
        assert_eq!(m[0].entries[2], Entry::Action(Action::new("m.0.2", "Close").enabled(false)));
    }

    #[test]
    fn macos_only_items_are_left_out() {
        let nodes =
            vec![NativeNode::Predefined { role: native_menu::Role::Services, label: "Services".into(), command: String::new() }, item("m.0.0", "New", true)];
        assert_eq!(entries(&nodes).len(), 1);
    }
}
