//! Single-ended push-pull drivers. Keep model-specific keywords local to
//! the selected model so opaque data on a different pin remains harmless.
use super::{
    BTreeSet, Corner, DeviceLibrary, IvTable, Parasitics, Receiver, Record, Sample, SelectedPin,
    clamp, invalid, io, once, reference, thresholds, validate_clamps, validate_electrical, wire,
};
use crate::ibis::RampPoint;

#[cfg(test)]
mod tests;

#[derive(Debug)]
#[non_exhaustive]
pub struct Driver<'a> {
    pub selected: SelectedPin<'a>,
    pub ground_reference: f64,
    pub power_reference: f64,
    pub pulldown_reference: f64,
    pub pullup_reference: f64,
    pub die_capacitance: f64,
    pub inverting: bool,
    /// None denotes an always-enabled Output.
    pub enable_active_high: Option<bool>,
    /// Selected input thresholds, for bidirectional I/O models only.
    pub input_low: Option<f64>,
    pub input_high: Option<f64>,
    pub load_ohms: f64,
    /// Measured 20–80 percent transitions with the specified ramp load.
    pub rise_seconds: f64,
    pub fall_seconds: f64,
    pub rise_volts: f64,
    pub fall_volts: f64,
    tables: [Vec<Sample>; 4],
}

impl<'a> Driver<'a> {
    // The disabled I/O buffer is the same die, package and clamp network.
    // Consume this selection to avoid projecting a second pin or corner.
    pub(super) fn into_receiver(mut self) -> Receiver<'a> {
        Receiver {
            selected: self.selected,
            ground_reference: self.ground_reference,
            power_reference: self.power_reference,
            input_low: self.input_low,
            input_high: self.input_high,
            die_capacitance: self.die_capacitance,
            ground: std::mem::take(&mut self.tables[IvTable::GroundClamp.index()]),
            power: std::mem::take(&mut self.tables[IvTable::PowerClamp.index()]),
        }
    }

    #[must_use]
    pub const fn parasitics(&self) -> Parasitics {
        self.selected.parasitics
    }

    #[must_use]
    pub fn ground(&self) -> &[Sample] {
        self.table(IvTable::GroundClamp)
    }

    #[must_use]
    pub fn power(&self) -> &[Sample] {
        self.table(IvTable::PowerClamp)
    }

    /// Additional GC terminal required when the ground clamp has its own rail.
    #[must_use]
    pub fn separate_ground_clamp(&self) -> Option<f64> {
        (!self.ground().is_empty()
            && self
                .ground_reference
                .total_cmp(&self.pulldown_reference)
                .is_ne())
        .then_some(self.ground_reference)
    }

    /// Additional PC terminal required when the power clamp has its own rail.
    #[must_use]
    pub fn separate_power_clamp(&self) -> Option<f64> {
        (!self.power().is_empty()
            && self
                .power_reference
                .total_cmp(&self.pullup_reference)
                .is_ne())
        .then_some(self.power_reference)
    }

    /// Die-referenced samples, positive into the device, in ascending voltage order.
    #[must_use]
    pub fn table(&self, kind: IvTable) -> &[Sample] {
        &self.tables[kind.index()]
    }
}

#[derive(Default)]
pub(super) struct Fields {
    pullup: Option<f64>,
    pulldown: Option<f64>,
    load: Option<f64>,
    enable: Option<bool>,
}

fn polarity(value: &str, high: &str, low: &str) -> io::Result<bool> {
    if value.eq_ignore_ascii_case(high) {
        Ok(true)
    } else if value.eq_ignore_ascii_case(low) {
        Ok(false)
    } else {
        Err(invalid(format!("Expected {high} or {low}, got {value}.")))
    }
}

fn rail(text: &str, corner: Corner) -> io::Result<f64> {
    let mut fields = text.split_ascii_whitespace();
    let (Some(typ), Some(min), Some(max), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(invalid("Expected three IBIS driver reference voltages."));
    };
    let optional = |v: &str| {
        if v.eq_ignore_ascii_case("NA") {
            Ok(None)
        } else {
            wire::number(v).map(Some)
        }
    };
    let values = [Some(wire::number(typ)?), optional(min)?, optional(max)?];
    values[corner as usize]
        .ok_or_else(|| invalid(format!("Missing {corner:?} IBIS drive reference.")))
}

impl Fields {
    pub(super) fn consume(
        &mut self,
        row: &Record,
        section: &str,
        corner: Corner,
        seen: &mut BTreeSet<String>,
    ) -> io::Result<bool> {
        match row {
            Record::Header { keyword, argument } => {
                match keyword.as_str() {
                    "PULLUP REFERENCE" => self.pullup = Some(rail(argument, corner)?),
                    "PULLDOWN REFERENCE" => self.pulldown = Some(rail(argument, corner)?),
                    "PULLUP" | "PULLDOWN" | "RAMP" if argument.is_empty() => (),
                    _ => return Ok(false),
                }
                once(seen, keyword.clone())?;
            }
            Record::Ramp { edge, .. } if section == "RAMP" => once(seen, format!("{edge:?} ramp"))?,
            Record::Other(text) => {
                let Some((key, value)) =
                    text.split_once(|c: char| c.is_ascii_whitespace() || c == '=')
                else {
                    return Ok(false);
                };
                let value = value.trim_ascii();
                let value = value.strip_prefix('=').unwrap_or(value).trim_ascii();
                let key = key.to_ascii_uppercase();
                match (section, key.as_str()) {
                    ("MODEL", "ENABLE") => {
                        self.enable = Some(polarity(value, "Active-High", "Active-Low")?);
                    }
                    ("RAMP", "R_LOAD") => self.load = Some(wire::number(value)?),
                    // Datasheet timing metadata, not elements of the driver.
                    ("MODEL", "VMEAS" | "VREF" | "RREF" | "CREF") => {
                        wire::number(value)?;
                    }
                    _ => return Ok(false),
                }
                once(seen, key)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn edge(samples: &[RampPoint], corner: Corner, label: &str) -> io::Result<(f64, f64)> {
    let [point] = samples else {
        return Err(invalid(format!("Expected one IBIS [Ramp] {label}.")));
    };
    let dv = corner.value(point.voltage);
    let dt = corner.value(point.time);
    if dv <= 0.0 || dt <= 0.0 || !(dv / dt).is_finite() {
        return Err(invalid(format!("Invalid IBIS [Ramp] {label}.")));
    }
    Ok((dv, dt))
}

impl DeviceLibrary {
    /// Resolve a push-pull Output, 3-state or I/O driver at one process corner.
    ///
    /// # Errors
    /// Missing drive data, unsupported electrical sections and ambiguous
    /// choices are rejected rather than substituted with ideal sources.
    pub fn driver(
        &self,
        component: &str,
        pin: &str,
        choice: Option<&str>,
        corner: Corner,
    ) -> io::Result<Driver<'_>> {
        let selected = self.library.select_pin(component, pin, choice, corner)?;
        self.driver_pin(selected)
    }

    pub(super) fn driver_pin<'a>(&self, selected: SelectedPin<'a>) -> io::Result<Driver<'a>> {
        let corner = selected.corner;
        let model = selected.model;
        let bidirectional = model.model_type.eq_ignore_ascii_case("I/O");
        let tristate = bidirectional || model.model_type.eq_ignore_ascii_case("3-state");
        if !tristate && !model.model_type.eq_ignore_ascii_case("Output") {
            return Err(invalid(format!(
                "Unsupported IBIS driver Model_type '{}'.",
                model.model_type
            )));
        }
        let mut fields = Fields::default();
        let declared = validate_electrical(&self.file, &selected, Some(&mut fields))?;
        if !tristate && fields.enable.is_some() {
            return Err(invalid(
                "IBIS Output has an Enable property but no three-state port.",
            ));
        }
        let inverting =
            !model.polarity.is_empty() && polarity(&model.polarity, "Inverting", "Non-Inverting")?;
        let load_ohms = fields.load.unwrap_or(50.0);
        if load_ohms <= 0.0 || !load_ohms.recip().is_finite() {
            return Err(invalid("Invalid IBIS [Ramp] R_load."));
        }
        let (rise_volts, rise_seconds) = edge(&model.rising_ramp, corner, "dV/dt_r")?;
        let (fall_volts, fall_seconds) = edge(&model.falling_ramp, corner, "dV/dt_f")?;
        let die_capacitance = model
            .die_capacitance
            .map(|v| corner.value(v))
            .filter(|&v| v >= 0.0)
            .ok_or_else(|| invalid("Missing or negative IBIS driver C_comp."))?;
        let supply = model.voltage_range.map(|v| corner.value(v));
        let params = model.receiver;
        if supply.is_none()
            && (fields.pullup.is_none()
                || fields.pulldown.is_none()
                || params.ground_reference.is_none()
                || params.power_reference.is_none())
        {
            return Err(invalid(
                "An IBIS driver needs [Voltage Range] or all four reference voltages.",
            ));
        }
        let ground_reference = reference(params.ground_reference, corner, Some(0.0), "GND")?;
        let power_reference = reference(params.power_reference, corner, supply, "POWER")?;
        let pulldown_reference = fields.pulldown.unwrap_or(0.0);
        let pullup_reference = fields
            .pullup
            .or(supply)
            .ok_or_else(|| invalid("Missing IBIS [Pullup Reference]."))?;
        if pullup_reference <= pulldown_reference || power_reference <= ground_reference {
            return Err(invalid(
                "IBIS upper references must exceed their lower references.",
            ));
        }
        let mut tables = std::array::from_fn(|_| Vec::new());
        for (kind, key, voltage) in [
            (IvTable::Pullup, "PULLUP", pullup_reference),
            (IvTable::Pulldown, "PULLDOWN", pulldown_reference),
            (IvTable::PowerClamp, "POWER CLAMP", power_reference),
            (IvTable::GroundClamp, "GND CLAMP", ground_reference),
        ] {
            let samples = clamp(model, corner, kind, voltage, declared.contains(key))?;
            if matches!(kind, IvTable::Pullup | IvTable::Pulldown) && samples.is_empty() {
                return Err(invalid(format!("Missing IBIS [{kind:?}] drive table.")));
            }
            tables[kind.index()] = samples;
        }
        let (input_low, input_high) = if bidirectional {
            validate_clamps(
                &tables[IvTable::GroundClamp.index()],
                &tables[IvTable::PowerClamp.index()],
            )?;
            thresholds(model, corner)?
        } else {
            (None, None)
        };
        Ok(Driver {
            selected,
            ground_reference,
            power_reference,
            pulldown_reference,
            pullup_reference,
            die_capacitance,
            inverting,
            enable_active_high: tristate.then_some(fields.enable.unwrap_or(true)),
            input_low,
            input_high,
            load_ohms,
            rise_seconds,
            fall_seconds,
            rise_volts,
            fall_volts,
            tables,
        })
    }
}
