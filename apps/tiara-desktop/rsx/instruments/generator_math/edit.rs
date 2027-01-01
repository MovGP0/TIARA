use super::super::{
    controls::{Mode, Shape},
    timing::{BurstKind, Trigger},
};
use super::{
    Carrier, MAX_POINTS, MIN_SLOPE, burst, generator_minimum_period, limit, modulation, parse, sum,
    sweep, sync_output,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::*;

type Fields = Map<String, Value>;

#[derive(Deserialize)]
pub(super) struct SyncCommand {
    pub(super) outputs: Option<[Fields; 2]>,
    pub(super) channel: usize,
    pub(super) patch: Fields,
}

#[wasm_bindgen]
pub fn generator_sync_edit(command: &str) -> Result<String, JsError> {
    Ok(sync(parse(command)?).to_string())
}

pub(super) fn sync(
    SyncCommand {
        outputs,
        channel,
        patch,
    }: SyncCommand,
) -> Value {
    let mut outputs = outputs.map_or_else(
        || [sync_output(), sync_output()],
        |pair| pair.map(Value::Object),
    );
    let target = usize::from(channel != 1);
    if let Some(fields) = outputs[target].as_object_mut() {
        fields.extend(patch);
    }
    json!(outputs)
}

#[derive(Deserialize)]
pub(super) struct EditCommand {
    pub(super) wave: Fields,
    pub(super) patch: Fields,
    pub(super) points: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ModulationKind {
    Pwm,
    Fm,
    Fsk,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Modulation {
    kind: ModulationKind,
    width_deviation_seconds: f64,
    deviation_hz: f64,
    hop_hz: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sum {
    source: Shape,
    frequency_hz: f64,
}

#[derive(Deserialize)]
struct Burst {
    kind: BurstKind,
    trigger: Trigger,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wave {
    #[serde(flatten)]
    carrier: Carrier,
    burst_cycles: f64,
    burst_period_seconds: f64,
    stop_hz: f64,
}

// Keep unedited optional fields absent. Native profiles may also carry
// additional fields that the control does not understand.
pub(super) fn merge(target: &mut Value, defaults: fn() -> Value, patch: Option<Value>) {
    if target.is_null() {
        *target = defaults();
    }
    if let (Value::Object(fields), Some(Value::Object(changes))) = (target, patch) {
        fields.extend(changes);
    }
}

fn select_mode(wave: &mut Value, carrier: &mut Carrier, points: u32) -> Result<(), JsError> {
    if carrier.shape == Shape::Arbitrary && points > MAX_POINTS && carrier.sample_rate_hz.is_none()
    {
        carrier.sample_rate_hz = Some((carrier.frequency_hz * f64::from(points)).min(60e6));
        wave["sampleRateHz"] = json!(carrier.sample_rate_hz);
    }
    let continuous = match carrier.shape {
        Shape::Dc | Shape::Harmonic => true,
        Shape::Noise => carrier.mode != Mode::Burst,
        Shape::Arbitrary => carrier.sample_rate_hz.is_some(),
        Shape::Pulse => carrier.mode == Mode::Sweep,
        _ => false,
    };
    if continuous {
        carrier.mode = Mode::Continuous;
        wave["mode"] = json!(carrier.mode);
    }
    if wave["sum"]["enabled"] == true && !carrier.can_sum() {
        wave["sum"]["enabled"] = json!(false);
    }
    if carrier.mode != Mode::Modulation {
        return Ok(());
    }

    // Only reselect valid defaults on activation. Direct edits go to
    // the native validator without clamping.
    let settings = &mut wave["modulation"];
    merge(settings, modulation, None);
    let current = Modulation::deserialize(&*settings)?;
    if carrier.shape == Shape::Pulse {
        settings["kind"] = json!("pwm");
        let maximum = carrier.pwm();
        if current.width_deviation_seconds > maximum {
            settings["widthDeviationSeconds"] = json!(maximum / 2.0);
        }
    } else {
        match current.kind {
            ModulationKind::Pwm => settings["kind"] = json!("am"),
            ModulationKind::Fm => {
                settings["deviationHz"] = json!(current.deviation_hz.min(carrier.fm()));
            }
            ModulationKind::Fsk => {
                settings["hopHz"] = json!(current.hop_hz.min(limit(carrier.shape)));
            }
            ModulationKind::Other => {}
        }
    }
    Ok(())
}

fn update_burst(
    wave: &mut Value,
    current: &Wave,
    patch: &Fields,
    edit: Option<Value>,
) -> Result<(), JsError> {
    let selecting = edit
        .as_ref()
        .is_some_and(|value| value.get("kind").is_some());
    merge(&mut wave["burst"], burst, edit);
    if current.carrier.shape == Shape::Noise {
        wave["burst"]["kind"] = json!("gated");
    }
    let settings = Burst::deserialize(&wave["burst"])?;
    match settings.kind {
        BurstKind::Gated => {
            wave["burst"]["trigger"] = json!(Trigger::External);
            wave["burst"]["delaySeconds"] = json!(0);
        }
        BurstKind::Infinite if selecting || settings.trigger == Trigger::Internal => {
            wave["burst"]["trigger"] = json!(Trigger::Manual);
        }
        BurstKind::Finite if settings.trigger == Trigger::Internal => {
            let minimum =
                generator_minimum_period(current.burst_cycles, current.carrier.frequency_hz);
            // Slow carriers can exceed the internal timer even for one cycle.
            if patch.contains_key("mode") && minimum > 500.0 {
                wave["burst"]["trigger"] = json!(Trigger::Manual);
            } else if !patch.contains_key("burstPeriodSeconds") {
                wave["burstPeriodSeconds"] = json!(current.burst_period_seconds.max(minimum));
            }
        }
        _ => {}
    }
    Ok(())
}

fn update_sweep(
    wave: &mut Value,
    current: &Wave,
    patch: &Fields,
    edit: Option<Value>,
    marker: Option<Value>,
) {
    let explicit = edit
        .as_ref()
        .is_some_and(|value| value.get("markerHz").is_some());
    merge(&mut wave["sweep"], sweep, edit);
    let mut stop = current.stop_hz;
    if patch.contains_key("mode") || patch.contains_key("shape") {
        stop = stop.min(limit(current.carrier.shape));
        wave["stopHz"] = json!(stop);
    }
    let start = current.carrier.frequency_hz;
    let frequency = &mut wave["sweep"]["markerHz"];
    if let Some(enabled) = marker {
        *frequency = if enabled == true {
            json!(start.midpoint(stop))
        } else {
            Value::Null
        };
    } else if !explicit && let Some(hz) = frequency.as_f64() {
        *frequency = json!(hz.clamp(start.min(stop), start.max(stop)));
    }
}

fn adjust_slopes(wave: &mut Value, carrier: &Carrier, patch: &Fields) {
    if carrier.shape == Shape::Pulse
        && (patch.contains_key("dutyPercent") || patch.contains_key("frequencyHz"))
    {
        let bound = MIN_SLOPE.max(0.625 * carrier.duty_percent / 100.0 / carrier.frequency_hz);
        for key in ["riseSeconds", "fallSeconds"] {
            if !patch.contains_key(key)
                && let Some(slope) = wave[key].as_f64()
            {
                wave[key] = json!(slope.min(bound));
            }
        }
    }
}

#[wasm_bindgen]
pub fn generator_edit(command: &str) -> Result<String, JsError> {
    Ok(apply(parse(command)?)?.to_string())
}

pub(super) fn apply(command: EditCommand) -> Result<Value, JsError> {
    let EditCommand {
        mut wave,
        mut patch,
        points,
    } = command;
    let modulation_edit = patch.remove("modulation");
    let sum_edit = patch.remove("sum");
    let burst_edit = patch.remove("burst");
    let sweep_edit = patch.remove("sweep");
    let marker = patch.remove("markerEnabled");
    let deviation = patch.remove("dutyDeviationPercent");
    let select = patch.contains_key("shape")
        || patch.contains_key("mode")
        || patch.contains_key("sampleRateHz")
        || modulation_edit
            .as_ref()
            .is_some_and(|value| value.get("kind").is_some());
    wave.extend(patch.clone());
    let mut wave = Value::Object(wave);
    let mut current = Wave::deserialize(&wave)?;
    if modulation_edit.is_some() || deviation.is_some() {
        merge(&mut wave["modulation"], modulation, modulation_edit);
        if let Some(percent) = deviation.as_ref().and_then(Value::as_f64) {
            wave["modulation"]["widthDeviationSeconds"] =
                json!(percent / (100.0 * current.carrier.frequency_hz));
        }
    }
    if let Some(edit) = sum_edit {
        let selecting = edit.get("source").is_some();
        merge(&mut wave["sum"], sum, Some(edit));
        if selecting {
            let settings = Sum::deserialize(&wave["sum"])?;
            wave["sum"]["frequencyHz"] = json!(settings.frequency_hz.min(limit(settings.source)));
        }
    }
    if select {
        select_mode(&mut wave, &mut current.carrier, points)?;
    }
    match current.carrier.mode {
        Mode::Burst => update_burst(&mut wave, &current, &patch, burst_edit)?,
        Mode::Sweep => update_sweep(&mut wave, &current, &patch, sweep_edit, marker),
        Mode::Continuous | Mode::Modulation => {}
    }
    adjust_slopes(&mut wave, &current.carrier, &patch);
    Ok(wave)
}
