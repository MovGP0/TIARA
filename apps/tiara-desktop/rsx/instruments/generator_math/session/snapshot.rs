use super::super::{
    Carrier, Mode, Shape, burst, counter, coupling, limit, modulation, supports_coupling, sweep,
    sync_output,
};
use super::{AXES, GeneratorSession, Pending, count, coupled, or_default, tracking};
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsError;

#[derive(Deserialize)]
pub(super) struct SnapshotQuery {
    region: String,
    pins: Option<usize>,
    channels: Vec<u8>,
    #[serde(default)]
    panel: Value,
    #[serde(default)]
    fallback: Value,
    failure: Option<String>,
}

struct Panel<'a> {
    host: &'a SnapshotQuery,
    session: &'a GeneratorSession,
    settings: &'a Value,
    selected: usize,
    disabled: bool,
    enabled: [bool; 2],
}

impl Panel<'_> {
    fn links(&self) -> Result<Value, JsError> {
        let channels = &self.settings["channels"];
        let relations = or_default(&self.settings["coupling"], coupling);
        let mut supported = true;
        for index in 0..2 {
            let channel = &channels[index];
            let carrier = Carrier::deserialize(channel)?;
            supported &= supports_coupling(&carrier, carrier.shape, count(channel)?);
        }
        let values = [0,1].map(|index|{
            let channel=&channels[index];
            json!({"frequencyHz":channel["frequencyHz"],"amplitudeVpp":channel["amplitudeVpp"],"phaseDegrees":channel["phaseDegrees"]})
        });
        Ok(json!({
            "region":format!("{}-links",self.host.region),
            "disabled":self.disabled,
            "track":self.settings["track"].as_str().unwrap_or("off"),
            "supported":supported,
            "relations":AXES.map(|axis|&relations[axis]),
            "channels":values
        }))
    }

    fn counter(&self) -> Value {
        let panel = &self.host.panel["counter"];
        let legacy = self.host.pins.is_some_and(|pins| pins < 6);
        let connected = !legacy && panel["connected"] == true;
        let mut result = or_default(&self.settings["counter"], counter);
        result["region"] = json!(format!("{}-counter", self.host.region));
        result["legacy"] = json!(legacy);
        result["connected"] = json!(connected);
        result["disabled"] = json!(legacy || panel.is_null());
        result["state"] = if connected {
            panel["state"].clone()
        } else {
            json!("off")
        };
        result["active"] = json!(result["state"] != "off");
        result["applied"] = or_default(&self.host.panel["settings"]["counter"], counter);
        result["panel"] = json!(connected.then_some(panel));
        result["gate"] = panel["gateSeconds"].clone();
        result
    }

    fn sync(&self) -> Result<Value, JsError> {
        let index = self.session.sync.unwrap_or(1) - 1;
        let panel = &self.host.panel;
        let live = panel.get("settings").unwrap_or(self.settings);
        let wave = &live["channels"][index];
        Ok(json!({
            "region":format!("{}-sync",self.host.region),
            "selected":self.session.sync,
            "legacy":self.host.pins.is_some_and(|pins|pins<10),
            "output":or_default(&self.settings["syncOutputs"][index],sync_output),
            "panel":(!panel.is_null()).then(||json!({
                "enabled":panel["enabled"],"outputs":live["syncOutputs"],"counter":panel["counter"]["state"],
                "syncConnected":panel["syncConnected"],"syncAvailable":panel["syncAvailable"],
                "syncDelayAllowed":panel["syncDelayAllowed"],
            })),
            "wave":{
                "mode":wave["mode"],"shape":wave["shape"],"frequencyHz":wave["frequencyHz"],
                "sampleRateHz":wave["sampleRateHz"],"samples":count(wave)?,
                "sweep":or_default(&wave["sweep"],sweep),"burst":wave["burst"]["kind"]
            }
        }))
    }

    fn timing(&self, wave: &Value, frequency: f64) -> Value {
        // Tracking shares a clock even when the first channel is switched off.
        let live = if tracking(self.settings) && self.enabled == [false, true] {
            1
        } else {
            self.selected
        };
        json!({
            "id":self.host.region,"channel":self.selected+1,"enabled":self.enabled[live],
            "pending":self.session.pending.values().any(|entry|matches!(entry,Pending::Trigger)),
            "timing":self.host.panel["timing"][live],
            "sweep":or_default(&wave["sweep"],sweep),"burst":or_default(&wave["burst"],burst),
            "wave":{
                "mode":wave["mode"],"shape":wave["shape"],"frequencyHz":frequency,
                "stopHz":wave["stopHz"],"sweepSeconds":wave["sweepSeconds"],
                "burstCycles":wave["burstCycles"],"burstPeriodSeconds":wave["burstPeriodSeconds"]
            }
        })
    }

    fn controls(&self) -> Result<Value, JsError> {
        let wave = &self.settings["channels"][self.selected];
        let carrier = Carrier::deserialize(wave)?;
        let points = count(wave)?;
        let point = carrier.shape == Shape::Arbitrary && carrier.sample_rate_hz.is_some();
        let rate = carrier
            .sample_rate_hz
            .unwrap_or_else(|| carrier.frequency_hz * f64::from(points));
        let frequency = if point {
            rate / f64::from(points)
        } else {
            carrier.frequency_hz
        };
        let minimum = if carrier.mode == Mode::Burst
            && wave["burst"]["trigger"].as_str().unwrap_or("internal") == "internal"
        {
            f64::deserialize(&wave["burstCycles"])? / (500.0 - 1e-6)
        } else {
            frequency.min(1e-6)
        };
        let linked = coupled(self.settings);
        let blocked = Shape::ALL
            .into_iter()
            .filter_map(|(shape, _)| {
                (linked && !supports_coupling(&carrier, shape, points)).then_some(shape)
            })
            .collect::<Vec<_>>();
        let mut result = wave.clone();
        let region = &self.host.region;
        let shape = <&str>::deserialize(&wave["shape"])?;
        result["id"] = json!(format!("{region}{shape}{point}"));
        result["disabled"] = json!(self.disabled);
        result["coupled"] = json!(linked);
        result["blocked"] = json!(blocked);
        result["point"] = json!(point);
        result["rate"] = json!(rate);
        result["count"] = json!(points);
        result["frequencyHz"] = json!(frequency);
        result["minimum"] = json!(minimum);
        result["maximum"] = json!(limit(carrier.shape));
        result["load"] = wave["loadOhms"].clone();
        result["rms"] = self.host.panel["rmsVolts"][self.selected].clone();
        result["dbm"] = self.host.panel["dbm"][self.selected].clone();
        result["canSum"] = json!(carrier.can_sum());
        if wave["noiseSeed"].is_null() {
            result["noiseSeed"] = json!(self.selected + 1);
        }
        for axis in AXES {
            result[format!("{axis}Linked")] =
                json!(self.settings["coupling"][axis]["enabled"] == true);
        }
        result["timing"] = if matches!(carrier.mode, Mode::Burst | Mode::Sweep) {
            self.timing(wave, frequency)
        } else {
            Value::Null
        };
        result["modulation"] = if carrier.mode == Mode::Modulation {
            let mut modulation = or_default(&wave["modulation"], modulation);
            modulation["id"] = json!(region);
            modulation["pulse"] = json!(carrier.shape == Shape::Pulse);
            modulation["sine"] = json!(carrier.shape == Shape::Sine);
            modulation["amplitudeVpp"] = wave["amplitudeVpp"].clone();
            modulation["frequencyHz"] = json!(frequency);
            modulation["phaseDegrees"] = wave["phaseDegrees"].clone();
            modulation["maximum"] = json!(limit(carrier.shape));
            modulation["fmLimit"] = json!(carrier.fm());
            modulation["pwmLimit"] = json!(carrier.pwm());
            modulation
        } else {
            Value::Null
        };
        result["sum"] = if wave["sum"]["enabled"] == true {
            let mut sum = wave["sum"].clone();
            let source = <&str>::deserialize(&sum["source"])?;
            sum["id"] = json!(format!("{region}{source}"));
            sum["amplitude"] = wave["amplitudeVpp"].clone();
            sum["maximum"] = json!(limit(Shape::deserialize(&sum["source"])?));
            sum
        } else {
            Value::Null
        };
        Ok(result)
    }
}

pub(super) fn render(session: &GeneratorSession, host: &SnapshotQuery) -> Result<String, JsError> {
    let panel = &host.panel;
    let settings = session
        .draft
        .as_ref()
        .or_else(|| panel.get("settings"))
        .unwrap_or(&host.fallback);
    let tracking = tracking(settings);
    let selected = if tracking { 0 } else { session.selected };
    let enabled = Option::deserialize(&panel["enabled"])?.unwrap_or_default();
    let disabled = panel.is_null()
        || session
            .pending
            .values()
            .any(|entry| matches!(entry, Pending::Copy(_) | Pending::Track));
    let view = Panel {
        host,
        session,
        settings,
        selected,
        disabled,
        enabled,
    };
    let wired = [1, 2].map(|number| host.channels.contains(&number));
    let shapes = [0, 1].map(|index| {
        settings["channels"][index]["shape"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_uppercase()
    });
    Ok(json!({
        "panel":{
            "selected":selected,"tracking":tracking,"inverted":settings["track"]=="invert","shapes":shapes,
            "enabled":enabled,"wired":wired,
            "connected":!panel.is_null(),"failed":host.failure.is_some(),"error":host.failure.as_ref().unwrap_or(&session.error),
            "preview":panel["preview"][selected],"tracked":tracking.then_some(&panel["preview"][1])
        },
        "links":view.links()?,"counter":view.counter(),"sync":view.sync()?,"controls":view.controls()?,
        "controlsKey":format!("{selected}-{}",session.revision),
    }).to_string())
}
