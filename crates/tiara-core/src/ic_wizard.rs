use std::io::{self, BufRead};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PinKind {
    Input = 0,
    Output = 1,
    InOut = 2,
    Power = 3,
    Buffer = 4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub name: String,
    pub kind: PinKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerGroup {
    First,
    Second,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PinLayout {
    pub input_group: Vec<Pin>,
    pub output_group: Vec<Pin>,
    pub first_power_group: Vec<Pin>,
    pub second_power_group: Vec<Pin>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParseSummary {
    pub appended: usize,
    pub ignored: usize,
}

/// Reimplements Ghidra function `FUN_01785360` at `0x01785360`.
///
/// The recovered format uses one-based field numbers and plain commas. It does
/// not define CSV quoting or escaped commas.
#[must_use]
pub fn comma_separated_field(line: &str, field_number: usize) -> &str {
    if field_number == 0 {
        return "";
    }
    line.split(',').nth(field_number - 1).unwrap_or_default()
}

/// Reimplements Ghidra function `FUN_01785490` at `0x01785490`.
///
/// Existing entries remain in `layout`. The caller supplies POWER routing
/// because the recovered evidence does not identify the two name tests.
///
/// # Errors
///
/// Returns the first line-read error from `reader`.
pub fn parse_vendor_pin_list<R, F>(
    reader: R,
    layout: &mut PinLayout,
    mut route_power: F,
) -> io::Result<ParseSummary>
where
    R: BufRead,
    F: FnMut(&str) -> PowerGroup,
{
    let mut summary = ParseSummary::default();
    for line in reader.lines() {
        let line = line?;
        let name = comma_separated_field(&line, 2).to_owned();
        let category = comma_separated_field(&line, 3).to_uppercase();
        let destination = match category.as_str() {
            "INPUT" => Some((&mut layout.input_group, PinKind::Input)),
            "INOUT" => Some((&mut layout.input_group, PinKind::InOut)),
            "BUFFER" => Some((&mut layout.input_group, PinKind::Buffer)),
            "OUTPUT" => Some((&mut layout.output_group, PinKind::Output)),
            "" => Some((&mut layout.output_group, PinKind::Buffer)),
            "POWER" => Some(match route_power(&name) {
                PowerGroup::First => (&mut layout.first_power_group, PinKind::Power),
                PowerGroup::Second => (&mut layout.second_power_group, PinKind::Power),
            }),
            _ => None,
        };
        if let Some((group, kind)) = destination {
            group.push(Pin { name, kind });
            summary.appended += 1;
        } else {
            summary.ignored += 1;
        }
    }
    Ok(summary)
}

#[must_use]
pub fn shorten_middle(value: &str, maximum_characters: usize) -> String {
    let character_count = value.chars().count();
    if character_count <= maximum_characters {
        return value.to_owned();
    }
    if maximum_characters <= 3 {
        return ".".repeat(maximum_characters);
    }
    let retained = maximum_characters - 3;
    let prefix_count = retained.div_ceil(2);
    let suffix_count = retained / 2;
    let prefix: String = value.chars().take(prefix_count).collect();
    let suffix: String = value
        .chars()
        .rev()
        .take(suffix_count)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("{prefix}...{suffix}")
}

#[cfg(test)]
#[path = "ic_wizard_tests.rs"]
mod ic_wizard_tests;
