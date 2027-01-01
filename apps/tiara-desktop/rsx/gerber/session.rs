use dioxus::prelude::*;
use futures_util::future::{AbortHandle, abortable};
use serde::Serialize;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use super::{Command, Feedback, Navigation, Panel, Snapshot, canvas::Stack, render};

#[derive(Serialize)]
#[serde(tag = "type")]
enum HostCommand {
    StageReadyEvent,
    StateEvent { value: String },
    EditCommand { index: isize },
    ExportCommand { index: usize },
    CloseCommand,
    FocusConfirmationCommand,
    FocusExportCommand,
}

fn emit(host: &js_sys::Function, command: &HostCommand) {
    let json = serde_json::to_string(command).unwrap_throw();
    host.call1(&JsValue::NULL, &json.into()).unwrap_throw();
}

struct Model {
    view: Snapshot,
    stack: Stack,
    zoom_step: f64,
    opacity: f64,
}

impl Model {
    fn new(title: String, panel: Panel, zoom_step: f64, opacity: f64) -> Self {
        Self {
            view: Snapshot {
                title,
                layers: Vec::new(),
                panel,
                navigation: Navigation::default(),
                extent: None,
                editable: false,
                job: false,
                exporting: None,
            },
            stack: Stack::default(),
            zoom_step,
            opacity,
        }
    }

    fn paint(&mut self) -> Result<(), JsValue> {
        self.stack.paint(
            self.view.navigation.mapping,
            &self.view.panel.visible,
            self.opacity,
        )
    }

    fn persist(&self) -> HostCommand {
        HostCommand::StateEvent {
            value: serde_json::to_string(&self.view.panel).unwrap_throw(),
        }
    }

    fn apply(&mut self, command: Command) -> Vec<HostCommand> {
        let view = &mut self.view;
        let panel = &mut view.panel;
        let nav = &mut view.navigation;
        let mut effects = Vec::new();
        match command {
            Command::StageReady => return vec![HostCommand::StageReadyEvent],
            Command::Press { id, client } => {
                nav.start(id, client);
                return effects;
            }
            Command::Release(id) => {
                nav.end(Some(id));
                return effects;
            }
            Command::Leave => {
                nav.leave();
                return effects;
            }
            Command::Track { id, client, local } => {
                if !nav.track(&mut panel.camera, id, client, local) {
                    return effects;
                }
            }
            Command::ShowAll => panel.visible.fill(true),
            Command::Toggle { index, checked } => {
                if let Some(flag) = panel.visible.get_mut(index) {
                    *flag = checked;
                }
            }
            Command::Solo { index } => {
                panel.visible.fill(false);
                if let Some(flag) = panel.visible.get_mut(index) {
                    *flag = true;
                }
            }
            Command::ZoomIn => nav.zoom(&mut panel.camera, self.zoom_step, None),
            Command::ZoomOut => nav.zoom(&mut panel.camera, self.zoom_step.recip(), None),
            Command::Wheel { steps, at } => {
                nav.zoom(&mut panel.camera, self.zoom_step.powf(steps), Some(at));
            }
            Command::Fit => nav.reset(&mut panel.camera),
            Command::Pan(by) => nav.pan(&mut panel.camera, by),
            _ if view.exporting.is_some() => return effects,
            Command::Edit { index } => return vec![HostCommand::EditCommand { index }],
            Command::Choose { value } => {
                panel.choice = value;
                panel.feedback = None;
            }
            Command::Confirm { index } => {
                panel.feedback = None;
                panel.confirming = Some(index);
                effects.push(HostCommand::FocusConfirmationCommand);
            }
            Command::Export => {
                let Some(index) = panel.confirming else {
                    return effects;
                };
                let Some(layer) = view.layers.get(index) else {
                    return effects;
                };
                // Hold the original filename and close the double-click window
                // before the host opens its native save dialog.
                view.exporting = Some(layer.name.clone());
                panel.feedback = None;
                return vec![HostCommand::ExportCommand { index }];
            }
            Command::Escape if panel.confirming.is_none() => {
                return vec![HostCommand::CloseCommand];
            }
            Command::Escape | Command::Cancel => {
                panel.confirming = None;
                effects.push(HostCommand::FocusExportCommand);
            }
            Command::Close => return vec![HostCommand::CloseCommand],
        }
        self.paint().unwrap_throw();
        effects.push(self.persist());
        effects
    }

    fn complete(&mut self, saved: Option<String>, error: Option<String>) -> Option<HostCommand> {
        let name = self.view.exporting.take()?;
        let (kind, text) = match (saved, error) {
            (_, Some(reason)) => ("error", format!("Could not export {name}: {reason}")),
            (Some(path), _) => ("saved", format!("Exported {name} as {path}.")),
            _ => (
                "cancelled",
                format!("Export cancelled. No file was written for {name}."),
            ),
        };
        self.view.panel.feedback = Some(Feedback {
            kind: kind.into(),
            text,
        });
        self.view.panel.confirming = None;
        Some(self.persist())
    }
}

fn dispatch(mut state: Signal<Model>, host: &js_sys::Function, command: Command) {
    // Drop the signal write guard before calling the native adapter. Its reply
    // can trigger another render synchronously.
    let effects = state.write().apply(command);
    for effect in &effects {
        emit(host, effect);
    }
}

fn viewer(host: js_sys::Function) -> Element {
    let state = use_context::<Signal<Model>>();
    let send = use_callback(move |command| dispatch(state, &host, command));
    render(&state.read().view, send)
}

/// Keep paths, surfaces and viewer state in the Dioxus root. Only the small
/// serializable panel state accompanies a transfer to another window.
#[wasm_bindgen]
pub struct GerberSession {
    state: Signal<Model>,
    task: AbortHandle,
    host: js_sys::Function,
}

#[wasm_bindgen]
impl GerberSession {
    #[wasm_bindgen(constructor)]
    pub fn new(
        root: web_sys::Element,
        title: String,
        saved: &str,
        host: js_sys::Function,
        zoom_step: f64,
        opacity: f64,
    ) -> Self {
        let panel = serde_json::from_str(saved).unwrap_or_default();
        let model = Model::new(title, panel, zoom_step, opacity);
        let dom = VirtualDom::new_with_props(viewer, host.clone());
        let state = dom.in_scope(ScopeId::ROOT, || Signal::new(model));
        let config = dioxus_web::Config::new().rootelement(root);
        let (render, task) = abortable(dioxus_web::run(dom.with_root_context(state), config));
        wasm_bindgen_futures::spawn_local(async move {
            let _ = render.await;
        });
        Self { state, task, host }
    }

    pub fn layers(&mut self, layers: &js_sys::Array) -> Result<(), JsValue> {
        let mut model = self.state.write();
        let (summaries, extent) = model.stack.replace(layers)?;
        model.view.panel.visible.resize(summaries.len(), true);
        model.view.layers = summaries;
        model.view.extent = extent;
        Ok(())
    }

    pub fn configure(&mut self, editable: bool, job: bool) {
        let mut model = self.state.write();
        model.view.editable = editable;
        model.view.job = job;
    }

    pub fn resize(&mut self, canvas: HtmlCanvasElement, ratio: f64) -> Result<(), JsValue> {
        let mut model = self.state.write();
        let view = &mut model.view;
        view.navigation
            .measure(view.extent, &canvas, ratio, view.panel.camera)?;
        model.stack.attach(canvas);
        model.paint()
    }

    pub fn deactivate(&mut self, hidden: bool) {
        let mut model = self.state.write();
        model.view.navigation.end(None);
        model.view.navigation.leave();
        if hidden {
            model.stack.hide();
        }
    }

    pub fn finish(&mut self, saved: Option<String>, error: Option<String>) {
        let persisted = self.state.write().complete(saved, error);
        if let Some(command) = persisted {
            emit(&self.host, &command);
            emit(&self.host, &HostCommand::FocusExportCommand);
        }
    }

    pub fn close(&self) {
        dispatch(self.state, &self.host, Command::Close);
    }

    pub fn key(&self, event: &web_sys::KeyboardEvent) {
        if event.is_composing() {
            return;
        }
        let key = event.key();
        if key == "Escape" {
            event.prevent_default();
            if !event.repeat() {
                dispatch(self.state, &self.host, Command::Escape);
            }
        } else if key == "F5"
            || ((event.ctrl_key() || event.meta_key())
                && matches!(
                    key.to_ascii_lowercase().as_str(),
                    "n" | "o" | "p" | "r" | "s" | "w"
                ))
        {
            event.prevent_default();
        }
    }
}

impl Drop for GerberSession {
    fn drop(&mut self) {
        self.task.abort();
    }
}
