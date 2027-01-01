use super::{
    Fields, Panel, Press, Reply, Stream, StreamCommand, bind, device, error, same_target, target,
};
use js_sys::{Array, Object};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

impl Stream {
    pub(super) async fn apply(&self, press: &Press) {
        let result = self.execute(press).await;
        let (callback, value) = match result {
            Ok(value) => (&press.resolve, value),
            Err(reason) => (&press.reject, reason),
        };
        let _ = callback.call1(&JsValue::UNDEFINED, &value);
    }

    fn current(&self, press: &Press) -> bool {
        self.panel(&press.panel.key)
            .is_some_and(|p| Rc::ptr_eq(&p, &press.panel))
    }

    async fn execute(&self, press: &Press) -> Reply {
        use StreamCommand as Key;
        let panel = &press.panel;
        let binding = self
            .binding(&panel.key)
            .filter(|_| self.current(press))
            .ok_or_else(|| error("Meter disconnected."))?;
        let instance = &binding.instance;
        let control = &press.control;
        let action = record!("target":target(&self.status())?,"instance":instance);
        let mut kind = String::new();
        let mut send = true;
        match press.command {
            Key::Power | Key::Bench => {
                let power = press.command == Key::Power;
                kind = panel
                    .settings
                    .field(if power { "power" } else { "bench" })
                    .text("device");
                if kind.is_empty() {
                    return Err(error(if power {
                        "Power instrument disconnected."
                    } else {
                        "Instrument disconnected."
                    }));
                }
                if power && !control.field("clockPaused").is_undefined() {
                    self.pause(press).await?;
                    send = false;
                } else if power && !control.field("advancePs").is_undefined() {
                    if !self.paused.get() {
                        return Err(error("Pause the DC clock before stepping."));
                    }
                    action.put("type", "advancePower");
                    action.put("deltaPs", control.field("advancePs"));
                } else if !power && control == "sweep" {
                    action.put("type", "acquire");
                } else {
                    action.put("type", &kind);
                    action.put("control", control);
                }
            }
            Key::Trigger => {
                action.put("type", "meterTrigger");
                action.put("arm", control);
            }
            Key::Hold => {
                action.put("type", "hold");
                action.put("channel", press.channel);
                action.put("hold", control);
            }
            Key::Generator => {
                action.put("type", "generator");
                action.put("control", self.generator_control(panel, control)?);
            }
            Key::Scope | Key::QuickStatistics | Key::Statistics | Key::Lcr => {
                let name = match press.command {
                    Key::Scope => "scope",
                    Key::QuickStatistics => "quickStatistics",
                    Key::Statistics => "meterStatistics",
                    _ => "lcr",
                };
                action.put("type", name);
                action.put("control", control);
                if matches!(press.command, Key::Lcr | Key::QuickStatistics) {
                    action.put("channel", press.channel);
                }
            }
        }
        if send {
            self.command(&action).await?;
        }
        let device = device(&self.status(), instance);
        self.acknowledge(press, &device, &kind)
    }

    async fn pause(&self, press: &Press) -> Reply<()> {
        // Drain the worker's accepted point before a one-tick manual step.
        if let Some(pending) = &press.pending {
            let reply = JsFuture::from(pending.clone()).await?;
            let status = reply.field("status");
            if reply.field("type") == "status"
                && same_target(&status, &self.status())
                && status.field("owner") == self.owner
            {
                self.state.borrow_mut().status = status;
            }
        }
        self.paused
            .set(press.control.field("clockPaused").is_truthy());
        Ok(())
    }

    fn generator_control(&self, panel: &Panel, control: &JsValue) -> Reply {
        let settings = panel.cache.field("generator").field("settings");
        for patch in ["counterPatch", "syncPatch", "patch"] {
            let value = control.field(patch);
            if value.is_falsy() {
                continue;
            }
            if settings.is_falsy() {
                return Err(error("Missing generator settings."));
            }
            return match patch {
                "counterPatch" => {
                    let mut counter = settings.field("counter");
                    if counter.is_falsy() {
                        counter = self.helpers.field("defaultCounter");
                    }
                    let merged = Object::try_assign(
                        &counter.copy_fields().unchecked_into::<Object>(),
                        value.unchecked_ref(),
                    )?;
                    Ok(record!("counterSettings":merged))
                }
                "syncPatch" => {
                    let channel = value.field("channel");
                    let outputs = self.helper("editSyncOutput").call2(
                        &JsValue::UNDEFINED,
                        &settings,
                        &value,
                    )?;
                    let output = outputs.field(if channel == 1 { "0" } else { "1" });
                    Ok(record!("syncOutput":record!("channel":channel,"output":output)))
                }
                _ => Ok(
                    record!("settings":self.helper("editGenerator").call2(&JsValue::UNDEFINED,&settings,control)?),
                ),
            };
        }
        Ok(control.clone())
    }

    fn acknowledge(&self, press: &Press, device: &JsValue, kind: &str) -> Reply {
        use StreamCommand as Key;
        let panel = &press.panel;
        let channel = || {
            device
                .items("channels")
                .iter()
                .find(|c| c.field("number") == press.channel)
                .unwrap_or_default()
        };
        let meter = device.field("meter");
        let (valid, message) = match press.command {
            Key::Trigger => (
                meter.field("schedule").field("armed") == press.control,
                "Cannot change this meter trigger.",
            ),
            Key::QuickStatistics => {
                let sample = device
                    .items("quick")
                    .iter()
                    .find(|v| v.field("channel") == press.channel)
                    .unwrap_or_default();
                (
                    matches!(sample.text("type").as_str(), "voltmeter" | "ammeter")
                        && sample.field("statistics").is_truthy() == (press.control == "cycle"),
                    "Cannot change recording on this meter.",
                )
            }
            Key::Statistics => (
                meter.field("statistics").is_truthy(),
                "Cannot change statistics on this meter.",
            ),
            Key::Hold => {
                let held = if meter.is_truthy() {
                    meter.field("held")
                } else {
                    channel().field("held")
                };
                (held == press.control, "Cannot change Hold on this reading.")
            }
            Key::Lcr => {
                let snapshot = channel().field("lcr");
                if !self.current(press) || snapshot.is_falsy() {
                    return Err(error("Meter binding changed."));
                }
                self.profile(panel, press.channel, &snapshot.field("profile"))?;
                return Ok(snapshot);
            }
            Key::Bench | Key::Power | Key::Generator | Key::Scope => {
                let (name, field, message) = match press.command {
                    Key::Bench => ("bench", kind, "Instrument binding changed."),
                    Key::Power => ("power", kind, "Power binding changed."),
                    Key::Generator => ("generator", "generator", "Generator binding changed."),
                    _ => ("scope", "scope", "Oscilloscope binding changed."),
                };
                let snapshot = device.field(field);
                if !self.current(press) || snapshot.is_falsy() {
                    return Err(error(message));
                }
                self.remember(panel, name, &snapshot)?;
                return Ok(snapshot);
            }
        };
        if valid && self.current(press) {
            Ok(JsValue::UNDEFINED)
        } else {
            Err(error(message))
        }
    }

    pub(super) fn remember(&self, panel: &Panel, name: &str, snapshot: &JsValue) -> Reply<()> {
        let cached = record!("settings":snapshot.field("settings"));
        let fields: &[&str] = match name {
            "power" => &["enabled", "timers", "delayers", "short"],
            "generator" => &["enabled"],
            "scope" => &["mode"],
            _ => {
                cached.put(
                    "running",
                    self.helper("running")
                        .call1(&JsValue::UNDEFINED, snapshot)?,
                );
                &["lfEnabled"]
            }
        };
        for key in fields {
            cached.put(key, snapshot.field(key));
        }
        panel.cache.put(name, cached);
        Ok(())
    }

    fn profile(&self, panel: &Panel, channel: u32, profile: &JsValue) -> Reply<()> {
        let channels = Array::new();
        for item in panel.settings.items("channels").iter() {
            let port = item.field("port");
            if item.field("number") == channel && port.field("type") == "schematicLcr" {
                let next = item.copy_fields();
                let updated = port.copy_fields();
                updated.put("profile", profile);
                next.put("port", updated);
                channels.push(&next);
            } else {
                channels.push(&item);
            }
        }
        panel.settings.put("channels", channels);
        if let Some(bound) = self
            .state
            .borrow_mut()
            .bindings
            .iter_mut()
            .find(|b| b.key == panel.key)
        {
            bound.signature = bind::signature(&panel.settings)?;
        }
        Ok(())
    }
}
