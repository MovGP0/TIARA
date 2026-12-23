//! `KiCad` 10 stores a comma-separated pad list or ranges in one number field.
use std::{collections::BTreeSet, io::Result};
use tiara_kicad_sexpr::invalid;

// Bound temporary expansion independently of the library-wide mapper budget.
const MAX_MEMBERS: usize = 4096;

fn endpoint(text: &str) -> Result<(&str, u32)> {
    let text = text.trim();
    let prefix = text.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = text[prefix.len()..]
        .parse()
        .map_err(|_| invalid("Expected a numeric suffix in pin range"))?;
    Ok((prefix, number))
}

pub fn stack_numbers(number: &str) -> Result<Option<Vec<String>>> {
    let Some(contents) = number.strip_prefix('[') else {
        return Ok(None);
    };
    let contents = contents
        .strip_suffix(']')
        .ok_or_else(|| invalid("Unclosed pin stack"))?;
    let mut pads = Vec::new();
    for member in contents.split(',').map(str::trim) {
        if member.is_empty() || member.contains(['[', ']']) || member.chars().count() > 257 {
            return Err(invalid("Invalid pin stack member"));
        }
        if let Some((from, to)) = member.split_once('-') {
            let (prefix, first) = endpoint(from)?;
            let (other, last) = endpoint(to)?;
            if prefix != other || first > last || other.contains('-') {
                return Err(invalid("Invalid pin stack range"));
            }
            if u64::from(last - first) >= (MAX_MEMBERS - pads.len()) as u64 {
                return Err(invalid("Too many pads in pin stack"));
            }
            // Listed identifiers keep leading zeroes. Range suffixes are integers.
            pads.extend((first..=last).map(|i| format!("{prefix}{i}")));
        } else {
            if pads.len() >= MAX_MEMBERS {
                return Err(invalid("Too many pads in pin stack"));
            }
            pads.push(member.to_owned());
        }
    }
    let mut seen = BTreeSet::new();
    for pad in &pads {
        if pad.chars().count() > 128 || pad.chars().any(char::is_control) || !seen.insert(pad) {
            return Err(invalid("Invalid or duplicate pad in pin stack"));
        }
    }
    Ok(Some(pads))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_mixed_ranges_in_source_order() -> Result<()> {
        assert_eq!(stack_numbers("A[3]")?, None);
        assert_eq!(
            stack_numbers("[01, 3-5, AA09-AA11, Q]")?,
            Some(
                ["01", "3", "4", "5", "AA9", "AA10", "AA11", "Q"]
                    .map(String::from)
                    .to_vec()
            )
        );
        Ok(())
    }

    #[test]
    fn rejects_ambiguous_or_unbounded_stacks() {
        for bad in [
            "[]",
            "[1,]",
            "[1",
            "[[1,2]]",
            "[3-1]",
            "[1-3,3]",
            "[A1-B3]",
            "[A-B]",
            "[1-2-3]",
            "[0-4294967295]",
            "[0-4095,Z]",
            "[1-99999999999999]",
        ] {
            assert!(stack_numbers(bad).is_err(), "{bad}");
        }
    }
}
