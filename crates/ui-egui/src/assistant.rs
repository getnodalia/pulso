//! The AI assistant in the window: the suite's shared chat (`nodalia-assistant`, from
//! nodalia-design `packages/assistant`) working through the tools of Pulso's MCP server
//! (`pulso-automation`), on the project that is on screen.
//!
//! The component draws the header's button, the panel and the Settings page, keeps the person's
//! provider, model and key, and runs the loop with the model. The same tools answer the person's
//! own agents over `pulso --mcp` when they allowed it in Settings.
//!
//! What the model may do is narrower than what the MCP server offers: it edits the open project
//! and looks at it, and never reads or writes files, runs scripts, drives the window or changes
//! the person's settings. Every command is checked with no readable or writable folder, and is one
//! undo step.
//!
//! Desktop only: a browser build has no keychain and no sockets.

use std::sync::Arc;

use egui::{Context, Rect};
use nodalia_assistant::{Assistant, Host, Image, Lang, ToolOutput, ToolSpec};
use pulso_automation::tools::Reply;
use pulso_automation::{Backend, Error, Link, confine::Confinement, tools};
use serde_json::{Value, json};

use crate::PulsoApp;

/// The Settings page that holds the assistant's choices.
pub(crate) const PAGE: &str = "assistant";

/// The MCP server's tools that only read or edit the open project.
const SHARED_TOOLS: &[&str] = &[
    "list_commands",
    "describe_command",
    "execute_command",
    "batch",
    "get_project",
    "get_comp",
    "get_layer",
    "get_property",
    "set_property",
    "add_keyframe",
    "add_effect",
    "list_effects",
    "list_fonts",
    "get_state",
    "render_frame",
];

/// The command families that only change the open project.
const ALLOWED: &[&str] = &[
    "layer.",
    "keys.",
    "comp.",
    "effect.",
    "edit.",
    "track.",
    "text.",
    "shape.",
    "prop.",
    "anim.",
    "camera.",
    "puppet.",
    "roto.",
    "mask.",
    "essential.",
    "markers.",
    "paths.",
    "path.",
    "objectMatte.",
    "material.",
    "paint.",
    "light.",
    "time.",
    "project.",
    "motion.",
    "liquify.",
    "command.",
];

/// Commands of those families that reach a file, a preference or the person's history.
const REFUSED: &[&str] = &[
    "edit.undo",
    "edit.redo",
    "edit.history.goto",
    "edit.cut",
    "edit.copy",
    "edit.paste",
    "edit.preferences",
    "comp.saveFrameAs",
    "comp.saveFrameAsPsd",
    "comp.saveFrameAsExr",
    "camera.exportBlender",
    "essential.exportTemplate",
    "essential.importTemplate",
    "anim.applyPreset",
    "anim.applyRecentPreset",
    "anim.savePreset",
    "layer.openSource",
    "effect.plugins.load",
    "effect.plugins.install",
];

const GUIDE: &str = "You build motion graphics and compositions in Pulso, a compositing and animation app. \
Times are in seconds, positions in comp pixels from the top left. If the project has no composition, make one \
with execute_command comp.new (name, width, height, frameRate, duration). Add layers (layer.newText, \
layer.newSolid, layer.newShape, layer.newCamera, layer.newLight, layer.newNull), position and style them with \
set_property, animate with add_keyframe and easing, add effects with add_effect (list_effects finds them), and \
use batch for related changes. list_commands and describe_command find the rest. Check your work with \
render_frame at several times before you say it is done. You cannot open, save, import, export or render to \
files, or run scripts; the person does that.";

/// The window's assistant. It is made on the first frame after [`PulsoApp::enable_assistant`]:
/// making one reads the person's saved choices and asks the keychain, which tests, snapshots and
/// other hosts must not do.
#[derive(Default)]
pub struct Runtime {
    wanted: bool,
    assistant: Option<Assistant>,
}

/// The app as the control channel drives it, with no socket in between.
struct Window<'a> {
    app: &'a mut PulsoApp,
    ctx: Context,
}

impl Link for Window<'_> {
    fn call(&mut self, method: &str, params: Value) -> pulso_automation::Result<Value> {
        let (req, _reply) = crate::control::ControlRequest::new(method, params);
        let now = self.ctx.input(|i| i.time);
        let reply = match crate::control::handle(self.app, &self.ctx, &req, now) {
            crate::control::Outcome::Done(v) => v,
            crate::control::Outcome::AwaitJobs(_) => return Ok(json!({"started": "running in the background; get_state shows the jobs"})),
            _ => return Err(Error::App("that needs the window itself; the person has to do it".into())),
        };
        if reply.get("ok").and_then(Value::as_bool) == Some(true) {
            Ok(reply.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(Error::App(reply.get("error").and_then(Value::as_str).unwrap_or("the command failed").to_string()))
        }
    }
}

/// Why `command` may not run, if it may not.
fn refusal(command: &str) -> Option<String> {
    let allowed = command == "engine.batch" || (ALLOWED.iter().any(|p| command.starts_with(p)) && !REFUSED.contains(&command));
    (!allowed).then(|| format!("`{command}` is not available to the assistant: it works on the open project only"))
}

/// Why one of the steps of a batch may not run. Batches can nest; a deeply nested one is refused.
fn refused_steps(steps: &Value, depth: usize) -> Option<String> {
    let parsed;
    let steps = match steps {
        Value::String(text) => match serde_json::from_str::<Value>(text) {
            Ok(v) => {
                parsed = v;
                &parsed
            }
            Err(e) => return Some(format!("`steps` is not JSON: {e}")),
        },
        v => v,
    };
    let Some(steps) = steps.as_array() else { return Some("`steps` must be a list".into()) };
    steps.iter().find_map(|step| {
        let command = step.get("command").or_else(|| step.get("id")).and_then(Value::as_str).unwrap_or("");
        refused_command(command, step.get("params"), depth)
    })
}

fn refused_command(command: &str, params: Option<&Value>, depth: usize) -> Option<String> {
    if command == "engine.batch" {
        if depth >= 4 {
            return Some("batches are nested too deeply".into());
        }
        return refused_steps(params.and_then(|p| p.get("steps")).unwrap_or(&Value::Null), depth + 1);
    }
    refusal(command)
}

/// Why this tool call may not run, if it may not.
fn refused_call(tool: &str, input: &Value) -> Option<String> {
    match tool {
        "execute_command" => {
            let command = input.get("command").or_else(|| input.get("id")).and_then(Value::as_str)?;
            let params = input.get("params");
            let parsed = params.and_then(Value::as_str).and_then(|t| serde_json::from_str::<Value>(t).ok());
            refused_command(command, parsed.as_ref().or(params), 0)
        }
        "batch" => refused_steps(input.get("steps").unwrap_or(&Value::Null), 0),
        "render_frame" => input.get("path").is_some().then(|| "the assistant does not write files".into()),
        _ => None,
    }
}

/// The MCP server's definitions of the shared tools, in the assistant's shape.
fn shared_specs() -> Vec<ToolSpec> {
    SHARED_TOOLS
        .iter()
        .filter_map(|name| {
            let def = tools::find(name)?;
            let descriptor = def.descriptor();
            let mut schema = def.input_schema();
            let mut description = def.description.to_string();
            if *name == "render_frame" {
                if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
                    properties.remove("path");
                }
                description =
                    "Look at a composition frame (default: the active composition at the current time) as a picture, longest side `max_side` (default 960)."
                        .into();
            }
            let read_only = *name == "render_frame" || descriptor.pointer("/annotations/readOnlyHint").and_then(Value::as_bool).unwrap_or(false);
            Some(ToolSpec { name: (*name).into(), description, schema, read_only, visual: *name == "render_frame" })
        })
        .collect()
}

/// The assistant's hands: the MCP server's tools on the app.
pub(crate) struct Hands<'a> {
    app: &'a mut PulsoApp,
    ctx: Context,
    lang: Lang,
}

impl Hands<'_> {
    /// Runs one of the MCP server's tools.
    fn shared(&mut self, tool: &str, input: &Value) -> Result<Reply, String> {
        if !SHARED_TOOLS.contains(&tool) {
            return Err(format!("there is no tool called `{tool}`"));
        }
        if let Some(why) = refused_call(tool, input) {
            return Err(why);
        }
        let mut backend = Backend::linked(Window { app: &mut *self.app, ctx: self.ctx.clone() });
        backend.confine(Confinement::new(&[], &[]).map_err(|e| e.to_string())?);
        tools::run(&mut backend, tool, input).map_err(|e| e.to_string())
    }

    /// The answer as data.
    fn data(&mut self, tool: &str, input: &Value) -> Result<Value, String> {
        match self.shared(tool, input)? {
            Reply::Json(v) => Ok(v),
            Reply::Image { info, .. } => Ok(info),
        }
    }
}

impl Host for Hands<'_> {
    fn app_name(&self) -> &str {
        "Pulso"
    }

    fn guide(&self) -> String {
        GUIDE.into()
    }

    fn context(&mut self) -> Result<Value, String> {
        Ok(json!({"project": self.data("get_project", &json!({}))?}))
    }

    fn tools(&self) -> Vec<ToolSpec> {
        shared_specs()
    }

    fn call(&mut self, tool: &str, input: &Value) -> Result<Value, String> {
        self.data(tool, input)
    }

    fn call_rich(&mut self, tool: &str, input: &Value) -> Result<ToolOutput, String> {
        match self.shared(tool, input)? {
            Reply::Json(v) => Ok(v.into()),
            Reply::Image { png, info } => {
                let mut out = ToolOutput::from(info);
                out.images.push(Image::png(&png));
                Ok(out)
            }
        }
    }

    fn describe(&self, tool: &str, input: &Value) -> Option<String> {
        let es = self.lang == Lang::Spanish;
        let command = input.get("command").and_then(Value::as_str).unwrap_or("");
        let (english, spanish) = match tool {
            "execute_command" => return Some(if es { format!("Ejecutar {command}") } else { format!("Run {command}") }),
            "batch" => ("Make several changes", "Hacer varios cambios"),
            "get_project" | "get_comp" | "get_layer" | "get_property" | "get_state" => ("Read the project", "Leer el proyecto"),
            "set_property" => ("Change a property", "Cambiar una propiedad"),
            "add_keyframe" => ("Animate a property", "Animar una propiedad"),
            "add_effect" => ("Add an effect", "Añadir un efecto"),
            "render_frame" => ("Look at the frame", "Mirar el fotograma"),
            "list_commands" | "describe_command" => ("Look up commands", "Buscar órdenes"),
            "list_effects" => ("Look up effects", "Buscar efectos"),
            "list_fonts" => ("Look up fonts", "Buscar tipos de letra"),
            _ => return None,
        };
        Some(if es { spanish } else { english }.into())
    }

    fn suggestions(&self, lang: Lang) -> Vec<String> {
        let all: [&str; 4] = match lang {
            Lang::Spanish => [
                "Crea una intro de 5 segundos con un título que aparece",
                "Anima un logotipo con formas que se dibujan",
                "Haz un rótulo para el nombre de una persona entrevistada",
                "Revisa la animación y suaviza los movimientos",
            ],
            Lang::English => [
                "Make a 5-second intro with a title that fades in",
                "Animate a logo with shapes that draw themselves",
                "Make a lower third for an interviewee's name",
                "Check the animation and ease the motion",
            ],
        };
        all.iter().map(ToString::to_string).collect()
    }

    fn undo_depth(&mut self) -> usize {
        self.app.session.history.undo.len()
    }

    fn undo(&mut self, steps: usize) -> Result<(), String> {
        for _ in 0..steps {
            if self.app.session.history.undo.is_empty() {
                return Err("the undo history does not go back that far".into());
            }
            self.app.session.execute("edit.undo", json!({})).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

impl PulsoApp {
    /// Turn on the assistant (the desktop host does).
    pub fn enable_assistant(&mut self) {
        self.assistant_rt.wanted = true;
    }

    /// Use this assistant instead of one with the person's saved choices.
    pub fn set_assistant(&mut self, assistant: Assistant) {
        self.assistant_rt.assistant = Some(assistant);
    }

    /// Whether this window has an assistant to set up (the desktop's, once it is made).
    pub(crate) fn has_assistant(&self) -> bool {
        self.assistant_rt.assistant.is_some()
    }

    fn assistant_lang(&self) -> Lang {
        Lang::from_code(crate::i18n::language(self))
    }

    /// Whether the window offers the chat: the person did not turn it off.
    pub(crate) fn assistant_offered(&self) -> bool {
        self.assistant_rt.assistant.as_ref().is_some_and(|a| a.settings.enabled)
    }

    /// Whether the chat is open.
    pub(crate) fn assistant_open(&self) -> bool {
        self.assistant_offered() && self.assistant_rt.assistant.as_ref().is_some_and(|a| a.open)
    }

    /// Runs `f` with the assistant and its hands on the app. The assistant lives in the app and its
    /// host borrows the app, so it is taken out for the duration.
    fn with_assistant<R>(&mut self, ctx: &Context, f: impl FnOnce(&mut Assistant, &mut Hands) -> R) -> Option<R> {
        let mut assistant = self.assistant_rt.assistant.take()?;
        let lang = self.assistant_lang();
        assistant.lang = lang;
        let mut hands = Hands { app: self, ctx: ctx.clone(), lang };
        let result = f(&mut assistant, &mut hands);
        self.assistant_rt.assistant = Some(assistant);
        Some(result)
    }

    /// Once a frame, also while the window is hidden: makes the assistant when it is wanted, runs
    /// the model's pending tool calls, moves its answer along and answers the person's own agents.
    /// It waits while a dialog or a drag is changing the project, so a tool call never lands in the
    /// middle of the person's own edit.
    pub(crate) fn tick_assistant(&mut self, ctx: &Context) {
        if self.assistant_rt.wanted && self.assistant_rt.assistant.is_none() {
            let wake = {
                let ctx = ctx.clone();
                Arc::new(move || {
                    ctx.request_repaint();
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
                })
            };
            self.assistant_rt.assistant = Some(Assistant::for_app("pulso", wake).reachable_as("pulso", env!("CARGO_PKG_VERSION")));
        }
        let busy = self.dialog.is_some() || ctx.input(|i| i.pointer.any_down());
        if !busy && self.with_assistant(ctx, |a, hands| a.poll(hands)).unwrap_or(false) {
            ctx.request_repaint();
        }
    }

    /// The header's button, which opens and closes the chat.
    pub(crate) fn assistant_button(&mut self, ui: &mut egui::Ui, side: f32) {
        let look = self.assistant_look();
        let label = crate::i18n::tr("Assistant").to_string();
        let lang = self.assistant_lang();
        let Some(a) = self.assistant_rt.assistant.as_mut() else { return };
        a.lang = lang;
        let response = nodalia_assistant::ui::button_sized(ui, &look, a, side).on_hover_text(label);
        self.auto.add("header.assistant", response.rect, "Assistant");
    }

    /// The chat in `rect`, at the window's right edge, beside the panels.
    pub(crate) fn assistant_panel(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let look = self.assistant_look();
        let ctx = ui.ctx().clone();
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("assistant-panel").max_rect(rect));
        let outcome = self.with_assistant(&ctx, |a, hands| nodalia_assistant::ui::panel(&mut child, &look, a, hands));
        if outcome.is_some_and(|o| o.open_preferences) {
            crate::panels::settings::open(self, PAGE);
        }
    }

    /// The Assistant page of Settings. Its choices are the suite's, kept as they are made.
    pub(crate) fn assistant_preferences(&mut self, ui: &mut egui::Ui) {
        let look = self.assistant_look();
        let lang = self.assistant_lang();
        if let Some(a) = self.assistant_rt.assistant.as_mut() {
            a.lang = lang;
            nodalia_assistant::ui::preferences_page(ui, &look, a, "Pulso");
        }
    }

    /// Pulso's colours and faces, in the shape the suite's components take.
    fn assistant_look(&self) -> nodalia_theme::office::Look {
        let suite = self.tokens.creator();
        nodalia_theme::office::Look::new(suite.palette).with_bold(suite.strong)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    fn app() -> (PulsoApp, Context) {
        let mut app = PulsoApp::new(pulso_engine::Session::new());
        app.set_assistant(Assistant::with_settings(Default::default(), Arc::new(|| {})));
        (app, Context::default())
    }

    #[test]
    fn a_tool_makes_a_composition_animates_it_and_shows_it() {
        let (mut app, ctx) = app();
        let shown = app
            .with_assistant(&ctx, |_, hands| {
                Host::call(hands, "execute_command", &json!({"command": "comp.new", "params": {"name": "Intro", "width": 640, "height": 360, "duration": 3}}))
                    .expect("a comp");
                Host::call(hands, "execute_command", &json!({"command": "layer.newText", "params": {"text": "Hola"}})).expect("a title");
                Host::call(hands, "add_keyframe", &json!({"layer": "#1", "path": "transform/opacity", "time": 0, "value": 0})).expect("a key");
                hands.call_rich("render_frame", &json!({"max_side": 320}))
            })
            .expect("an assistant")
            .expect("the frame draws");
        assert_eq!(shown.images.len(), 1);
    }

    #[test]
    fn each_change_is_an_undo_step_the_assistant_can_take_back() {
        let (mut app, ctx) = app();
        app.with_assistant(&ctx, |_, hands| {
            Host::call(hands, "execute_command", &json!({"command": "comp.new", "params": {"name": "A"}})).expect("a comp");
            let before = hands.undo_depth();
            Host::call(hands, "batch", &json!({"steps": [{"command": "layer.newSolid", "params": {"color": "#3366ff"}}, {"command": "layer.newNull"}]}))
                .expect("two layers");
            let steps = hands.undo_depth() - before;
            assert_eq!(steps, 1);
            hands.undo(steps).expect("it goes back");
            assert_eq!(hands.undo_depth(), before);
        });
    }

    #[test]
    fn files_scripts_settings_and_the_window_are_refused() {
        let (mut app, ctx) = app();
        app.with_assistant(&ctx, |_, hands| {
            let path = "/nonexistent/pulso-assistant.pulso";
            for command in ["file.save", "file.newProject", "file.import", "script.run", "prefs.set", "app.quit", "edit.undo", "comp.saveFrameAs"] {
                let got = Host::call(hands, "execute_command", &json!({"command": command, "params": {"path": path}}));
                assert!(got.as_ref().is_err_and(|e| e.contains("not available")), "{command}: {got:?}");
            }
            for steps in [
                json!([{"command": "file.save"}]),
                json!([{"command": "engine.batch", "params": {"steps": [{"command": "file.open"}]}}]),
                json!("[{\"command\":\"file.open\"}]"),
            ] {
                assert!(Host::call(hands, "batch", &json!({"steps": steps})).is_err(), "{steps}");
            }
            assert!(Host::call(hands, "render_frame", &json!({"path": path})).is_err());
            for tool in ["open_project", "save_project", "run_script", "screenshot", "control", "ui_click", "undo"] {
                assert!(Host::call(hands, tool, &json!({})).is_err(), "{tool}");
            }
        });
    }

    #[test]
    fn settings_opens_on_the_assistant_page() {
        let (mut app, ctx) = app();
        crate::menus::invoke(&mut app, &ctx, "app.settings", json!({"page": "assistant"})).expect("settings open");
        assert_eq!(app.dialog_state.settings_page, PAGE);
    }

    #[test]
    fn every_shared_tool_exists() {
        assert_eq!(shared_specs().len(), SHARED_TOOLS.len());
    }
}
