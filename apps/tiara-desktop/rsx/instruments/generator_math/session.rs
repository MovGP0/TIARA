use super::super::Command;
use super::{counter, coupling, edit, parse};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

mod snapshot;

#[derive(Deserialize)]
enum GeneratorEvent {
    Panel(Command),
    Links(Value),
    Counter(Value),
    Sync(Value),
    Controls(Value),
}

#[derive(Deserialize)]
struct DispatchCommand {
    event: GeneratorEvent,
    settings: Value,
    enabled: Option<[bool; 2]>,
}

enum Pending {
    Patch(usize),
    Entry(usize),
    Auxiliary,
    Track,
    Copy(bool),
    Trigger,
    Reset,
    Transient,
}

impl Pending {
    const fn optimistic(&self) -> bool {
        matches!(self, Self::Patch(_) | Self::Auxiliary)
    }
}

#[derive(Default)]
#[wasm_bindgen]
pub struct GeneratorSession {
    selected: usize,
    sync: Option<usize>,
    draft: Option<Value>,
    revision: u32,
    retry: u32,
    sequence: u32,
    pending: BTreeMap<u32, Pending>,
    error: String,
}

fn tracking(settings: &Value) -> bool {
    matches!(settings["track"].as_str(), Some("normal" | "invert"))
}

const AXES: [&str; 3] = ["frequency", "amplitude", "phase"];

fn coupled(settings: &Value) -> bool {
    AXES.iter()
        .any(|axis| settings["coupling"][*axis]["enabled"] == true)
}

fn count(wave: &Value) -> Result<u32, JsError> {
    Ok(u32::try_from(
        wave["samples"].as_array().map_or(0, Vec::len),
    )?)
}

fn or_default(value: &Value, default: fn() -> Value) -> Value {
    if value.is_null() {
        default()
    } else {
        value.clone()
    }
}

fn apply(settings: &mut Value, key: &Value, selected: usize) -> Result<(), JsError> {
    if let Some(sync) = key.get("syncPatch") {
        settings["syncOutputs"] = edit::sync(edit::SyncCommand {
            outputs: Option::deserialize(&settings["syncOutputs"])?,
            channel: usize::deserialize(&sync["channel"])?,
            patch: Deserialize::deserialize(&sync["patch"])?,
        });
    } else if let Some(counter_patch) = key.get("counterPatch") {
        edit::merge(
            &mut settings["counter"],
            counter,
            Some(counter_patch.clone()),
        );
    } else if let Some(link) = key.get("couple") {
        let mut next = or_default(&settings["coupling"], coupling);
        next[<&str>::deserialize(&link["axis"])?] = link["relation"].clone();
        settings["coupling"] = next;
    } else {
        let wave = &mut settings["channels"][selected];
        let mut changed = wave.clone();
        if let Some(samples) = key["patch"].get("samples") {
            changed["samples"] = samples.clone();
        }
        *wave = edit::apply(edit::EditCommand {
            points: count(&changed)?,
            wave: serde_json::from_value(changed)?,
            patch: Deserialize::deserialize(&key["patch"])?,
        })?;
    }
    Ok(())
}

impl GeneratorSession {
    fn editing(&self) -> bool {
        self.pending.values().any(Pending::optimistic)
    }

    fn has_edit(&self, selected: usize, linked: bool) -> bool {
        self.pending.values().any(|item| match item {
            Pending::Entry(index) | Pending::Patch(index) => linked || *index == selected,
            Pending::Auxiliary => linked,
            _ => false,
        })
    }

    fn controls(
        &self,
        mut value: Value,
        selected: usize,
        linked: bool,
    ) -> Option<(Value, Pending)> {
        let channel = selected + 1;
        let pending = self.has_edit(selected, linked);
        let patch = if let Some(action) = value.get("timing") {
            if let Some(key) = action.get("fire") {
                return Some((key.clone(), Pending::Trigger));
            }
            if let Some(reapply) = action.get("reapply") {
                if !pending {
                    return None;
                }
                reapply.clone()
            } else {
                action["change"].clone()
            }
        } else if let Some(sum) = value.get("sumEdit") {
            json!({"sum":sum})
        } else if let Some(adjust) = value.get("adjust") {
            adjust.clone()
        } else if let Some(repeat) = value.get("repeat") {
            if !pending {
                return None;
            }
            repeat.clone()
        } else if let Some(entry) = value.get("enter").or_else(|| value.get("reapply")) {
            if !pending && value.get("reapply").is_some() {
                return None;
            }
            return Some((
                json!({"entry":{"channel":channel,"value":entry}}),
                Pending::Entry(selected),
            ));
        } else {
            if !value["sampleRateHz"].is_null() {
                value["mode"] = json!("continuous");
            }
            value
        };
        Some((
            json!({"channel":channel,"patch":patch}),
            Pending::Patch(selected),
        ))
    }

    fn route(
        &mut self,
        event: GeneratorEvent,
        selected: usize,
        linked: bool,
        enabled: [bool; 2],
    ) -> Option<(Value, Pending)> {
        Some(match event {
            GeneratorEvent::Panel(command) => match command {
                Command::Select(index) => {
                    self.selected = index;
                    return None;
                }
                Command::Retry => {
                    self.retry += 1;
                    return None;
                }
                Command::Output(index) => (
                    json!({"output":{"channel":index+1,"enabled":!enabled[index]}}),
                    Pending::Transient,
                ),
                Command::Sync => (json!("sync"), Pending::Transient),
                Command::Reset => (json!("reset"), Pending::Reset),
            },
            GeneratorEvent::Links(value) => {
                let kind = value.get("copy").map_or_else(
                    || {
                        if value.get("track").is_some() {
                            Pending::Track
                        } else {
                            Pending::Auxiliary
                        }
                    },
                    |copy| Pending::Copy(copy["from"] != selected + 1),
                );
                (value, kind)
            }
            GeneratorEvent::Counter(value) => {
                if let Some(patch) = value.get("reapply") {
                    if !self.editing() {
                        return None;
                    }
                    (json!({"counterPatch":patch}), Pending::Auxiliary)
                } else if value.get("counterPatch").is_some() {
                    (value, Pending::Auxiliary)
                } else {
                    (value, Pending::Transient)
                }
            }
            GeneratorEvent::Sync(value) => {
                if let Some(channel) = value.get("select") {
                    let next = usize::deserialize(channel).ok()?;
                    self.sync = (self.sync != Some(next)).then_some(next);
                    return None;
                }
                if value.get("reapply").is_some() && !self.editing() {
                    return None;
                }
                let patch = value.get("patch").unwrap_or_else(|| &value["reapply"]);
                (
                    json!({"syncPatch":{"channel":self.sync.unwrap_or(1),"patch":patch}}),
                    Pending::Auxiliary,
                )
            }
            GeneratorEvent::Controls(value) => return self.controls(value, selected, linked),
        })
    }
}

#[wasm_bindgen]
impl GeneratorSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[wasm_bindgen(getter)]
    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen exports cannot be const"
    )]
    pub fn retry(&self) -> u32 {
        self.retry
    }

    pub fn clear_error(&mut self) {
        self.error.clear();
    }

    pub fn snapshot(&self, query: &str) -> Result<String, JsError> {
        snapshot::render(self, &parse(query)?)
    }

    pub fn dispatch(&mut self, query: &str) -> Result<Option<String>, JsError> {
        let DispatchCommand {
            event,
            settings,
            enabled,
        } = parse(query)?;
        let base = self.draft.as_ref().unwrap_or(&settings);
        let selected = if tracking(base) { 0 } else { self.selected };
        let linked = coupled(base);
        let Some((key, kind)) = self.route(event, selected, linked, enabled.unwrap_or_default())
        else {
            return Ok(None);
        };
        if kind.optimistic() {
            let next = self.draft.get_or_insert(settings);
            apply(next, &key, selected)?;
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.pending.insert(self.sequence, kind);
        Ok(Some(json!({"id":self.sequence,"key":key}).to_string()))
    }

    pub fn finish(&mut self, id: u32, error: Option<String>) -> bool {
        let Some(kind) = self.pending.remove(&id) else {
            return false;
        };
        if kind.optimistic() && !self.editing() {
            self.draft = None;
        }
        if let Some(message) = error {
            self.error = message;
            return false;
        }
        self.error.clear();
        match kind {
            Pending::Track => self.selected = 0,
            Pending::Copy(true) => self.revision += 1,
            Pending::Transient | Pending::Trigger => return false,
            _ => {}
        }
        true
    }
}
