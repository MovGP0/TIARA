//! Saved Parameter stepping mode and its native component or global axes.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Document, Error, FIRST_ANALYSIS_TAG, FIRST_COMPONENT_TAG, Id, NativeRecord, WIRE_RECORD_TAG,
    decode_container, is_projected_native_object, latin1, operating_point, read_i16, wire_points,
};

pub(super) const AXIS_TAG: u16 = 0xf287;
const MAX_CASES: usize = 100_000;

#[derive(Debug, Default)]
pub struct Case {
    pub(crate) components: BTreeMap<Id, f64>,
    pub(crate) globals: BTreeMap<String, f64>,
    pub(crate) label: String,
}

pub struct Steps {
    axes: Vec<BoundAxis>,
    pub(crate) count: usize,
    pub(crate) separate: bool,
    parallel: bool,
    pub(crate) settings: operating_point::Settings,
}

struct Axis {
    at: usize,
    component: i32,
    property: u8,
    unit: String,
    global: String,
    start: f64,
    end: f64,
    count: u16,
    scale: u8,
    custom: Vec<f64>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Component(Id),
    Global(String),
}

struct BoundAxis {
    axis: Axis,
    target: Target,
    name: String,
}

pub fn read(document: &Document) -> Result<Option<Steps>, String> {
    let source = document
        .native_source()
        .ok_or("The native circuit settings are unavailable.")?;
    let container = decode_container(source).map_err(|why| why.to_string())?;
    let records = &container.records;
    let Some(mode) = unique_record(records, operating_point::ANALYSIS_MODE_TAG, "analysis mode")?
    else {
        return Ok(None);
    };
    if operating_point::analysis_mode(mode)? != 2 {
        return Ok(None);
    }
    let (parallel, separate) = match mode.version {
        0x11..=0x17 => (false, false),
        _ => match (mode.data[10], mode.data[12]) {
            (parallel @ (0 | 1), separate @ (0 | 1)) => (parallel == 1, separate == 1),
            _ => {
                return Err(
                    "Saved Parameter stepping has invalid combination or separation flags.".into(),
                );
            }
        },
    };
    let record = unique_record(records, AXIS_TAG, "Parameter stepping axis")?
        .ok_or("Saved Parameter stepping has no axis settings.")?;
    let settings = super::current_run_settings(document, records, true)?;
    if super::header::parameter_rows(records).is_none() {
        return Err("The native global parameter assignments are invalid.".into());
    }
    let axes = bind_axes(document, records, axes(record)?)?;
    let count = if parallel {
        axes.iter().map(|axis| usize::from(axis.axis.count)).min()
    } else {
        axes.iter().try_fold(1_usize, |count, axis| {
            count.checked_mul(usize::from(axis.axis.count))
        })
    };
    let count = count
        .filter(|count| *count <= MAX_CASES)
        .ok_or_else(|| format!("Saved Parameter stepping exceeds {MAX_CASES} cases."))?;
    Ok(Some(Steps {
        axes,
        count,
        separate,
        parallel,
        settings,
    }))
}

fn unique_record<'a>(
    records: &'a [NativeRecord],
    tag: u16,
    name: &str,
) -> Result<Option<&'a NativeRecord>, String> {
    let mut matching = records.iter().filter(|record| record.tag == tag);
    let found = matching.next();
    if matching.next().is_some() {
        return Err(format!(
            "The circuit contains multiple native {name} records."
        ));
    }
    Ok(found)
}

// FUN_014aa0f0 reads the 27-byte header, one or two ANSI Pascal strings,
// then a signed count followed by binary64 custom values.
fn axes(record: &NativeRecord) -> Result<Vec<Axis>, String> {
    if !matches!(record.version, 0x12 | 0x13) {
        return Err(format!(
            "Unsupported native Parameter stepping axis revision 0x{:04X}.",
            record.version
        ));
    }
    let invalid = || "Incomplete native Parameter stepping axis settings.".to_owned();
    let count =
        usize::try_from(read_i16(&record.data, 0).ok_or_else(invalid)?).map_err(|_| invalid())?;
    let mut data = &record.data[2..];
    let mut axes = Vec::new();
    for _ in 0..count {
        let at = record.data.len() - data.len();
        let (header, tail) = data.split_at_checked(27).ok_or_else(invalid)?;
        let (unit, tail) = short_string(tail).ok_or_else(invalid)?;
        let (global, tail) = if record.version == 0x13 {
            short_string(tail).ok_or_else(invalid)?
        } else {
            (String::new(), tail)
        };
        let list_count =
            usize::try_from(read_i16(tail, 0).ok_or_else(invalid)?).map_err(|_| invalid())?;
        let (custom, tail) = tail[2..]
            .split_at_checked(list_count * 8)
            .ok_or_else(invalid)?;
        axes.push(Axis {
            at,
            component: i32::from_le_bytes(header[..4].try_into().map_err(|_| invalid())?),
            property: header[4],
            unit,
            global,
            start: f64::from_le_bytes(header[8..16].try_into().map_err(|_| invalid())?),
            end: f64::from_le_bytes(header[16..24].try_into().map_err(|_| invalid())?),
            count: u16::try_from(read_i16(header, 24).ok_or_else(invalid)?)
                .map_err(|_| invalid())?,
            scale: if header[26] == 2 && list_count == 0 {
                0
            } else {
                header[26]
            },
            custom: custom
                .chunks_exact(8)
                .map(|bytes| {
                    bytes
                        .try_into()
                        .map(f64::from_le_bytes)
                        .map_err(|_| invalid())
                })
                .collect::<Result<_, _>>()?,
        });
        data = tail;
    }
    if !data.is_empty() {
        return Err(invalid());
    }
    Ok(axes)
}

fn short_string(data: &[u8]) -> Option<(String, &[u8])> {
    let (&length, tail) = data.split_first()?;
    let (text, tail) = tail.split_at_checked(usize::from(length))?;
    Some((latin1(text.strip_suffix(&[0])?), tail))
}

// The selector walks electrical records in reverse stream order. Text,
// marker and wire projections only affect the stable TIARA object ID.
fn component_order(
    records: &[NativeRecord],
    id_at: impl Fn(u32) -> Option<u32>,
) -> Result<Vec<Option<u32>>, Error> {
    let mut order = Vec::new();
    let mut index = 1_u32;
    for record in records {
        if record.tag == WIRE_RECORD_TAG {
            let segments = wire_points(&record.data)?
                .windows(2)
                .filter(|points| points[0] != points[1])
                .count();
            index += u32::try_from(segments).map_err(|_| super::Error::NativeWriteUnsupported)?;
            continue;
        }
        let projected = is_projected_native_object(record);
        if (FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&record.tag) {
            order.push(projected.then(|| id_at(index)).flatten());
        }
        index += u32::from(projected);
    }
    order.reverse();
    Ok(order)
}

fn bind_axes(
    document: &Document,
    records: &[NativeRecord],
    axes: Vec<Axis>,
) -> Result<Vec<BoundAxis>, String> {
    if axes.is_empty() {
        return Err("Saved Parameter stepping has no axes.".into());
    }
    let order = component_order(records, |index| Some(document.native_id(index)))
        .map_err(|why| why.to_string())?;
    let mut targets = BTreeSet::new();
    axes.into_iter()
        .map(|axis| {
            let (target, name) = bind_axis(document, &order, &axis)?;
            if !targets.insert(target.clone()) {
                return Err(format!(
                    "Saved Parameter stepping targets {name} more than once."
                ));
            }
            axis.validate(&name)?;
            Ok(BoundAxis { axis, target, name })
        })
        .collect()
}

fn bind_axis(
    document: &Document,
    order: &[Option<u32>],
    axis: &Axis,
) -> Result<(Target, String), String> {
    if axis.component == -1 {
        let name = axis.global.trim();
        if name.is_empty() {
            return Err(format!(
                "Saved Parameter stepping has an unresolved axis ({:?}).",
                axis.unit
            ));
        }
        if !document
            .global_parameters()
            .rows
            .iter()
            .any(|row| row.name.trim().eq_ignore_ascii_case(name))
        {
            return Err(format!(
                "Saved Parameter stepping refers to missing global parameter {name:?}."
            ));
        }
        return Ok((Target::Global(name.to_ascii_lowercase()), name.to_owned()));
    }
    let id = usize::try_from(axis.component)
        .ok()
        .and_then(|index| order.get(index).copied().flatten());
    let part = id
        .and_then(|id| document.parts().iter().find(|part| part.id.number() == id))
        .ok_or_else(|| {
            format!(
                "Saved Parameter stepping refers to missing component index {} ({:?}).",
                axis.component, axis.unit
            )
        })?;
    let unit = match document.native_component_class(part.id) {
        Some(0x020a) => "Ohm",
        Some(0x020b) => "F",
        Some(0x020c) => "H",
        Some(0x020e | 0x0210) => "A",
        Some(0x020f | 0x0211) => "V",
        _ => "",
    };
    if part.hidden || axis.property != 1 || unit.is_empty() || !axis.unit.eq_ignore_ascii_case(unit)
    {
        return Err(format!(
            "{}: saved Parameter stepping property {} ({:?}) is unavailable.",
            part.label, axis.property, axis.unit
        ));
    }
    Ok((Target::Component(part.id), part.label.clone()))
}

impl Axis {
    fn validate(&self, name: &str) -> Result<(), String> {
        if self.count == 0 {
            return Err(format!("{name}: saved Parameter stepping has no values."));
        }
        let valid = match self.scale {
            0 => self.start.is_finite() && self.end.is_finite(),
            1 => {
                self.start.is_finite()
                    && self.end.is_finite()
                    && self.start != 0.0
                    && self.end != 0.0
                    && self.start.is_sign_positive() == self.end.is_sign_positive()
            }
            2 => {
                self.custom.len() == usize::from(self.count)
                    && self.custom.iter().all(|value| value.is_finite())
            }
            scale => {
                return Err(format!(
                    "{name}: saved Parameter stepping scale {scale} is unsupported."
                ));
            }
        };
        if !valid {
            return Err(format!(
                "{name}: saved Parameter stepping has an invalid range or list."
            ));
        }
        Ok(())
    }

    fn value(&self, index: u16, count: u16) -> f64 {
        if count == 1 {
            return self.start;
        }
        if self.scale == 2 {
            return self.custom[usize::from(index)];
        }
        if index == 0 {
            return self.start;
        }
        if index == count - 1 {
            return self.end;
        }
        let fraction = f64::from(index) / f64::from(count - 1);
        let inverse = 1.0 - fraction;
        if self.scale == 1 {
            (self
                .end
                .abs()
                .ln()
                .mul_add(fraction, self.start.abs().ln() * inverse))
            .exp()
            .copysign(self.start)
        } else {
            self.end.mul_add(fraction, self.start * inverse)
        }
    }
}

impl Steps {
    pub(crate) fn case(&self, index: usize) -> Result<Case, String> {
        let mut next = index;
        let mut case = Case::default();
        let mut labels = Vec::with_capacity(self.axes.len());
        for bound in &self.axes {
            let count = usize::from(bound.axis.count);
            let position = if self.parallel { index } else { next % count };
            next /= count;
            // FUN_012b4a50 traverses the first combinational axis fastest.
            // Parallel mode uses the shared minimum case count for interpolation
            // over each complete range, or the corresponding custom list entry.
            let count = if self.parallel {
                u16::try_from(self.count).map_err(|why| why.to_string())?
            } else {
                bound.axis.count
            };
            let position = u16::try_from(position).map_err(|why| why.to_string())?;
            let value = bound.axis.value(position, count);
            if !value.is_finite() {
                return Err(format!(
                    "{}: saved Parameter stepping produced a non-finite value.",
                    bound.name
                ));
            }
            match &bound.target {
                Target::Component(id) => {
                    case.components.insert(*id, value);
                }
                Target::Global(name) => {
                    case.globals.insert(name.clone(), value);
                }
            }
            let display = tiara_formats::numeric_format::format_display_value(value, 12);
            labels.push(format!("{} = {display}", bound.name));
        }
        case.label = format!("Case {} · {}", index + 1, labels.join(", "));
        Ok(case)
    }
}

/// Keeps axis targets attached to the original component when the codec
/// reorders component records. The remaining bytes stay untouched.
pub(super) fn remap(
    original: &[NativeRecord],
    encoded: &mut Vec<NativeRecord>,
    document: &Document,
    encoded_ids: &[u32],
) -> Result<(), Error> {
    if !original
        .iter()
        .any(|record| record.tag == AXIS_TAG && record.data.len() > 2)
    {
        return Ok(());
    }
    let previous = component_order(original, |index| Some(document.native_id(index)))?;
    let current = component_order(encoded, |index| {
        encoded_ids.get(index as usize - 1).copied()
    })?;
    if previous == current {
        return Ok(());
    }
    let active = original.iter().any(|record| {
        record.tag == operating_point::ANALYSIS_MODE_TAG
            && operating_point::analysis_mode(record) == Ok(2)
    });
    let positions: BTreeMap<_, _> = current
        .into_iter()
        .enumerate()
        .filter_map(|(index, id)| id.map(|id| (id, index)))
        .collect();
    let axis_index = encoded
        .iter()
        .position(|record| record.tag == AXIS_TAG && record.data.len() > 2)
        .ok_or(Error::NativeWriteUnsupported)?;
    if encoded
        .iter()
        .skip(axis_index + 1)
        .any(|record| record.tag == AXIS_TAG)
    {
        return Err(Error::NativeParameterSteps(
            "The circuit contains multiple native Parameter stepping axis records.".into(),
        ));
    }
    let record = &mut encoded[axis_index];
    if !active && !matches!(record.version, 0x12 | 0x13) {
        return Ok(());
    }
    for axis in axes(record).map_err(Error::NativeParameterSteps)? {
        let Ok(index) = usize::try_from(axis.component) else {
            continue;
        };
        let replacement = previous.get(index).copied().flatten()
                .and_then(|id| positions.get(&id).copied())
                .and_then(|index| i32::try_from(index).ok())
                .ok_or_else(|| Error::NativeParameterSteps(format!(
                    "Saved Parameter stepping target at component index {} ({:?}) was removed or cannot be identified.", axis.component, axis.unit
                )))?;
        record.data[axis.at..axis.at + 4].copy_from_slice(&replacement.to_le_bytes());
    }
    // The original reader resolves indexes as it loads F287. Keep the axis
    // record after newly appended component records, even if a target's
    // index happened to stay the same.
    if encoded[axis_index + 1..]
        .iter()
        .any(|record| (FIRST_COMPONENT_TAG..FIRST_ANALYSIS_TAG).contains(&record.tag))
    {
        let record = encoded.remove(axis_index);
        encoded.push(record);
    }
    Ok(())
}

#[cfg(test)]
#[path = "schematic_file_parameter_steps_tests.rs"]
mod tests;
