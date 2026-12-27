//! Selection-aware IBIS projection. Keep the original records beside the
//! catalogue so unsupported electrical sections cannot disappear in mapping.
use super::{Corner, CornerValues, Ibis, IvTable, Library, Model, Parasitics, SelectedPin};
use std::collections::BTreeSet;
use std::io;
use tiara_format_ibis::{self as wire, IbisFile, Record};
use tiara_format_ports::ImportMapper;

mod driver;
pub use driver::Driver;
mod terminator;
pub use terminator::Terminator;

pub struct DeviceLibrary {
    file: IbisFile,
    library: Library,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub die_voltage: f64,
    /// Positive into the receiver.
    pub current: f64,
}

/// Input loading model at a single process corner. Voltages are absolute.
/// Both clamp tables are in ascending die-voltage order.
#[derive(Debug)]
#[non_exhaustive]
pub struct Receiver<'a> {
    pub selected: SelectedPin<'a>,
    pub ground_reference: f64,
    pub power_reference: f64,
    pub input_low: Option<f64>,
    pub input_high: Option<f64>,
    pub die_capacitance: f64,
    ground: Vec<Sample>,
    power: Vec<Sample>,
}

impl Receiver<'_> {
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
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

impl DeviceLibrary {
    /// # Errors
    /// Invalid records or data the library mapper cannot represent.
    pub fn read(bytes: &[u8]) -> io::Result<Self> {
        let file = wire::decode(bytes)?;
        check_owners(&file)?;
        let library = Ibis.to_model(&file)?;
        Ok(Self { file, library })
    }

    #[must_use]
    pub const fn library(&self) -> &Library {
        &self.library
    }

    /// # Errors
    /// Requires a unique Input or I/O model with supported electrical data.
    pub fn receiver(
        &self,
        component: &str,
        pin: &str,
        choice: Option<&str>,
        corner: Corner,
    ) -> io::Result<Receiver<'_>> {
        let selected = self.library.select_pin(component, pin, choice, corner)?;
        let model = selected.model;
        if model.model_type.eq_ignore_ascii_case("I/O") {
            return self.driver_pin(selected).map(Driver::into_receiver);
        }
        if !model.model_type.eq_ignore_ascii_case("Input") {
            return Err(invalid(format!(
                "IBIS model {} has unsupported Model_type '{}'.",
                model.name, model.model_type
            )));
        }
        let fields = validate(&self.file, &selected)?;
        let params = model.receiver;
        let ground_reference = reference(params.ground_reference, corner, Some(0.0), "GND")?;
        let power_reference = reference(
            params.power_reference,
            corner,
            model.voltage_range.map(|v| corner.value(v)),
            "POWER",
        )?;
        if power_reference <= ground_reference {
            return Err(invalid("IBIS POWER reference must exceed GND reference."));
        }
        let (input_low, input_high) = thresholds(model, corner)?;
        let die_capacitance = model
            .die_capacitance
            .map(|v| corner.value(v))
            .filter(|&v| v >= 0.0)
            .ok_or_else(|| invalid("Missing or negative IBIS input C_comp."))?;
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
            power_reference,
            fields.contains("POWER CLAMP"),
        )?;
        validate_clamps(&ground, &power)?;
        Ok(Receiver {
            selected,
            ground_reference,
            power_reference,
            input_low,
            input_high,
            die_capacitance,
            ground,
            power,
        })
    }
}

fn validate_clamps(ground: &[Sample], power: &[Sample]) -> io::Result<()> {
    if ground.is_empty() && power.is_empty() {
        return Err(invalid("IBIS receiver has no clamp tables."));
    }
    if let (Some(g0), Some(g1), Some(p0), Some(p1)) =
        (ground.first(), ground.last(), power.first(), power.last())
        && g0.die_voltage.max(p0.die_voltage) >= g1.die_voltage.min(p1.die_voltage)
    {
        return Err(invalid(
            "IBIS clamp tables have no common voltage interval.",
        ));
    }
    Ok(())
}

fn thresholds(model: &Model, corner: Corner) -> io::Result<(Option<f64>, Option<f64>)> {
    let low = threshold(model.receiver.input_low, corner, &model.input_low)?;
    let high = threshold(model.receiver.input_high, corner, &model.input_high)?;
    if low.zip(high).is_some_and(|(lo, hi)| lo >= hi) {
        return Err(invalid("IBIS Vinl must be below Vinh."));
    }
    Ok((low, high))
}

const fn column(values: CornerValues, corner: Corner) -> Option<f64> {
    match corner {
        Corner::Typical => Some(values.typical),
        Corner::Minimum => values.minimum,
        Corner::Maximum => values.maximum,
    }
}

fn reference(
    values: Option<CornerValues>,
    corner: Corner,
    default: Option<f64>,
    rail: &str,
) -> io::Result<f64> {
    values
        .map_or(default, |v| column(v, corner))
        .ok_or_else(|| invalid(format!("Missing {corner:?} IBIS {rail} clamp reference.")))
}

fn threshold(
    values: Option<CornerValues>,
    corner: Corner,
    scalar: &str,
) -> io::Result<Option<f64>> {
    // [Model Spec] uses its own typical threshold for NA bounds.
    values.map_or_else(
        || {
            if scalar.is_empty() {
                Ok(None)
            } else {
                wire::number(scalar).map(Some)
            }
        },
        |v| Ok(Some(column(v, corner).unwrap_or(v.typical))),
    )
}

fn clamp(
    model: &Model,
    corner: Corner,
    kind: IvTable,
    rail: f64,
    declared: bool,
) -> io::Result<Vec<Sample>> {
    let source = model.table(kind);
    if !declared && source.is_empty() {
        return Ok(Vec::new());
    }
    if !declared
        || !(2..=100).contains(&source.len())
        || source.windows(2).any(|p| p[0].voltage >= p[1].voltage)
    {
        return Err(invalid(format!(
            "Invalid IBIS {kind:?} table length or voltage order."
        )));
    }
    let power = matches!(kind, IvTable::PowerClamp | IvTable::Pullup);
    // IBIS 4.0, pp. 38–39. Vtable = Vpower - Vdie for the upper
    // clamp. Reversing the voltage axis does not reverse current.
    let mut points: Vec<_> = source
        .iter()
        .map(|p| Sample {
            die_voltage: if power {
                rail - p.voltage
            } else {
                rail + p.voltage
            },
            current: corner.value(p.current),
        })
        .collect();
    if power {
        points.reverse();
    }
    if points.iter().any(|p| !p.die_voltage.is_finite())
        || points.windows(2).any(|p| {
            p[0].die_voltage >= p[1].die_voltage
                || !(p[1].die_voltage - p[0].die_voltage).is_finite()
                || !(p[1].current - p[0].current).is_finite()
        })
    {
        return Err(invalid(format!(
            "Invalid IBIS {kind:?} interval after applying its reference."
        )));
    }
    Ok(points)
}

fn once(seen: &mut BTreeSet<String>, key: String) -> io::Result<()> {
    if seen.contains(&key) {
        return Err(invalid(format!("Duplicate IBIS {key}.")));
    }
    seen.insert(key);
    Ok(())
}

// The general-purpose mapper appends records to the last owner of their
// kind. Reject misplaced data before resolving any names for simulation.
fn check_owners(file: &IbisFile) -> io::Result<()> {
    let mut owner = "";
    for row in &file.records {
        let valid = match row {
            Record::Header { keyword, .. } => match keyword.as_str() {
                "MODEL" | "COMPONENT" | "MODEL SELECTOR" => {
                    owner = keyword;
                    true
                }
                "PACKAGE" | "PACKAGE MODEL" | "PIN" => owner == "COMPONENT",
                _ => true,
            },
            Record::Pin { .. } | Record::Package { .. } => owner == "COMPONENT",
            Record::Choice { .. } => owner == "MODEL SELECTOR",
            Record::Other(_) => true,
            _ => owner == "MODEL",
        };
        if !valid {
            return Err(invalid(format!(
                "Misplaced electrical data in IBIS [{owner}]."
            )));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Preamble,
    Component,
    Model,
    Selector,
    Other,
}

fn validate(file: &IbisFile, pin: &SelectedPin<'_>) -> io::Result<BTreeSet<String>> {
    validate_electrical(file, pin, None)
}

fn validate_electrical(
    file: &IbisFile,
    pin: &SelectedPin<'_>,
    mut drive: Option<&mut driver::Fields>,
) -> io::Result<BTreeSet<String>> {
    let mut seen = BTreeSet::new();
    let mut scope = Scope::Preamble;
    let mut free_text = false;
    let mut section = "";
    for row in &file.records {
        if scope == Scope::Model
            && let Some(data) = drive.as_deref_mut()
            && data.consume(row, section, pin.corner, &mut seen)?
        {
            if let Record::Header { keyword, .. } = row {
                section = keyword;
            }
            continue;
        }
        if let Record::Header { keyword, argument } = row {
            section = keyword;
            free_text = false;
            match keyword.as_str() {
                "COMPONENT" if argument == &pin.component.name => scope = Scope::Component,
                "MODEL" if argument == &pin.model.name => scope = Scope::Model,
                "MODEL SELECTOR" if argument == &pin.pin.model => scope = Scope::Selector,
                "COMPONENT" | "MODEL" | "MODEL SELECTOR" | "END" => scope = Scope::Other,
                _ if scope == Scope::Other => (),
                "IBIS VER" | "FILE NAME" | "FILE REV" | "DATE" | "COMMENT CHAR"
                    if scope == Scope::Preamble => {}
                "SOURCE" | "NOTES" | "DISCLAIMER" | "COPYRIGHT" if scope == Scope::Preamble => {
                    free_text = true;
                }
                "MANUFACTURER" | "PACKAGE" | "PIN" if scope == Scope::Component => {
                    once(&mut seen, keyword.clone())?;
                }
                "RGND" | "RPOWER" | "RAC" | "CAC"
                    if scope == Scope::Model
                        && pin.model.model_type.eq_ignore_ascii_case("Terminator") =>
                {
                    once(&mut seen, keyword.clone())?;
                }
                "TEMPERATURE RANGE" | "GND CLAMP" | "POWER CLAMP" | "MODEL SPEC"
                    if scope == Scope::Model =>
                {
                    if keyword != "TEMPERATURE RANGE" && !argument.is_empty() {
                        return Err(invalid(format!("Unexpected IBIS [{keyword}] argument.")));
                    }
                    once(&mut seen, keyword.clone())?;
                }
                _ => {
                    return Err(invalid(format!(
                        "Unsupported IBIS [{keyword}] for {}.",
                        pin.model.name
                    )));
                }
            }
            continue;
        }
        if matches!(row, Record::VoltageRange(_) | Record::Receiver(..)) {
            section = "";
        }
        match row {
            _ if scope == Scope::Other => (),
            Record::Other(_) if free_text => (),
            Record::Other(text) => {
                return Err(invalid(format!(
                    "Unsupported IBIS data for {}: {text}",
                    pin.model.name
                )));
            }
            Record::Choice { .. } if scope == Scope::Selector => (),
            Record::Pin { .. } if scope == Scope::Component => (),
            Record::Package { key, .. } if scope == Scope::Component => {
                let name = key.to_ascii_uppercase();
                if !matches!(name.as_str(), "R_PKG" | "L_PKG" | "C_PKG") {
                    return Err(invalid(format!("Unknown IBIS package field {key}.")));
                }
                once(&mut seen, name)?;
            }
            Record::Current { .. } if scope == Scope::Model => (),
            Record::Property { key, .. } if scope == Scope::Model => {
                once(&mut seen, key.to_ascii_uppercase())?;
            }
            Record::Capacitance(_) if scope == Scope::Model => once(&mut seen, "C_comp".into())?,
            Record::VoltageRange(_) if scope == Scope::Model => {
                once(&mut seen, "Voltage Range".into())?;
            }
            Record::Receiver(field, _) if scope == Scope::Model => {
                once(&mut seen, format!("{field:?}"))?;
            }
            _ => {
                return Err(invalid(
                    "Unexpected IBIS record outside its owning section.",
                ));
            }
        }
    }
    Ok(seen)
}

#[cfg(test)]
mod tests;
