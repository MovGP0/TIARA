//! Nominal values and transient startup values in native stock records.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::properties::{
    EXPRESSION_VERSION, NominalValue, SavedScalar, numeric_value, scalar_offset,
};
use crate::global_parameters::Bindings;
use crate::stock_components::{CHARGED_CAPACITOR_TAG, ENERGY_STORING_INDUCTOR_TAG};

const STARTUP_OPTION_VERSION: u16 = 0x40;
const PROPERTY_STATE_VERSION: u16 = 0x35;
const STORAGE_PRESET_VERSION: u16 = 0x34;

pub const fn is_passive(tag: u16) -> bool {
    matches!(
        tag,
        0x020a..=0x020c | CHARGED_CAPACITOR_TAG | ENERGY_STORING_INDUCTOR_TAG
    )
}

/// Locates the first property of a verified native resistor, capacitor, or inductor.
pub(super) fn nominal_offset(tag: u16, version: u16, header: &[u8]) -> Option<usize> {
    if !is_passive(tag) || !(0x21..=0x47).contains(&version) {
        return None;
    }
    scalar_offset(version, header)
}

/// The nominal value of a passive that the linear solver can represent.
///
/// A capacitor may also carry a finite leakage resistance (`RPar`) across its
/// terminals and an inductor a winding resistance (`RSer`) in series. Absent
/// losses are `None`: an infinite `RPar` or a zero `RSer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    nominal: SavedScalar,
    parallel: Option<SavedScalar>,
    series: Option<SavedScalar>,
}

const PARALLEL_INVALID: &str = "its parallel resistance (RPar) must be finite and positive";
const SERIES_INVALID: &str = "its series resistance (RSer) must be finite and non-negative";
/// The property grid treats an `RPar` of at least 1e30 Ω as an open circuit.
const OPEN_RESISTANCE: f64 = 1e30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupField {
    tag: u16,
    version: u16,
    bytes: Vec<u8>,
}

/// A saved capacitor voltage or inductor current and whether it is applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorageStartup {
    pub value: String,
    pub enabled: bool,
}

impl Model {
    #[cfg(test)]
    pub fn value(&self, current_text: &str) -> Result<f64, &'static str> {
        positive(self.nominal.value(current_text)?)
    }

    pub(crate) fn value_with(
        &self,
        current_text: &str,
        bindings: &Bindings,
        stepped: Option<f64>,
    ) -> Result<f64, String> {
        let value = stepped.map_or_else(|| self.nominal.value_with(current_text, bindings), Ok)?;
        positive(value).map_err(str::to_owned)
    }

    /// The finite capacitor leakage resistance, or `None` when `RPar` is open.
    pub(crate) fn parallel_resistance(&self, bindings: &Bindings) -> Result<Option<f64>, String> {
        let Some(saved) = &self.parallel else {
            return Ok(None);
        };
        let ohms = saved
            .resolve(bindings)
            .map_err(|why| format!("{PARALLEL_INVALID}: {why}"))?;
        if !ohms.is_finite() || ohms <= 0.0 {
            return Err(PARALLEL_INVALID.into());
        }
        Ok((ohms < OPEN_RESISTANCE).then_some(ohms))
    }

    /// The inductor winding resistance, or `None` when `RSer` is zero.
    pub(crate) fn series_resistance(&self, bindings: &Bindings) -> Result<Option<f64>, String> {
        let Some(saved) = &self.series else {
            return Ok(None);
        };
        let ohms = saved
            .resolve(bindings)
            .map_err(|why| format!("{SERIES_INVALID}: {why}"))?;
        if !ohms.is_finite() || ohms < 0.0 {
            return Err(SERIES_INVALID.into());
        }
        Ok((ohms > 0.0).then_some(ohms))
    }
}

impl StartupField {
    pub(crate) fn initial_value(&self, bindings: &Bindings) -> Result<Option<f64>, String> {
        let (value, option) = self.scalar().ok_or(MODEL_LAYOUT)?;
        if option == 0 {
            SavedScalar::from_property(&value)
                .resolve(bindings)
                .map(Some)
        } else {
            require_zero(&value, self.unsupported_option())
                .map(|()| None)
                .map_err(str::to_owned)
        }
    }

    pub(crate) fn properties(&self) -> Option<StorageStartup> {
        let (value, option) = self.scalar()?;
        if option == 1 {
            require_zero(&value, self.unsupported_option()).ok()?;
        }
        Some(StorageStartup {
            value: value.display_text(),
            enabled: option == 0,
        })
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub(crate) const fn can_disable(&self) -> bool {
        self.version >= STARTUP_OPTION_VERSION
    }

    pub(crate) fn with_startup(
        &self,
        startup: &StorageStartup,
        bindings: &Bindings,
    ) -> Result<Self, String> {
        let current = self
            .properties()
            .ok_or("its native startup value cannot be edited")?;
        if &current == startup {
            return Ok(self.clone());
        }
        let mut updated = self.clone();
        updated.replace(startup, bindings)?;
        Ok(updated)
    }

    fn scalar(&self) -> Option<(NominalValue<'_>, u8)> {
        let at = usize::from(self.version >= PROPERTY_STATE_VERSION);
        let (value, option, tail) =
            NominalValue::read_scalar(self.version, self.bytes.get(at..)?, self.can_disable())?;
        // FUN_01cf7770 supplies an explicit option 0 for pre-0x40 presets.
        tail.is_empty().then_some((value, option.unwrap_or(0)))
    }

    const fn unsupported_option(&self) -> &'static str {
        if matches!(self.tag, 0x020b | CHARGED_CAPACITOR_TAG) {
            "its saved initial capacitor voltage has an unsupported option"
        } else {
            "its saved initial inductor current has an unsupported option"
        }
    }

    fn replace(&mut self, startup: &StorageStartup, bindings: &Bindings) -> Result<(), String> {
        if !startup.enabled && !self.can_disable() {
            return Err("Enter zero to clear the preset in this native revision.".into());
        }
        let text = if startup.enabled {
            startup.value.trim()
        } else {
            "0"
        };
        if text.is_empty()
            || text.len() > 256
            || !text.is_ascii()
            || text.contains(['\0', '\r', '\n'])
        {
            return Err("Use one numeric startup value of at most 256 ASCII bytes.".into());
        }
        let number = match numeric_value(text) {
            Some(number) => number,
            None if self.version >= EXPRESSION_VERSION => bindings.evaluate(text)?,
            None => return Err("This native revision needs a numeric startup value.".into()),
        };
        if !number.is_finite() {
            return Err("The startup value must be finite.".into());
        }
        let mut bytes = self.bytes[..usize::from(self.version >= PROPERTY_STATE_VERSION)].to_vec();
        bytes.extend(number.to_le_bytes());
        if self.can_disable() {
            bytes.push(u8::from(!startup.enabled));
        }
        if self.version >= EXPRESSION_VERSION {
            let size = u16::try_from(text.len() + 1).map_err(|why| why.to_string())?;
            bytes.extend(size.to_le_bytes());
            bytes.extend(text.bytes());
            bytes.push(0);
        }
        self.bytes = bytes;
        Ok(())
    }
}

fn positive(number: f64) -> Result<f64, &'static str> {
    if number > 0.0 {
        Ok(number)
    } else {
        Err("its nominal value must be finite and positive")
    }
}

/// Display and startup fields survive even when a separate model property
/// (such as a temperature coefficient) prevents linear simulation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fields {
    pub(crate) startup: Option<StartupField>,
    pub(crate) tolerance: Option<Tolerance>,
}

/// Only a proven, finite, positive percentage may cross the draft file boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Tolerance(u32);

impl TryFrom<f32> for Tolerance {
    type Error = &'static str;

    fn try_from(percent: f32) -> Result<Self, Self::Error> {
        (percent.is_finite() && percent > 0.0)
            .then_some(Self(percent.to_bits()))
            .ok_or("Expected a positive finite tolerance percentage.")
    }
}

impl From<Tolerance> for f32 {
    fn from(value: Tolerance) -> Self {
        Self::from_bits(value.0)
    }
}

const MODEL_LAYOUT: &str = "its native passive model layout is incomplete or unsupported";

/// Qualifies the native record before deriving simulation eligibility and the
/// startup property. A loss, temperature, or fault the solver cannot apply
/// does not make the correctly framed startup field ambiguous.
pub(super) fn read(tag: u16, version: u16, header: &[u8]) -> (Result<Model, &'static str>, Fields) {
    match read_layout(tag, version, header) {
        Ok(layout) => (
            layout.simulation.map(|()| Model {
                nominal: SavedScalar::from_property(&layout.nominal),
                parallel: layout.parallel,
                series: layout.series,
            }),
            Fields {
                startup: layout.startup.map(|range| StartupField {
                    tag,
                    version,
                    bytes: header[range].to_vec(),
                }),
                tolerance: layout.tolerance,
            },
        ),
        Err(why) => (Err(why), Fields::default()),
    }
}

pub(super) fn startup_range(tag: u16, version: u16, header: &[u8]) -> Option<Range<usize>> {
    read_layout(tag, version, header).ok()?.startup
}

struct Layout<'a> {
    nominal: NominalValue<'a>,
    startup: Option<Range<usize>>,
    tolerance: Option<Tolerance>,
    parallel: Option<SavedScalar>,
    series: Option<SavedScalar>,
    simulation: Result<(), &'static str>,
}

fn read_layout(tag: u16, version: u16, header: &[u8]) -> Result<Layout<'_>, &'static str> {
    if matches!(tag, CHARGED_CAPACITOR_TAG | ENERGY_STORING_INDUCTOR_TAG) && version < 0x42 {
        return Err("its native energy-storage layout predates revision 0x42");
    }
    let at = nominal_offset(tag, version, header).ok_or(MODEL_LAYOUT)?;
    if version >= PROPERTY_STATE_VERSION && header[at - 1] > 1 {
        return Err("its nominal parameter has an unsupported state");
    }
    let (nominal, _, tail) =
        NominalValue::read_scalar(version, &header[at..], false).ok_or(MODEL_LAYOUT)?;
    // TINA saves the relative tolerance in percent directly after the nominal
    // scalar. Only Uniform and Gaussian are symmetric. General has 19 more
    // bytes and can describe asymmetric limits or a group tolerance.
    let (bytes, tail) = tail.split_first_chunk::<4>().ok_or(MODEL_LAYOUT)?;
    let percent = f32::from_le_bytes(*bytes);
    let (&distribution, tail) = tail.split_first().ok_or(MODEL_LAYOUT)?;
    let tolerance = if distribution <= 1 {
        Tolerance::try_from(percent).ok()
    } else {
        None
    };
    let mut fields = Properties {
        version,
        parallel: None,
        series: None,
        simulation: Ok(()),
        tail: match distribution {
            0 | 1 => tail,
            2 => tail.get(19..).ok_or(MODEL_LAYOUT)?,
            _ => return Err("its tolerance distribution is unsupported"),
        },
    };

    // TEnergyCap and TEnergyInd store the startup property immediately after
    // the nominal tolerance, followed by the fault field.
    let startup = match tag {
        CHARGED_CAPACITOR_TAG | ENERGY_STORING_INDUCTOR_TAG => {
            Some(fields.startup_field(header.len())?)
        }
        _ => fields.stock_properties(tag, header.len())?,
    };
    if fields.mode()? != 0 {
        fields.refuse("its component fault state is unsupported");
    }
    if !fields.tail.is_empty() {
        return Err(MODEL_LAYOUT);
    }
    Ok(Layout {
        nominal,
        tolerance,
        startup,
        parallel: fields.parallel,
        series: fields.series,
        simulation: fields.simulation,
    })
}

struct Properties<'a> {
    version: u16,
    tail: &'a [u8],
    parallel: Option<SavedScalar>,
    series: Option<SavedScalar>,
    simulation: Result<(), &'static str>,
}

impl<'a> Properties<'a> {
    fn stock_properties(
        &mut self,
        tag: u16,
        length: usize,
    ) -> Result<Option<Range<usize>>, &'static str> {
        match tag {
            0x020a => {
                // FUN_01cf7770 imports the default maximum power before 0x2d.
                if self.version >= 0x2d {
                    self.scalar()?;
                }
            }
            0x020b => {
                // Option 1 selects the infinite RPar; its cached number is
                // stale and ignored. Option 0 keeps the entered resistance.
                let (parallel, option) = self.optional_scalar()?;
                let explicit_infinite = parallel.number.is_finite()
                    && parallel.number >= OPEN_RESISTANCE
                    && numeric_value(&parallel.display_text())
                        .is_some_and(|number| number >= OPEN_RESISTANCE);
                if option == 0 && !explicit_infinite {
                    self.parallel = Some(SavedScalar::from_property(&parallel));
                }
            }
            0x020c => {
                let series = self.scalar()?;
                if require_zero(&series, SERIES_INVALID).is_err() {
                    self.series = Some(SavedScalar::from_property(&series));
                }
            }
            _ => return Err(MODEL_LAYOUT),
        }
        // The pre-0x34 property array uses the original defaults for
        // startup and ratings (FUN_01cf7770, LAB_01cf93d6).
        let ratings_saved = self.version >= STORAGE_PRESET_VERSION;
        let startup = if tag != 0x020a && ratings_saved {
            Some(self.startup_field(length)?)
        } else {
            None
        };
        if self.mode()? != 0 {
            self.refuse("its absolute component temperature is unsupported");
        }
        self.require_zero("its component temperature offset is unsupported")?;
        self.require_zero("its linear temperature coefficient is unsupported")?;
        self.require_zero("its quadratic temperature coefficient is unsupported")?;
        if tag == 0x020a {
            self.require_zero("its exponential temperature coefficient is unsupported")?;
        }
        if ratings_saved {
            self.scalar()?;
            if tag != 0x020a {
                self.scalar()?;
            }
        }
        Ok(startup)
    }

    fn field(&self) -> Result<&'a [u8], &'static str> {
        if self.version < PROPERTY_STATE_VERSION {
            return Ok(self.tail);
        }
        let (&state, body) = self.tail.split_first().ok_or(MODEL_LAYOUT)?;
        if state > 1 {
            return Err("a native passive parameter has an unsupported state");
        }
        Ok(body)
    }

    fn mode(&mut self) -> Result<u8, &'static str> {
        let (&mode, rest) = self.field()?.split_first().ok_or(MODEL_LAYOUT)?;
        self.tail = rest;
        Ok(mode)
    }

    fn scalar(&mut self) -> Result<NominalValue<'a>, &'static str> {
        let (value, _, tail) =
            NominalValue::read_scalar(self.version, self.field()?, false).ok_or(MODEL_LAYOUT)?;
        self.tail = tail;
        Ok(value)
    }

    fn optional_scalar(&mut self) -> Result<(NominalValue<'a>, u8), &'static str> {
        let (value, Some(option @ (0 | 1)), tail) =
            NominalValue::read_scalar(self.version, self.field()?, true).ok_or(MODEL_LAYOUT)?
        else {
            return Err(MODEL_LAYOUT);
        };
        self.tail = tail;
        Ok((value, option))
    }

    fn require_zero(&mut self, reason: &'static str) -> Result<(), &'static str> {
        if require_zero(&self.scalar()?, reason).is_err() {
            self.refuse(reason);
        }
        Ok(())
    }

    const fn refuse(&mut self, reason: &'static str) {
        if self.simulation.is_ok() {
            self.simulation = Err(reason);
        }
    }

    fn startup_field(&mut self, length: usize) -> Result<Range<usize>, &'static str> {
        let start = length - self.tail.len();
        if self.version >= STARTUP_OPTION_VERSION {
            self.optional_scalar()?;
        } else {
            self.scalar()?;
        }
        Ok(start..length - self.tail.len())
    }
}

fn require_zero(value: &NominalValue<'_>, reason: &'static str) -> Result<(), &'static str> {
    if value.number == 0.0 && numeric_value(&value.display_text()) == Some(0.0) {
        Ok(())
    } else {
        Err(reason)
    }
}
