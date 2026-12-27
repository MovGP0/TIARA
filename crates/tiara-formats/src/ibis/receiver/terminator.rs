//! IBIS 5.0 pp. 62–63. Shunt resistors use the corresponding clamp
//! references. The series RC network returns to absolute ground.
#[cfg(test)]
mod tests;

use super::{
    Corner, DeviceLibrary, IvTable, Parasitics, Record, Sample, SelectedPin, clamp, invalid, io,
    reference, validate, wire,
};

#[derive(Debug)]
#[non_exhaustive]
pub struct Terminator<'a> {
    pub selected: SelectedPin<'a>,
    pub ground_reference: f64,
    pub power_reference: Option<f64>,
    pub die_capacitance: f64,
    pub rgnd: Option<f64>,
    pub rpower: Option<f64>,
    pub rac: Option<f64>,
    pub cac: Option<f64>,
    ground: Vec<Sample>,
    power: Vec<Sample>,
}

impl Terminator<'_> {
    #[must_use]
    pub fn ground(&self) -> &[Sample] {
        &self.ground
    }

    #[must_use]
    pub fn power(&self) -> &[Sample] {
        &self.power
    }

    #[must_use]
    pub const fn parasitics(&self) -> Parasitics {
        self.selected.parasitics
    }

    #[must_use]
    pub const fn uses_power(&self) -> bool {
        self.rpower.is_some() || !self.power.is_empty()
    }

    #[must_use]
    pub const fn uses_ground_reference(&self) -> bool {
        self.ground_reference != 0.0 && (self.rgnd.is_some() || !self.ground.is_empty())
    }

    /// Rail declarations alone are not resistive or nonlinear loads.
    #[must_use]
    pub const fn package_only(&self) -> bool {
        self.die_capacitance == 0.0
            && self.ground.is_empty()
            && self.rgnd.is_none()
            && self.rac.is_none()
            && !self.uses_power()
    }
}

// These keywords survive as named headers in the lossless IBIS record set.
// Only values in the selected model may determine the termination network.
fn branches(file: &wire::IbisFile, selected: &SelectedPin<'_>) -> io::Result<[Option<f64>; 4]> {
    let mut values = [None; 4];
    let mut active = false;
    for row in &file.records {
        let Record::Header { keyword, argument } = row else {
            continue;
        };
        match keyword.as_str() {
            "MODEL" => active = argument == &selected.model.name,
            "COMPONENT" | "MODEL SELECTOR" | "END" => active = false,
            name if active => {
                if let Some(i) = ["RGND", "RPOWER", "RAC", "CAC"]
                    .iter()
                    .position(|key| *key == name)
                {
                    values[i] = Some(branch(name, argument, selected.corner)?);
                }
            }
            _ => {}
        }
    }
    if values[2].is_some() != values[3].is_some() {
        return Err(invalid(
            "IBIS series termination requires both [Rac] and [Cac].",
        ));
    }
    Ok(values)
}

fn branch(name: &str, text: &str, corner: Corner) -> io::Result<f64> {
    let mut fields = text.split_ascii_whitespace();
    let (Some(typical), Some(minimum), Some(maximum), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(invalid(format!("IBIS [{name}] requires three values.")));
    };
    let parse = |s: &str| {
        wire::number(s)
            .ok()
            .filter(|&v| v > 0.0 && v.recip().is_finite())
            .ok_or_else(|| invalid(format!("Invalid or non-positive IBIS [{name}] value {s}.")))
    };
    let typical = parse(typical)?;
    let bound = |s: &str| {
        if s.eq_ignore_ascii_case("NA") {
            Ok(typical)
        } else {
            parse(s)
        }
    };
    Ok(corner.value(super::super::TypMinMax::new(
        typical,
        bound(minimum)?,
        bound(maximum)?,
    )))
}

impl DeviceLibrary {
    /// Resolve a passive terminator, retaining package-only models with no die load.
    ///
    /// # Errors
    /// Rejects unsupported sections, ambiguous topology or invalid corner values.
    pub fn terminator(
        &self,
        component: &str,
        pin: &str,
        choice: Option<&str>,
        corner: Corner,
    ) -> io::Result<Terminator<'_>> {
        let selected = self.library.select_pin(component, pin, choice, corner)?;
        let model = selected.model;
        if !model.model_type.eq_ignore_ascii_case("Terminator") {
            return Err(invalid(format!(
                "IBIS model {} is not a Terminator.",
                model.name
            )));
        }
        let fields = validate(&self.file, &selected)?;
        if ["POLARITY", "VINL", "VINH", "MODEL SPEC"]
            .iter()
            .any(|key| fields.contains(*key))
        {
            return Err(invalid(
                "Unsupported logic properties on an IBIS terminator.",
            ));
        }
        let [rgnd, rpower, rac, cac] = branches(&self.file, &selected)?;
        let die_capacitance = model
            .die_capacitance
            .map(|v| corner.value(v))
            .filter(|&v| v >= 0.0)
            .ok_or_else(|| invalid("Missing or negative IBIS terminator C_comp."))?;
        let params = model.receiver;
        let ground_reference = reference(params.ground_reference, corner, Some(0.0), "GND")?;
        let power_reference = if params.power_reference.is_some()
            || model.voltage_range.is_some()
            || rpower.is_some()
            || fields.contains("POWER CLAMP")
        {
            Some(reference(
                params.power_reference,
                corner,
                model.voltage_range.map(|v| corner.value(v)),
                "POWER",
            )?)
        } else {
            None
        };
        if power_reference.is_some_and(|power| power <= ground_reference) {
            return Err(invalid("IBIS POWER reference must exceed GND reference."));
        }
        let ground = clamp(
            model,
            corner,
            IvTable::GroundClamp,
            ground_reference,
            fields.contains("GND CLAMP"),
        )?;
        let power = clamp(
            model,
            corner,
            IvTable::PowerClamp,
            power_reference.unwrap_or_default(),
            fields.contains("POWER CLAMP"),
        )?;
        if let (Some(g0), Some(g1), Some(p0), Some(p1)) =
            (ground.first(), ground.last(), power.first(), power.last())
            && g0.die_voltage.max(p0.die_voltage) >= g1.die_voltage.min(p1.die_voltage)
        {
            return Err(invalid(
                "IBIS clamp tables have no common voltage interval.",
            ));
        }
        let term = Terminator {
            selected,
            ground_reference,
            power_reference,
            die_capacitance,
            rgnd,
            rpower,
            rac,
            cac,
            ground,
            power,
        };
        if term.package_only() && term.parasitics().capacitance == 0.0 {
            return Err(invalid("IBIS terminator has no connected load."));
        }
        Ok(term)
    }
}
