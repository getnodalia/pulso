//! Nodui's own controls ([`nodui_controls`]) with Pulso's look: its colours and its words.

pub(crate) use nodui_controls::{Area, Button, Capsule, Check, Combo, Controls, Field, Number, Radio, Scrolled, paint_progress, progress};

use crate::i18n::tr;
use crate::theme::Tokens;
use egui::{Context, Response, Ui, vec2};
use nodui_controls::{Look, Words};

/// Gives the controls Pulso's look and its words in the language of the interface.
pub(crate) fn dress(ctx: &Context, t: &Tokens) {
    Look::from(t).set(ctx);
}

impl From<&Tokens> for Look {
    fn from(t: &Tokens) -> Self {
        Self {
            accent: t.accent,
            text: t.text,
            faint: t.text_dim,
            panel: t.panel_bg,
            hover: t.hover,
            pressed: t.pressed,
            radius: t.radius_sm,
            title: "semibold",
            close: None,
            words: Words {
                close: tr("Close"),
                hue: tr("Hue"),
                saturation: tr("Saturation"),
                brightness: tr("Brightness"),
                opacity: tr("Opacity"),
                code: tr("Color"),
            },
        }
    }
}

/// A capsule as wide as the style's sliders. It sets `value` to as many `decimals`, between the ends of `range`.
pub(crate) fn bar(ui: &mut Ui, name: &str, value: &mut f64, range: (f64, f64), decimals: usize) -> Response {
    let height = ui.spacing().interact_size.y;
    let (id, rect) = ui.allocate_space(vec2(ui.spacing().slider_width.max(2.0 * height), height));
    let look = Look::of(ui.ctx());
    let shown = Capsule::new(name, *value, range).show(ui, id.with("bar"), rect, look);
    let mut response = shown.response;
    if let Some(change) = shown.change {
        let per_unit = 10f64.powi(decimals.min(9) as i32);
        let now = ((change.value * per_unit).round() / per_unit).clamp(range.0.min(range.1), range.1.max(range.0));
        if now != *value {
            *value = now;
            response.mark_changed();
        }
    }
    response
}

/// A [`bar`] and its number, as one: either changes `value`. `dress` gives the number its unit and its own range.
pub(crate) fn slider(ui: &mut Ui, name: &str, value: &mut f64, range: (f64, f64), decimals: usize, dress: impl FnOnce(Number<'_>) -> Number<'_>) -> Response {
    let bar = bar(ui, name, value, range, decimals);
    let number = Number::new(value).speed((range.1 - range.0).abs() / 300.0).max_decimals(decimals);
    let number = ui.add(crate::widgets::drag_value(dress(number)));
    bar.union(nodui_controls::named(number, name))
}
