use std::ops::Range;

use crate::independent_source::source_fields;

pub struct InitialCondition<'a> {
    pub clause: Range<usize>,
    pub value: &'a str,
}

pub fn initial_condition<'a>(
    line: &'a str,
    device: &str,
) -> Result<Option<InitialCondition<'a>>, String> {
    let (fields, _) = source_fields(line);
    let mut keys =
        (4..fields.len()).filter(|&index| line[fields[index].clone()].eq_ignore_ascii_case("IC"));
    let Some(index) = keys.next() else {
        return Ok(None);
    };
    let Some([key, equals, value]) = fields.get(index..index + 3) else {
        return Err(format!("{device}: incomplete IC assignment"));
    };
    if &line[equals.clone()] != "=" || keys.next().is_some() {
        return Err(format!("{device}: malformed or duplicate IC assignment"));
    }
    Ok(Some(InitialCondition {
        clause: key.start..value.end,
        value: &line[value.clone()],
    }))
}

pub fn preset_value(device: &str, value: &str) -> Result<f64, String> {
    crate::expression::evaluate(value)
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("{device}: invalid initial condition {value:?}"))
}

pub fn oriented_pair<T: Ord>([from, to]: [T; 2]) -> ([T; 2], f64) {
    if from <= to {
        ([from, to], 1.0)
    } else {
        ([to, from], -1.0)
    }
}

pub fn check_parallel_presets(
    [from, to]: [&str; 2],
    (first, voltage): (&str, f64),
    (second, other_voltage): (&str, f64),
) -> Result<(), String> {
    let tolerance = 8.0 * f64::EPSILON * voltage.abs().max(other_voltage.abs());
    if (voltage - other_voltage).abs() > tolerance {
        return Err(format!(
            "{first} and {second}: conflicting saved initial voltages across {from} and {to}."
        ));
    }
    Ok(())
}
