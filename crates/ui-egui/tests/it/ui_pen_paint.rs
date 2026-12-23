//! Painting on a layer with the pen of a tablet, through whole headless frames: every point it
//! reports with its pressure, the dot of a tap and its eraser end.

use egui::{Event, Modifiers, Pen, PenTool, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use pulso_engine::Session;
use pulso_engine::effects::paint;
use pulso_keyframe::Value;
use pulso_project::PropGroup;
use pulso_ui_egui::PulsoApp;
use pulso_ui_egui::state::Tool;
use serde_json::json;

fn harness() -> Harness<'static, PulsoApp> {
    let mut s = Session::default();
    s.execute("comp.new", json!({"name": "Paint", "width": 640, "height": 360, "duration": 4})).unwrap();
    s.execute("layer.newSolid", json!({"name": "Box", "color": "#e04020", "width": 640, "height": 360})).unwrap();
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).build_eframe(|_| PulsoApp::new(s));
    h.run_steps(3);
    let id = h.state().session.active_comp().unwrap().layers[0].id.0;
    let ctx = h.ctx.clone();
    pulso_ui_egui::menus::invoke(h.state_mut(), &ctx, "layer.openLayer", json!({"layer": id})).unwrap();
    h.state_mut().ui.tool = Tool::Brush;
    h.run_steps(3);
    h
}

fn frame(h: &mut Harness<'_, PulsoApp>, events: impl IntoIterator<Item = Event>) {
    h.input_mut().events.extend(events);
    h.run_steps(1);
}

fn pen(tool: PenTool, pressure: f32) -> Event {
    Event::Pen(Some(Pen { tool, in_contact: pressure > 0.0, pressure: Some(pressure), ..Default::default() }))
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

/// `points` reports from `from` to `to` inside one frame, pressing harder on the way.
fn stroke(h: &mut Harness<'_, PulsoApp>, tool: PenTool, (from, to): (Pos2, Pos2), points: usize) {
    frame(h, [pen(tool, 0.0), Event::PointerMoved(from)]);
    frame(h, [pen(tool, 0.2), button(from, true)]);
    let at = |k: usize| k as f32 / points as f32;
    frame(h, (1..=points).flat_map(|k| [pen(tool, 0.2 + 0.8 * at(k)), Event::PointerMoved(from.lerp(to, at(k)))]));
    frame(h, [pen(tool, 0.0), button(to, false)]);
    h.run_steps(1);
}

fn pressures(stroke: &PropGroup) -> Vec<f64> {
    match &stroke.get("pressure").unwrap().value {
        Value::Str(list) => list.split(',').map(|p| p.parse().unwrap()).collect(),
        other => panic!("{other:?}"),
    }
}

/// The name and the pressures of each stroke on the layer.
fn strokes(h: &Harness<'_, PulsoApp>) -> Vec<(String, Vec<f64>)> {
    let layer = &h.state().session.active_comp().unwrap().layers[0];
    let effects = layer.effects().unwrap();
    effects.groups().flat_map(paint::strokes).map(|g| (g.name.clone(), pressures(g))).collect()
}

#[test]
fn the_pen_of_a_tablet_paints_with_its_pressure_and_erases() {
    let mut h = harness();
    let e = h.state().auto.find("layerPanel.canvas").expect("the layer").clone();
    let c = Rect::from_min_size(pos2(e.rect[0], e.rect[1]), vec2(e.rect[2], e.rect[3])).center();
    stroke(&mut h, PenTool::Tip, (c - vec2(120.0, 0.0), c + vec2(120.0, 0.0)), 40);
    let drawn = strokes(&h);
    let [(name, pressure)] = drawn.as_slice() else { panic!("one stroke: {drawn:?}") };
    assert_eq!(name, "Brush 1");
    assert_eq!(pressure.len(), 41, "the press and every move, not one point a frame");
    assert!(pressure[0] < 0.25 && pressure[40] > 0.95 && pressure.is_sorted(), "{pressure:?}");
    stroke(&mut h, PenTool::Tip, (c + vec2(0.0, 60.0), c + vec2(0.0, 60.0)), 0);
    let dot = &strokes(&h)[1].1;
    assert!(matches!(dot.as_slice(), [p] if (p - 0.2).abs() < 0.01), "a tap is a dot as light as it was: {dot:?}");
    stroke(&mut h, PenTool::Eraser, (c - vec2(0.0, 60.0), c + vec2(0.0, 60.0)), 20);
    assert_eq!(strokes(&h)[2].0, "Eraser 1");
    assert_eq!(h.state().ui.tool, Tool::Brush, "the brush is still in hand");
}
