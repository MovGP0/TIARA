use super::{
    Angle, Memory, Panel, Representation,
    setup::{Bounds, Selection},
};
use crate::instruments::units::reading;
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Function {
    Auto,
    Resistance,
    Inductance,
    Capacitance,
    Impedance,
    Esr,
    Dcr,
}
impl Function {
    const fn symbol(self) -> &'static str {
        match self {
            Self::Auto => "Ai",
            Self::Resistance => "R",
            Self::Inductance => "L",
            Self::Capacitance => "C",
            Self::Impedance => "Z",
            Self::Esr => "ESR",
            Self::Dcr => "DCR",
        }
    }
    const fn manual(self) -> bool {
        !matches!(self, Self::Auto | Self::Esr | Self::Dcr)
    }
    const fn unit(self) -> &'static str {
        match self {
            Self::Inductance => "H",
            Self::Capacitance => "F",
            _ => "Ω",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Secondary {
    Dissipation,
    Quality,
    Phase,
}
impl Secondary {
    const fn symbol(self) -> &'static str {
        match self {
            Self::Dissipation => "D",
            Self::Quality => "Q",
            Self::Phase => "θ",
        }
    }
}

#[derive(Deserialize)]
struct Preference {
    model: String,
    secondary: Secondary,
}
#[derive(Deserialize)]
struct Defaults {
    impedance: Preference,
    inductance: Preference,
    capacitance: Preference,
    resistance: Preference,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Frequency {
    Hz100,
    Hz120,
    Khz1,
    Khz10,
    Khz100,
}
impl Frequency {
    const fn label(&self) -> &'static str {
        match self {
            Self::Hz100 => "100 Hz",
            Self::Hz120 => "120 Hz",
            Self::Khz1 => "1 kHz",
            Self::Khz10 => "10 kHz",
            Self::Khz100 => "100 kHz",
        }
    }
}
#[derive(Deserialize)]
struct Settings {
    function: Function,
    frequency: Frequency,
    model: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    settings: Settings,
    defaults: Option<Defaults>,
    representation: Representation,
    angle: Angle,
    threshold: f64,
    preferred_limit: Option<Selection>,
    limits: [Bounds; 16],
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
enum Value {
    Number(f64),
    Open,
    Short,
    Unavailable,
}
impl Value {
    fn text(self, unit: &str) -> String {
        match self {
            Self::Number(n) => reading(n, unit),
            Self::Open => "Open".into(),
            Self::Short => "Short".into(),
            Self::Unavailable => "—".into(),
        }
    }
}

#[derive(Deserialize)]
struct Impedance {
    real: f64,
    imaginary: f64,
    magnitude: f64,
    phase: f64,
}
#[derive(Deserialize)]
struct Display {
    function: Function,
    model: String,
    primary: Value,
    impedance: Option<Impedance>,
    secondary: Option<(Secondary, Value)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Percent {
    One,
    Five,
    Ten,
    Twenty,
}
#[derive(Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
enum Comparison {
    Limits(Selection),
    Tolerance { reference: f64, percent: Percent },
}
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Hold {
    Live,
    Waiting,
    Frozen,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Snapshot {
    profile: Profile,
    display: Option<Display>,
    resolution: Option<f64>,
    hold: Hold,
    recording: Option<String>,
    samples: u32,
    #[serde(default)]
    pending: bool,
    null_reference: Option<f64>,
    comparison: Option<Comparison>,
    verdict: Option<String>,
    factory: [Bounds; 16],
    prompt: Option<String>,
    calibrated: bool,
    error: String,
    supports_dc: bool,
}

impl Angle {
    pub(super) const fn units(self) -> (&'static str, &'static str, f64, i32) {
        match self {
            Self::Deg => ("Degrees", "°", 1.0, 3),
            Self::Rad => ("Radians", " rad", std::f64::consts::PI / 180.0, 6),
            Self::Gon => ("Gon", " gon", 10.0 / 9.0, 3),
        }
    }
    pub(super) fn convert(self, degrees: f64) -> f64 {
        let (_, _, scale, places) = self.units();
        let factor = 10_f64.powi(places);
        let value = (degrees * scale * factor).round() / factor;
        if value == 0.0 { 0.0 } else { value }
    }
    fn text(self, degrees: f64) -> String {
        format!("{}{}", self.convert(degrees), self.units().1)
    }
}

impl Profile {
    fn memory(&self) -> Vec<Memory> {
        let Some(d) = &self.defaults else {
            return Vec::new();
        };
        [
            (Function::Impedance, &d.impedance),
            (Function::Inductance, &d.inductance),
            (Function::Capacitance, &d.capacitance),
            (Function::Resistance, &d.resistance),
        ]
        .into_iter()
        .map(|(function, p)| Memory {
            name: function.symbol().into(),
            model: p.model.clone(),
            secondary: p.secondary.symbol().into(),
            current: self.settings.function == function,
        })
        .collect()
    }
}

impl Snapshot {
    fn comparison_text(&self, unit: &str) -> Option<String> {
        match self.comparison.as_ref()? {
            Comparison::Limits(selection) => {
                let (bank, n, limits) = match *selection {
                    Selection::Factory(n) => ("F", n, &self.factory),
                    Selection::User(n) => ("U", n, &self.profile.limits),
                };
                let bounds = limits.get(usize::from(n.checked_sub(1)?))?;
                Some(format!("{bank}{n} · {}–{} counts", bounds.low, bounds.high))
            }
            Comparison::Tolerance { reference, percent } => {
                let percent = match percent {
                    Percent::One => 1,
                    Percent::Five => 5,
                    Percent::Ten => 10,
                    Percent::Twenty => 20,
                };
                Some(format!(
                    "±{percent}% · Ref {}",
                    reading(reference * self.resolution?, unit)
                ))
            }
        }
    }

    fn description(&self, kind: Function) -> String {
        let p = &self.profile;
        let mode = p.settings.function;
        let d = self.display.as_ref();
        let mut description = String::new();
        if mode == Function::Auto {
            description.push_str("Ai · ");
        }
        description.push_str(kind.symbol());
        if kind.manual() {
            description.push(' ');
            description.push_str(d.map_or(&p.settings.model, |v| &v.model));
        }
        if self.calibrated {
            description.push_str(" · Cal");
        }
        description
    }

    pub(super) fn panel(&self) -> Panel {
        let p = &self.profile;
        let mode = p.settings.function;
        let d = self.display.as_ref();
        let kind = d.map_or(mode, |v| v.function);
        let value = d.map_or(Value::Unavailable, |v| v.primary);
        let numeric = matches!(value, Value::Number(_));
        let component = value.text(kind.unit());
        let polar = p.representation == Representation::Polar;
        let coordinates =
            self.prompt.is_none() && numeric && p.representation != Representation::Component;
        let z = d.filter(|_| coordinates).and_then(|v| v.impedance.as_ref());
        let mut details = Vec::new();
        if coordinates && z.is_none() {
            details.push("Component reading · AC coordinates unavailable".into());
        }
        if z.is_some() && kind != Function::Impedance {
            details.push(format!("{} {component}", kind.symbol()));
        }
        if self.prompt.is_none()
            && let Some((secondary, reading)) = d.and_then(|v| v.secondary)
            && !(z.is_some() && polar && secondary == Secondary::Phase)
        {
            let text = match (secondary, reading) {
                (Secondary::Phase, Value::Number(n)) => p.angle.text(n),
                _ => reading.text(""),
            };
            details.push(format!("{} {text}", secondary.symbol()));
        }
        if let Some(record) = &self.recording {
            let suffix = if self.samples == 1 { "" } else { "s" };
            details.push(format!("REC · {record} · {} sample{suffix}", self.samples));
        }
        if let Some(n) = self.null_reference {
            details.push(format!("Null · {}", reading(n, kind.unit())));
        }
        details.extend(self.comparison_text(kind.unit()));
        let description = self.description(kind);
        let waiting = self.hold == Hold::Waiting;
        let frozen = self.hold != Hold::Live;
        Panel {
            status: if self.prompt.is_some() {
                "connecting"
            } else if frozen {
                "held"
            } else {
                "live"
            }
            .into(),
            frequency: if kind == Function::Dcr {
                "DC"
            } else {
                p.settings.frequency.label()
            }
            .into(),
            description,
            primary: match (&self.prompt, z) {
                (Some(prompt), _) => format!("CAL {}", prompt.to_uppercase()),
                (_, Some(z)) => reading(if polar { z.magnitude } else { z.real }, "Ω"),
                _ => component,
            },
            coordinate: z.map(|z| {
                if polar {
                    format!("∠ {}", p.angle.text(z.phase))
                } else {
                    let sign = if z.imaginary < 0.0 { "−" } else { "+" };
                    format!("{sign} j{}", reading(z.imaginary.abs(), "Ω"))
                }
            }),
            details,
            verdict: self.verdict.clone(),
            pending: (self.prompt.is_none() && (waiting || self.pending))
                .then(|| if waiting { "Next" } else { "REC" }.into()),
            representation: p.representation,
            angle: p.angle,
            error: self.error.clone(),
            prompt: self.prompt.clone(),
            threshold: p.threshold,
            factory: self.factory,
            limits: p.limits,
            selected: match self.comparison {
                Some(Comparison::Limits(selection)) => Some(selection),
                _ => p.preferred_limit,
            },
            automatic: mode == Function::Auto,
            dcr: mode == Function::Dcr,
            model: mode.manual(),
            supports_dc: self.supports_dc,
            frozen,
            waiting,
            recording: self.recording.is_some(),
            zero: self.null_reference.is_some(),
            calibrated_reading: numeric,
            comparing: self.comparison.is_some(),
            memory: p.memory(),
        }
    }
}
