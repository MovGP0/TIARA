use super::{Binding, Fields, Panel, Reply, Stream, error, target};
use js_sys::{Array, JSON};
use wasm_bindgen::prelude::*;

pub(super) fn signature(settings: &JsValue) -> Reply {
    let list = Array::new();
    list.push(&settings.field("channels"));
    list.push(&settings.field("stepPs"));
    list.push(&settings.field("frames"));
    list.push(&settings.field("meter").field("initial"));
    JSON::stringify(&list).map(Into::into)
}

pub(super) fn has(channels: &Array, number: u32) -> bool {
    channels
        .iter()
        .any(|channel| channel.field("number") == number)
}

impl Stream {
    fn add_action(
        &self,
        panel: &Panel,
        prior: Option<&Binding>,
        channels: &Array,
        status: &JsValue,
    ) -> Reply {
        let settings = &panel.settings;
        let action = record!("type":"add","channels":channels,"target":target(status)?);
        if let Some(binding) = prior {
            action.put("type", "update");
            action.put("instance", &binding.instance);
        }
        let meter = settings.field("meter");
        if meter.is_truthy() {
            action.put("type", if prior.is_some() { "meter" } else { "addMeter" });
            action.put("settings", meter.field("initial"));
        } else if prior.is_none() {
            for name in ["bench", "power", "generator", "scope"] {
                let binding = settings.field(name);
                if binding.is_falsy() {
                    continue;
                }
                let kind = match name {
                    "bench" => self
                        .helpers
                        .field("addCommand")
                        .field(&binding.text("device")),
                    "power" if binding.field("device") == "supply" => "addSupply".into(),
                    "power" => "addLoad".into(),
                    "generator" => "addGenerator".into(),
                    _ => "addScope".into(),
                };
                action.put("type", kind);
                let cached = panel.cache.field(name).field("settings");
                action.put(
                    "settings",
                    if cached.is_truthy() {
                        cached
                    } else {
                        binding.field("initial")
                    },
                );
                break;
            }
        }
        Ok(action)
    }

    pub(super) async fn bind(
        &self,
        panel: &Panel,
        channels: &Array,
        status: &JsValue,
    ) -> Reply<()> {
        let prior = self.binding(&panel.key);
        let settings = panel.settings.copy_fields();
        settings.put("channels", channels);
        let signature = signature(&settings)?;
        if prior.as_ref().is_some_and(|b| b.signature == signature) {
            return Ok(());
        }
        let action = self.add_action(panel, prior.as_ref(), channels, status)?;
        let result = self.command(&action).await?;
        let instance = prior
            .as_ref()
            .map_or_else(|| result.field("added"), |b| b.instance.clone());
        if instance.is_falsy() {
            return Err(error("Missing instrument identity."));
        }
        let binding = Binding {
            key: panel.key.clone(),
            instance: instance.clone(),
            signature,
        };
        {
            let bindings = &mut self.state.borrow_mut().bindings;
            if let Some(item) = bindings.iter_mut().find(|b| b.key == panel.key) {
                *item = binding;
            } else {
                bindings.push(binding);
            }
        }
        if prior.is_some() {
            return Ok(());
        }
        let bench = panel.cache.field("bench");
        let kind = settings.field("bench").text("device");
        if bench.is_truthy() && !kind.is_empty() && channels.length() > 0 {
            if bench.field("running").is_truthy() && (kind != "rf" || has(channels, 1)) {
                let control = if kind == "rf" {
                    record!("output":true)
                } else {
                    "run".into()
                };
                self.control(&kind, &instance, &control).await?;
            }
            if kind == "rf" && bench.field("lfEnabled").is_truthy() && has(channels, 2) {
                self.control(&kind, &instance, &record!("lfOutput":true))
                    .await?;
            }
        }
        self.restore_outputs(panel, channels, &instance, status)
            .await?;
        let scope = panel.cache.field("scope");
        if scope.field("mode") == "run" && self.scope_ready(&scope, channels)? {
            self.control("scope", &instance, &"run".into()).await?;
        }
        Ok(())
    }

    pub(super) fn scope_ready(&self, scope: &JsValue, channels: &Array) -> Reply<bool> {
        let settings = scope.field("settings");
        let inputs = self
            .helper("scopeInputs")
            .call2(&JsValue::UNDEFINED, &settings, channels)?;
        Ok(inputs.field("connected").is_truthy()
            && (inputs.field("triggered").is_truthy()
                || settings.field("acquisition").field("mode") == "roll"
                || (scope.field("mode") == "run"
                    && settings.field("trigger").field("auto").is_truthy())))
    }

    pub(super) async fn control(
        &self,
        kind: &str,
        instance: &JsValue,
        control: &JsValue,
    ) -> Reply<()> {
        self.command(&record!("type":kind,"target":target(&self.status())?,
            "instance":instance,"control":control))
            .await?;
        Ok(())
    }

    async fn restore_outputs(
        &self,
        panel: &Panel,
        channels: &Array,
        instance: &JsValue,
        status: &JsValue,
    ) -> Reply<()> {
        let power = panel.cache.field("power");
        let generator = panel.cache.field("generator");
        let device = panel.settings.field("power").text("device");
        let enabled = if generator.is_truthy() {
            generator.items("enabled")
        } else {
            power.items("enabled")
        };
        for channel in 1..=3 {
            if enabled.get(channel - 1).is_falsy() || !has(channels, channel) {
                continue;
            }
            let kind = if device.is_empty() {
                if channel == 3 {
                    continue;
                }
                "generator"
            } else {
                if power.is_falsy()
                    || self
                        .helper("restoreOutput")
                        .call2(&JsValue::UNDEFINED, &power, &(channel - 1).into())?
                        .is_falsy()
                    || (power.field("settings").field("remoteSense").is_truthy()
                        && !has(channels, 2))
                {
                    continue;
                }
                &device
            };
            self.control(
                kind,
                instance,
                &record!("output":record!("channel":channel,"enabled":true)),
            )
            .await?;
            if self.status().field("session") != status.field("session") {
                return Err(error("Output session changed."));
            }
        }
        Ok(())
    }
}
