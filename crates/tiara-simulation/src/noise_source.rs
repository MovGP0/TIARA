//! Unit input excitation on a temporary external Noise Analysis deck.

use crate::independent_source::{source_fields, starts_source_clause};

use crate::spice_netlist::Netlist;

/// Use only the named source to drive the small-signal transfer.
pub(super) fn with_unit_noise_input(deck: &Netlist, input: &str) -> Netlist {
    let mut excited = deck.clone();
    for line in &mut excited.lines {
        if let Some(normalized) = with_noise_excitation(line, input) {
            *line = normalized;
        }
    }
    excited
}

/// Keep the bias and waveform fields while replacing only the AC field.
pub(super) fn with_noise_excitation(line: &str, input: &str) -> Option<String> {
    let name = line.split_whitespace().next()?;
    if !matches!(
        name.as_bytes().first().map(u8::to_ascii_uppercase),
        Some(b'V' | b'I')
    ) {
        return None;
    }
    let (fields, code_end) = source_fields(line);
    if fields.len() < 3 {
        return None;
    }
    let ac = fields.iter().position(|field| {
        field.start >= fields[2].end && line[field.clone()].eq_ignore_ascii_case("AC")
    });
    let selected = name.eq_ignore_ascii_case(input);
    if ac.is_none() && !selected {
        return None;
    }
    let (left, right) = ac.map_or((code_end, code_end), |index| {
        let mut end = index + 1;
        if fields
            .get(end)
            .is_some_and(|field| &line[field.clone()] == "=")
        {
            end += 1;
        }
        // The magnitude and phase are both optional in SPICE.
        for _ in 0..2 {
            let Some(field) = fields.get(end) else {
                break;
            };
            let word = &line[field.clone()];
            if starts_source_clause(word)
                || fields
                    .get(end + 1)
                    .is_some_and(|next| &line[next.clone()] == "=")
            {
                break;
            }
            end += 1;
            if matches!(word, "+" | "-") && end < fields.len() {
                end += 1;
            }
        }
        (
            fields[index].start,
            fields.get(end).map_or(code_end, |field| field.start),
        )
    });
    let prefix = line[..left].trim_end_matches(|ch: char| ch.is_whitespace() || ch == ',');
    let suffix = line[right..].trim_start();
    let magnitude = u8::from(selected);
    let mut rewritten = format!("{prefix} AC {magnitude}");
    if !suffix.is_empty() {
        rewritten.push(' ');
        rewritten.push_str(suffix);
    }
    Some(rewritten)
}
