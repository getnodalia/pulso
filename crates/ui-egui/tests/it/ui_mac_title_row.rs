//! macOS draws the window into the title bar: the traffic lights go on whichever row is on top.

use pulso_ui_egui::{PulsoApp, header};

#[test]
fn the_top_row_is_the_menu_bar_only_while_it_is_in_the_window() {
    let mut app = PulsoApp::new(pulso_engine::Session::default());
    app.ui.show_menu_bar = false;
    assert_eq!(app.title_row(), egui::Rangef::new(0.0, header::HEIGHT));
    app.ui.show_menu_bar = true;
    let menu = app.title_row();
    assert!(menu.min == 0.0 && menu.max < header::HEIGHT, "{menu:?}");
    app.hooks.global_menu_shown = Some(Box::new(|| true));
    assert_eq!(app.title_row().max, header::HEIGHT);
}
