use super::{Mode, Operation, PanelCommand, Reading, References, Value, encode, json};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub(super) mode: Mode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) secondary: Option<Mode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ideal: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dc_high_range: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    continuity_ohms: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ac_filter: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reading_hold: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trigger: Option<Value>,
}

impl Settings {
    const fn needs_current(&self) -> bool {
        self.mode.current() || matches!(self.secondary, Some(Mode::DcAmperes | Mode::AcAmperes))
    }

    const fn needs_voltage(&self) -> bool {
        !self.mode.current() || matches!(self.secondary, Some(Mode::DcVolts | Mode::AcVolts))
    }

    const fn input(&self) -> &'static str {
        if matches!(self.ideal, Some(true)) {
            "ideal"
        } else if self.dc_high_range.is_some() {
            "high"
        } else {
            "realistic"
        }
    }

    fn set_input(&mut self, input: &str) {
        self.ideal = Some(input == "ideal");
        match input {
            "ideal" => {}
            "high" => {
                self.dc_high_range.get_or_insert_with(|| "2V".into());
            }
            _ => self.dc_high_range = None,
        }
    }

    pub(super) fn overrange(&self, reading: Option<&Reading>) -> bool {
        if self.mode != Mode::DcVolts || self.reading_hold.is_some() || self.ideal == Some(true) {
            return false;
        }
        // Manual DC bands allow 20% headroom except the highest.
        let limit = match self.dc_high_range.as_deref() {
            Some("200mV") => 0.24,
            Some("2V") => 2.4,
            Some("20V") => 24.0,
            Some("200V") => 240.0,
            Some("1000V") => 1000.0,
            _ => return false,
        };
        matches!(reading, Some(Reading::Value {value:Some(v),..}) if v.abs()>limit)
    }
}

impl Mode {
    const fn current(self) -> bool {
        matches!(self, Self::DcAmperes | Self::AcAmperes)
    }

    const fn acquisition(self) -> &'static str {
        match self {
            Self::Resistance
            | Self::Kelvin
            | Self::Continuity
            | Self::Capacitance
            | Self::Diode => "impedance",
            _ => "waveform",
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bench {
    settings: Settings,
    refs: References,
    branch: String,
    armed: bool,
    paused: bool,
    tolerance: String,
    tracing: bool,
}

#[derive(Deserialize)]
struct Initial {
    settings: Settings,
    refs: Option<References>,
}

#[wasm_bindgen]
pub fn meter_panel(input: &str) -> Result<String, JsError> {
    let Initial { settings, refs } = serde_json::from_str(input)?;
    let mode = settings.mode;
    encode(&Bench {
        settings,
        refs: refs
            .filter(|r| r.mode == mode)
            .unwrap_or_else(|| References::new(mode)),
        branch: String::new(),
        armed: false,
        paused: false,
        tolerance: "0.1%".into(),
        tracing: false,
    })
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum LocalCommand {
    ReturnCommand,
    IdealCommand { value: bool },
    ReferenceCommand { value: References },
    DisarmCommand,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Command {
    Panel(PanelCommand),
    Local(LocalCommand),
}

#[derive(Serialize, Default)]
struct Effects {
    save: bool,
    revise: bool,
    release: bool,
}

impl Bench {
    fn apply(&mut self, command: Command) -> Effects {
        use self::PanelCommand as Panel;
        let mut effects = Effects::default();
        let settings = &mut self.settings;
        match command {
            Command::Panel(Panel::ModeCommand { value }) if settings.mode != value => {
                settings.mode = value;
                settings.secondary = None;
                self.armed = false;
                self.refs = References::new(value);
                effects.revise = true;
                effects.save = true;
            }
            Command::Panel(Panel::SecondaryCommand { value }) => {
                settings.secondary = super::parse_mode(&value).ok();
                effects.save = true;
            }
            Command::Panel(Panel::InputCommand { value }) => {
                settings.set_input(&value);
                effects.save = true;
            }
            Command::Panel(Panel::RangeCommand { value }) => {
                settings.dc_high_range = Some(value);
                effects.save = true;
            }
            Command::Panel(Panel::ToleranceCommand { value }) => self.tolerance = value,
            Command::Panel(Panel::ThresholdCommand { value }) => {
                settings.continuity_ohms = Some(value);
                effects.save = true;
            }
            Command::Panel(Panel::BranchCommand { value }) => self.branch = value,
            Command::Panel(Panel::FilterCommand) => {
                settings.ac_filter = Some(!settings.ac_filter.unwrap_or_default());
                effects.save = true;
            }
            Command::Panel(Panel::ArmCommand) => self.armed = !self.armed,
            Command::Panel(Panel::TracerCommand) => {
                self.armed = false;
                self.tracing = true;
            }
            Command::Panel(Panel::PauseCommand) => {
                effects.release = true;
                self.armed = false;
                self.paused = !self.paused;
            }
            Command::Panel(Panel::ModeCommand { .. } | Panel::AddCommand) => {}
            Command::Local(LocalCommand::DisarmCommand) => self.armed = false,
            Command::Local(LocalCommand::ReturnCommand) => self.tracing = false,
            Command::Local(LocalCommand::IdealCommand { value }) => {
                settings.ideal = Some(value);
                effects.save = true;
            }
            Command::Local(LocalCommand::ReferenceCommand { value }) => {
                self.refs = value;
                effects.revise = true;
            }
        }
        if effects.save
            && let Some(secondary) = settings.secondary
            && (self.refs.operation == Operation::Limits
                || (secondary != settings.mode
                    && !matches!(self.refs.operation, Operation::Relative | Operation::Off)))
        {
            self.refs.operation = Operation::Off;
            effects.revise = true;
        }
        effects
    }
}

#[wasm_bindgen]
pub fn meter_change(input: &str, event: &str) -> Result<String, JsError> {
    let mut bench: Bench = serde_json::from_str(input)?;
    let effects = bench.apply(serde_json::from_str(event)?);
    encode(&json!({"state":bench,"effects":effects}))
}

#[derive(Deserialize)]
struct Meter {
    id: u64,
    device: String,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Part {
    id: u64,
    label: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionQuery {
    state: Bench,
    terminals: Vec<Value>,
    meters: Vec<Meter>,
    parts: Vec<Part>,
    trigger: Option<Value>,
    pins: Option<usize>,
    held: bool,
    can_add: bool,
}

impl ConnectionQuery {
    fn channels(&self, meter: Option<u64>) -> Value {
        let settings = &self.state.settings;
        if !settings.needs_current() {
            return if settings.mode == Mode::Kelvin && self.terminals.len() != 2 {
                json!([])
            } else {
                json!(self.terminals)
            };
        }
        let Some(meter) = meter else {
            return json!([]);
        };
        let current = settings.mode.current();
        let series =
            json!({"number": if current {1} else {2},"port":{"type":"current","meter":meter}});
        if !settings.needs_voltage() {
            return json!([series]);
        }
        let Some(first) = self.terminals.first() else {
            return json!([]);
        };
        if current {
            json!([series,{"number":2,"port":first["port"]}])
        } else {
            json!([first, series])
        }
    }
}

#[wasm_bindgen]
pub fn meter_connections(input: &str) -> Result<String, JsError> {
    let mut query: ConnectionQuery = serde_json::from_str(input)?;
    let meters = query
        .meters
        .iter()
        .filter(|meter| meter.device == "ammeter");
    let selected = meters
        .clone()
        .find(|meter| meter.id.to_string() == query.state.branch);
    let issue = selected
        .and_then(|m| m.error.as_deref())
        .filter(|error| !error.is_empty());
    let channels = query.channels(selected.filter(|_| issue.is_none()).map(|m| m.id));
    let choices = meters
        .map(|meter| {
            let name = query
                .parts
                .iter()
                .find(|part| part.id == meter.id)
                .and_then(|part| part.label.as_deref())
                .filter(|label| !label.is_empty())
                .map_or_else(|| format!("Ammeter {}", meter.id), str::to_owned);
            (meter.id.to_string(), name)
        })
        .collect::<Vec<_>>();
    let state = &mut query.state;
    let settings = &mut state.settings;
    settings.trigger = query.trigger;
    settings.reading_hold = state.armed.then(|| state.tolerance.clone());
    encode(&json!({
        "channels":channels,
        "acquisition":settings.mode.acquisition(),
        "initial":settings,
        "panel":{
            "paused":state.paused,
            "armed":state.armed,
            "held":query.held,
            "tolerance":state.tolerance,
            "canAdd":query.can_add,
            "ammeter":selected.is_some(),
            "issue":issue,
            "connected":channels.as_array().is_some_and(|items| !items.is_empty()),
            "branch":state.branch,
            "legacy":query.pins.is_some_and(|count| count < 4),
            "meters":choices,
            "mode":settings.mode,
            "needsCurrent":settings.needs_current(),
            "needsVoltage":settings.needs_voltage(),
            "threshold":settings.continuity_ohms.unwrap_or(10),
            "filter":settings.ac_filter.unwrap_or_default(),
            "secondary":settings.secondary,
            "input":settings.input(),
            "range":settings.dc_high_range,
        }
    }))
}
