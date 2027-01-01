//! Editable filter inputs, file validation, and conversion to physical units.
mod amplifier;

use crate::instruments::units;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

const FORMAT: &str = "tiara-filter-1";
const SETTINGS_ERROR: &str = "Choose a TIARA filter settings file.";
const CAPACITANCE: &str = "1n";

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Selectivity {
    Lowpass,
    Highpass,
    Bandpass,
    Bandstop,
}

#[derive(Serialize)]
struct Band {
    title: &'static str,
    labels: &'static [&'static str],
    edges: &'static [&'static str],
}

impl Selectivity {
    const fn band(self) -> Band {
        let edges: &[&str] = match self {
            Self::Lowpass | Self::Highpass => &["10k", "100k"],
            Self::Bandpass | Self::Bandstop => &["5k", "20k", "40k", "100k"],
        };
        match self {
            Self::Lowpass => Band {
                title: "Low-pass",
                labels: &["Pass", "Stop"],
                edges,
            },
            Self::Highpass => Band {
                title: "High-pass",
                labels: &["Stop", "Pass"],
                edges,
            },
            Self::Bandpass => Band {
                title: "Band-pass",
                labels: &["Stop 1", "Pass 1", "Pass 2", "Stop 2"],
                edges,
            },
            Self::Bandstop => Band {
                title: "Band-stop",
                labels: &["Pass 1", "Stop 1", "Stop 2", "Pass 2"],
                edges,
            },
        }
    }
}

#[wasm_bindgen]
pub fn filter_bands() -> Result<String, JsError> {
    use Selectivity::{Bandpass, Bandstop, Highpass, Lowpass};
    // Keep select options in display order.
    let bands = [Lowpass, Highpass, Bandpass, Bandstop].map(|id| (id, id.band()));
    Ok(serde_json::to_string(&bands)?)
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Approximation {
    Butterworth,
    Chebyshev,
    Elliptic,
    InverseChebyshev,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Realisation {
    Passive,
    Active,
}

// Absent fields are permitted, explicit nulls are not editable inputs.
fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(data: D) -> Result<Option<T>, D::Error> {
    T::deserialize(data).map(Some)
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Settings<T> {
    selectivity: Selectivity,
    approximation: Approximation,
    realisation: Realisation,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    amplifier: Option<Value>,
    series_first: bool,
    pass_db: T,
    stop_db: T,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pass_db2: Option<T>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    stop_db2: Option<T>,
    edges: Vec<T>,
    resistance: T,
    capacitance: T,
    start_hz: T,
    stop_hz: T,
}

impl Default for Settings<String> {
    fn default() -> Self {
        let selectivity = Selectivity::Lowpass;
        Self {
            selectivity,
            approximation: Approximation::Butterworth,
            realisation: Realisation::Passive,
            amplifier: None,
            series_first: true,
            pass_db: "3".into(),
            stop_db: "50".into(),
            pass_db2: None,
            stop_db2: None,
            edges: selectivity
                .band()
                .edges
                .iter()
                .copied()
                .map(String::from)
                .collect(),
            resistance: "1k".into(),
            capacitance: CAPACITANCE.into(),
            start_hz: "1k".into(),
            stop_hz: "1M".into(),
        }
    }
}

#[wasm_bindgen]
pub fn new_filter() -> Result<String, JsError> {
    Ok(serde_json::to_string(&Settings::<String>::default())?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DtbInputs {
    selectivity: Selectivity,
    approximation: Approximation,
    realisation: Realisation,
    pass_db: String,
    stop_db: String,
    pass_db2: Option<String>,
    stop_db2: Option<String>,
    edges: Vec<String>,
    start_hz: String,
    stop_hz: String,
}

#[wasm_bindgen]
pub fn filter_from_dtb(inputs: &str) -> Result<String, JsError> {
    let dtb: DtbInputs = serde_json::from_str(inputs)?;
    Ok(serde_json::to_string(&Settings {
        selectivity: dtb.selectivity,
        approximation: dtb.approximation,
        realisation: dtb.realisation,
        pass_db: dtb.pass_db,
        stop_db: dtb.stop_db,
        pass_db2: dtb.pass_db2,
        stop_db2: dtb.stop_db2,
        edges: dtb.edges,
        start_hz: dtb.start_hz,
        stop_hz: dtb.stop_hz,
        ..Settings::<String>::default()
    })?)
}

fn value(label: &str, text: &str, unit: &str) -> Result<f64, JsError> {
    // Preserve unscaled DTB numbers at full precision. Only quantities with
    // a prefix or unit use the common SI parser's fifteen-digit rounding.
    let parsed = text
        .trim()
        .parse::<f64>()
        .ok()
        .or_else(|| units::parse(text, unit));
    parsed
        .filter(|v| v.is_finite() && *v > 0.0)
        .ok_or_else(|| JsError::new(&format!("{label} must be a positive value in {unit}.")))
}

fn extra_loss(label: &str, input: Option<&str>) -> Result<Option<f64>, JsError> {
    input
        .filter(|s| !s.trim().is_empty())
        .map(|s| value(label, s, "dB"))
        .transpose()
}

impl Settings<String> {
    fn specification(&self) -> Result<Settings<f64>, JsError> {
        let labels = self.selectivity.band().labels;
        if labels.len() != self.edges.len() {
            return Err(JsError::new(SETTINGS_ERROR));
        }
        let active = self.realisation == Realisation::Active;
        if !active && self.approximation == Approximation::InverseChebyshev {
            return Err(JsError::new("Inverse Chebyshev requires an active filter."));
        }
        if !active && self.amplifier.is_some() {
            return Err(JsError::new("A passive filter cannot use an op-amp."));
        }
        if (self.pass_db2.is_some() && self.selectivity != Selectivity::Bandstop)
            || (self.stop_db2.is_some()
                && !matches!(
                    self.selectivity,
                    Selectivity::Bandstop | Selectivity::Bandpass
                ))
        {
            return Err(JsError::new(
                "The extra attenuation limits do not apply to this filter.",
            ));
        }
        let capacitor = if self.amplifier.is_some() {
            "Integrator capacitance"
        } else {
            "Gyrator capacitance"
        };
        Ok(Settings {
            selectivity: self.selectivity,
            approximation: self.approximation,
            realisation: self.realisation,
            series_first: self.series_first,
            amplifier: self
                .amplifier
                .as_ref()
                .map(amplifier::specification)
                .transpose()?,
            pass_db: value("Passband loss", &self.pass_db, "dB")?,
            stop_db: value("Stopband loss", &self.stop_db, "dB")?,
            pass_db2: extra_loss("Passband 2 loss", self.pass_db2.as_deref())?,
            stop_db2: extra_loss("Stopband 2 loss", self.stop_db2.as_deref())?,
            edges: labels
                .iter()
                .zip(&self.edges)
                .map(|(label, edge)| value(&format!("{label} edge"), edge, "Hz"))
                .collect::<Result<_, _>>()?,
            resistance: value("Source resistance", &self.resistance, "Ω")?,
            capacitance: value(
                capacitor,
                if active {
                    &self.capacitance
                } else {
                    CAPACITANCE
                },
                "F",
            )?,
            start_hz: value("Sweep start", &self.start_hz, "Hz")?,
            stop_hz: value("Sweep stop", &self.stop_hz, "Hz")?,
        })
    }
}

#[wasm_bindgen]
pub fn filter_specification(inputs: &str) -> Result<String, JsError> {
    let settings: Settings<String> = serde_json::from_str(inputs)?;
    Ok(serde_json::to_string(&settings.specification()?)?)
}

// Only editable fields can cross the file boundary, never the DTB, preview or netlist.
#[derive(Deserialize, Serialize)]
struct SettingsFile {
    format: String,
    settings: Settings<String>,
}

#[wasm_bindgen]
pub fn check_filter_size(bytes: f64) -> Result<(), JsError> {
    // JSON can encode one control character in six ASCII bytes.
    if bytes > 6.0_f64.mul_add(f64::from(amplifier::MAX_SOURCE), 16_384.0) {
        return Err(JsError::new("Filter settings exceed the file size limit."));
    }
    Ok(())
}

#[wasm_bindgen]
pub fn filter_settings_text(inputs: &str) -> Result<String, JsError> {
    let settings: Settings<String> = serde_json::from_str(inputs)?;
    settings.specification()?;
    let text = serde_json::to_string_pretty(&SettingsFile {
        format: FORMAT.into(),
        settings,
    })?;
    check_filter_size(f64::from(u32::try_from(text.len())?))?;
    Ok(text)
}

#[wasm_bindgen]
pub fn read_filter_settings(text: &str) -> Result<String, JsError> {
    let data: SettingsFile =
        serde_json::from_str(text).map_err(|_| JsError::new(SETTINGS_ERROR))?;
    if data.format != FORMAT {
        return Err(JsError::new(SETTINGS_ERROR));
    }
    data.settings.specification()?;
    Ok(serde_json::to_string(&data.settings)?)
}
