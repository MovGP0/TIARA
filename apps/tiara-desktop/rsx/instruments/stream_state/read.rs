use super::{Fields, Panel, Reply, Stream, bind, clock, device, error, same_target, target};
use js_sys::{Array, Promise};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

struct Subscription {
    panel: Rc<Panel>,
    device: JsValue,
}

impl Subscription {
    fn has(&self, kind: &str) -> bool {
        self.panel.settings.field(kind).is_truthy()
    }

    fn channels(&self) -> Array {
        self.device.items("channels")
    }

    fn live(&self) -> JsValue {
        record!("state":"live","device":&self.device,"frames":Array::new(),
            "measurements":Array::new(),"ended":false)
    }

    fn supply_running(&self) -> bool {
        if self
            .panel
            .cache
            .field("power")
            .items("enabled")
            .iter()
            .any(|v| v.is_truthy())
        {
            return true;
        }
        let channels = self.channels();
        if channels.length() == 0 {
            return false;
        }
        let supply = self.device.field("supply");
        let settings = supply.field("settings");
        supply.field("recorder").field("running").is_truthy()
            || supply
                .items("delayers")
                .iter()
                .any(|d| d.field("enabled").is_truthy())
            || (settings.field("channels").is_truthy()
                && settings
                    .items("triggers")
                    .iter()
                    .zip(4..)
                    .any(|(line, index)| line.is_truthy() && bind::has(&channels, index)))
    }

    fn publish_frames(&self, frames: &Array, readings: &Array, ended: bool) -> Reply<()> {
        let instance = self.device.field("instance");
        let mine = |values: &Array| -> Array {
            values
                .iter()
                .filter(|v| v.field("instance") == instance)
                .collect()
        };
        let samples: Array = frames
            .iter()
            .map(|frame| {
                record!("atPs":frame.field("atPs"),
            "readings":mine(&frame.items("readings")))
            })
            .collect();
        self.panel.publish(
            &record!("state":"live","device":&self.device,"frames":samples,
            "measurements":mine(readings),"ended":ended),
        )
    }
}

struct Cycle {
    status: JsValue,
    target: JsValue,
    active: Vec<Subscription>,
    meters: Vec<Subscription>,
    waveform: bool,
    power: bool,
    bench: bool,
}

impl Stream {
    pub(super) async fn read(self: &Rc<Self>, version: u32) {
        while version == self.generation.get() {
            match self.sample(version).await {
                Err(reason) => {
                    self.recover(version, &reason).await;
                    return;
                }
                Ok(false) => return,
                Ok(true) => {}
            }
            if version != self.generation.get() {
                return;
            }
            let Ok(delay) = self.helper("delay").call0(&JsValue::UNDEFINED) else {
                return;
            };
            let _ = JsFuture::from(delay.unchecked_into::<Promise>()).await;
        }
    }

    fn subscriptions(&self, status: JsValue) -> Reply<Option<Cycle>> {
        let panels = self.state.borrow().panels.clone();
        let (meters, active): (Vec<_>, Vec<_>) = panels
            .into_iter()
            .filter(|p| !p.rejected.get() && p.connected())
            .filter_map(|panel| {
                let binding = self.binding(&panel.key)?;
                let device = device(&status, &binding.instance);
                device.is_truthy().then_some(Subscription { panel, device })
            })
            .partition(|s| s.has("meter"));
        if meters.is_empty() && active.is_empty() {
            return Ok(None);
        }
        Ok(Some(Cycle {
            waveform: status.field("mode").field("type") == "waveform",
            power: active.iter().any(|s| s.has("power")),
            bench: active.iter().any(|s| s.has("bench")),
            target: target(&status)?,
            status,
            active,
            meters,
        }))
    }

    async fn sample(&self, version: u32) -> Reply<bool> {
        let Some(cycle) = self.subscriptions(self.status())? else {
            return Ok(false);
        };
        let sampler = self.choose(&cycle)?;
        if cycle.power && self.paused.get() {
            return Ok(false);
        }
        if let Some(sub) = sampler {
            let pending = self.request(&record!("type":"acquire","target":&cycle.target,
                "instance":sub.device.field("instance")))?;
            if cycle.power {
                self.state.borrow_mut().power_read = Some(pending.clone());
            }
            let result = JsFuture::from(pending.clone()).await;
            if self
                .state
                .borrow()
                .power_read
                .as_ref()
                .is_some_and(|active| js_sys::Object::is(active, &pending))
            {
                self.state.borrow_mut().power_read = None;
            }
            if version != self.generation.get() {
                return Ok(false);
            }
            let reply = result?;
            let next = reply.field("status");
            if reply.field("type") != "status"
                || next.field("owner") != self.owner
                || !same_target(&next, &cycle.target)
            {
                return Err(error("Unexpected instrument session or revision."));
            }
            self.state.borrow_mut().status = next;
        }
        if cycle.waveform || cycle.power || cycle.bench || cycle.active.is_empty() {
            return Ok(sampler.is_some());
        }
        self.frames(&cycle, version).await
    }

    fn choose<'a>(&self, cycle: &'a Cycle) -> Reply<Option<&'a Subscription>> {
        for sub in &cycle.meters {
            if sub.device.field("meter").is_falsy() {
                return Err(error("Missing multimeter status."));
            }
            sub.panel.publish(&sub.live())?;
        }
        let meter = cycle.meters.iter().find(|s| {
            let item = s.device.field("meter");
            item.field("held").is_falsy()
                && item.field("schedule").field("armed").as_bool() != Some(false)
                && s.channels().length() > 0
        });
        let mut receivers = Vec::new();
        for sub in cycle.active.iter().filter(|s| s.has("bench")) {
            let snapshot = sub
                .device
                .field(&sub.panel.settings.field("bench").text("device"));
            if snapshot.is_falsy() {
                return Err(error("Missing instrument status."));
            }
            self.remember(&sub.panel, "bench", &snapshot)?;
            let view = sub.live();
            view.put("editableInputs", cycle.status.field("editableInputs"));
            sub.panel.publish(&view)?;
            if self
                .helper("needsAcquisition")
                .call1(&JsValue::UNDEFINED, &snapshot)?
                .is_truthy()
                && sub.channels().length() > 0
            {
                receivers.push(sub);
            }
        }
        let primary = if cycle.power {
            if clock::previous(&cycle.status.field("lastPs"))? == Some(clock::LIMIT) {
                self.paused.set(true);
            }
            for sub in cycle.active.iter().filter(|s| s.has("power")) {
                let snapshot = sub
                    .device
                    .field(&sub.panel.settings.field("power").text("device"));
                if snapshot.is_falsy() {
                    return Err(error("Missing power instrument status."));
                }
                self.remember(&sub.panel, "power", &snapshot)?;
                let view = sub.live();
                view.put("lastPs", cycle.status.field("lastPs"));
                view.put("clockPaused", self.paused.get());
                sub.panel.publish(&view)?;
            }
            if self.paused.get() {
                return Ok(None);
            }
            cycle
                .active
                .iter()
                .find(|s| s.has("power") && s.supply_running())
                .or(meter)
        } else {
            meter
        };
        let sampler = if cycle.waveform {
            self.waveform(cycle, &mut receivers, meter)?
        } else {
            primary
        };
        if receivers.is_empty() {
            return Ok(sampler);
        }
        if let Some(chosen) = sampler
            && !chosen.has("meter")
        {
            receivers.push(chosen);
        }
        let index = self.next_sampler.get();
        self.next_sampler.set(index.wrapping_add(1));
        Ok(Some(receivers[index % receivers.len()]))
    }

    fn waveform<'a>(
        &self,
        cycle: &'a Cycle,
        receivers: &mut Vec<&'a Subscription>,
        meter: Option<&'a Subscription>,
    ) -> Reply<Option<&'a Subscription>> {
        for sub in cycle.active.iter().filter(|s| s.has("generator")) {
            let generator = sub.device.field("generator");
            if generator.is_falsy() {
                return Err(error("Missing generator status."));
            }
            let counter = generator.field("counter");
            if counter.field("connected").is_truthy()
                && matches!(counter.text("state").as_str(), "run" | "single")
            {
                receivers.push(sub);
            }
            self.remember(&sub.panel, "generator", &generator)?;
            let view = sub.live();
            view.put("lastPs", cycle.status.field("lastPs"));
            sub.panel.publish(&view)?;
        }
        let mut quick = None;
        for sub in cycle.active.iter().filter(|s| s.panel.quick()) {
            quick.get_or_insert(sub);
            let view = sub.live();
            view.put("measurements", sub.device.items("quick"));
            sub.panel.publish(&view)?;
        }
        let mut sampler = None;
        for sub in cycle.active.iter().filter(|s| s.has("scope")) {
            let scope = sub.device.field("scope");
            if scope.is_falsy() {
                return Err(error("Missing oscilloscope status."));
            }
            self.remember(&sub.panel, "scope", &scope)?;
            sub.panel.publish(&sub.live())?;
            if sampler.is_some() {
                continue;
            }
            let channels = sub.channels();
            let sources = scope.field("monitor").items("sources");
            let monitoring = sources
                .iter()
                .zip(1..)
                .any(|(source, index)| source.is_truthy() && bind::has(&channels, index));
            if monitoring
                || (scope.field("mode") != "stop" && self.scope_ready(&scope, &channels)?)
            {
                sampler = Some(sub);
            }
        }
        Ok(sampler.or(meter).or(quick))
    }

    async fn frames(&self, cycle: &Cycle, version: u32) -> Reply<bool> {
        let mode = cycle.status.field("mode");
        let measured = matches!(mode.text("type").as_str(), "impedance" | "quick");
        let times = if measured {
            Array::new()
        } else {
            clock::ticks(
                &cycle.status,
                cycle.active.iter().map(|s| &s.panel.settings),
            )?
        };
        if !measured && times.length() == 0 {
            for sub in &cycle.active {
                sub.panel.publish(&record!("state":"ended"))?;
            }
            return Ok(false);
        }
        let action = if measured {
            record!("type":"measure","target":&cycle.target)
        } else {
            record!("type":"read","target":&cycle.target,"ticks":&times)
        };
        let result = JsFuture::from(self.request(&action)?).await?;
        if version != self.generation.get() {
            return Ok(false);
        }
        if result.field("type") == "status" || !same_target(&result.field("target"), &cycle.target)
        {
            return Err(error("Unexpected instrument session or revision."));
        }
        let frames = result.items("frames");
        if measured && result.field("type") != "measurements" {
            return Err(error("Missing instrument measurements."));
        }
        if !measured
            && (frames.length() != times.length()
                || frames
                    .iter()
                    .zip(times.iter())
                    .any(|(frame, time)| frame.field("atPs") != time))
        {
            return Err(error("Missing or out-of-order instrument samples."));
        }
        if frames.length() > 0 {
            cycle
                .status
                .put("lastPs", frames.get(frames.length() - 1).field("atPs"));
        }
        let ended = mode.field("type") == "digital"
            && cycle.status.field("lastPs") == clock::digital_end(&mode);
        let readings = result.items("readings");
        for sub in &cycle.active {
            sub.publish_frames(&frames, &readings, ended)?;
        }
        Ok(!ended)
    }
}
