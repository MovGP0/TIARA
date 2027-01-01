//! Bounded instrument recording. Only CSV rows and deduplication cursors live
//! past the current device update.
mod captures;
mod generator;
mod meters;
mod sources;

use crate::instruments::stream_state::Fields;
use serde::Deserialize;
use std::collections::VecDeque;
use wasm_bindgen::prelude::*;

const LIMIT: usize = 65_536;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppendCommand {
    instance: String,
    measurements: Vec<meters::Measurement>,
    last_ps: Option<Tick>,
    legacy_clock: bool,
    selected: Option<usize>,
    scope: Option<captures::Scope>,
    units: Option<Vec<Option<String>>>,
    signal: Option<captures::Signal>,
    logic: Option<captures::Logic>,
    xy: Option<captures::Xy>,
    points: Option<Vec<captures::Point>>,
    bins: Option<Vec<captures::Bin>>,
    normalized: Option<bool>,
    meter: Option<meters::Meter>,
    load: Option<Vec<meters::Power>>,
    supply: Option<Vec<meters::Power>>,
    generator: Option<generator::Generator>,
    rf: Option<sources::Radio>,
    pattern: Option<sources::Pattern>,
}

impl AppendCommand {
    // Limit serialization to this device's recording inputs. Display history,
    // unrelated solver frames and the generator preview stay in the webview.
    fn from_view(view: &JsValue) -> Result<Self, JsValue> {
        let device = view.field("device");
        let scope = device.field("scope");
        let spectrum = device.field("spectrum");
        let clock = view.field("lastPs");
        let command: JsValue = js_sys::Object::new().into();
        for key in ["instance", "xy", "meter", "rf", "pattern"] {
            command.put(key, device.field(key));
        }
        command.put("measurements", view.field("measurements"));
        command.put("legacyClock", clock.is_undefined());
        command.put("lastPs", clock);
        command.put("selected", scope.field("frames").field("selected"));
        command.put("scope", scope.field("capture"));
        let units: js_sys::Array = scope
            .field("settings")
            .items("channels")
            .iter()
            .map(|channel| channel.field("unit"))
            .collect();
        command.put("units", units);
        command.put("signal", device.field("signal").field("capture"));
        command.put("logic", device.field("analyzer").field("capture"));
        command.put(
            "points",
            device.field("network").field("trace").field("points"),
        );
        command.put("bins", spectrum.field("trace").field("bins"));
        command.put("normalized", spectrum.field("normalized"));
        for key in ["load", "supply"] {
            command.put(key, device.field(key).field("readings"));
        }
        let generator = device.field("generator");
        if generator.is_object() {
            let inputs = generator.copy_fields();
            inputs.put("preview", JsValue::UNDEFINED);
            command.put("generator", inputs);
        }
        let json = String::from(js_sys::JSON::stringify(&command)?);
        serde_json::from_str(&json).map_err(|error| JsError::from(error).into())
    }
}

// Picoseconds beyond Number.MAX_SAFE_INTEGER arrive as exact decimal strings.
#[derive(Deserialize, PartialEq, Eq, Clone)]
#[serde(untagged)]
enum Tick {
    Numeric(u64),
    Exact(String),
}

#[derive(Clone, Copy)]
enum Position<'a> {
    Sample,
    Pattern,
    Seconds(f64),
    Picoseconds(f64),
    Frequency(f64),
    Clock(&'a Tick),
}

fn number(value: f64) -> String {
    js_sys::Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

#[derive(Default)]
struct Cursors {
    instance: String,
    time: Option<f64>,
    dc: Option<Tick>,
    counter: Option<f64>,
    trace: Option<captures::Trace>,
}

#[wasm_bindgen]
#[derive(Default)]
pub struct RecordingBuffer {
    rows: VecDeque<String>,
    cursors: Cursors,
    batch: u64,
    wrapped: bool,
    changed: bool,
}

#[wasm_bindgen]
impl RecordingBuffer {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[wasm_bindgen(getter)]
    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const getters"
    )]
    pub fn length(&self) -> usize {
        self.rows.len()
    }

    #[wasm_bindgen(getter)]
    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const getters"
    )]
    pub fn wrapped(&self) -> bool {
        self.wrapped
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn csv(&self) -> String {
        let mut csv = String::from("capture,axis,position,channel,value,unit\n");
        for row in &self.rows {
            csv.push_str(row);
        }
        csv
    }

    pub fn append(&mut self, view: &JsValue) -> Result<bool, JsValue> {
        let command = AppendCommand::from_view(view)?;
        if self.cursors.instance != command.instance {
            self.cursors = Cursors {
                instance: command.instance,
                ..Cursors::default()
            };
        }
        // Browsing stopped frames must never append replayed samples.
        if command.selected.is_some() {
            return Ok(false);
        }
        self.changed = false;
        if let Some(scope) = &command.scope {
            self.scope(scope, command.units.as_deref().unwrap_or_default());
        }
        if let Some(signal) = &command.signal {
            self.signal(signal);
        }
        if let Some(logic) = &command.logic {
            self.logic(logic);
        }
        if let Some(xy) = &command.xy {
            self.xy(xy);
        }
        self.trace(command.points, command.bins, command.normalized);
        if let Some(meter) = &command.meter {
            self.meter(meter);
        }
        for measurement in &command.measurements {
            self.measurement(measurement);
        }
        if let Some(power) = command.load.as_ref().or(command.supply.as_ref()) {
            self.power(power, command.last_ps.as_ref(), command.legacy_clock);
        }
        if let Some(generator) = &command.generator {
            self.generator(
                generator,
                command
                    .last_ps
                    .as_ref()
                    .map_or(Position::Sample, Position::Clock),
            );
        }
        if let Some(radio) = &command.rf {
            self.radio(radio);
        }
        if let Some(pattern) = &command.pattern {
            self.pattern(pattern);
        }
        self.batch += u64::from(self.changed);
        Ok(self.changed)
    }
}

impl RecordingBuffer {
    fn sample(&mut self, channel: usize, value: f64, unit: &str) {
        self.add(Position::Sample, channel, value, unit);
    }

    fn add(&mut self, position: Position<'_>, channel: usize, value: f64, unit: &str) {
        self.write(position, channel, &number(value), unit);
    }

    fn write(&mut self, position: Position<'_>, channel: usize, value: &str, unit: &str) {
        let (axis, at) = match position {
            Position::Sample => ("sample", self.batch.to_string()),
            Position::Pattern => ("pattern", self.batch.to_string()),
            Position::Seconds(time) => ("seconds", number(time)),
            Position::Picoseconds(time) => ("ps", number(time)),
            Position::Frequency(hz) => ("Hz", number(hz)),
            Position::Clock(Tick::Numeric(tick)) => ("ps", tick.to_string()),
            Position::Clock(Tick::Exact(tick)) => ("ps", tick.clone()),
        };
        if self.rows.len() == LIMIT {
            self.rows.pop_front();
            self.wrapped = true;
        }
        self.rows.push_back(format!(
            "{},{axis},{at},{channel},{value},{unit}\n",
            self.batch
        ));
        self.changed = true;
    }
}
