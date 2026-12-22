//! Reaching one field of a delimited line by counting separators.
//!
//! Neither of these splits a line. Both walk it separator by separator until
//! they have counted far enough, and then work with what is left — which means
//! the position of a field is always recomputed from the start, and a caller
//! wanting several fields pays for each one separately.

/// Implements Ghidra function `FUN_012ed9f0` at `0x012ED9F0`.
///
/// Everything from one field to the end of the line.
///
/// Fields are numbered from one, and the first is the whole line. Each step
/// finds the next separator and throws away everything up to and including it,
/// so what comes back still carries every separator after the field asked for.
///
/// Asking past the end costs nothing and changes nothing: a step that finds no
/// separator deletes nothing and the next step finds no separator either, so
/// the answer settles on the last field however far past the end the number
/// goes.
#[must_use]
pub fn from_field(line: &str, separator: char, field: i32) -> String {
    let mut rest = line;
    for _ in 1..field {
        if let Some(position) = rest.find(separator) {
            rest = &rest[position + separator.len_utf8()..];
        }
    }
    rest.to_owned()
}

/// Implements Ghidra function `FUN_012edab0` at `0x012EDAB0`.
///
/// Puts something else in the place of one field.
///
/// The field is found by counting separators from the start, and what is put
/// back is everything before it, then the replacement, then everything from
/// the field's **second** character onward. So exactly one character of the
/// original is covered over, whatever the replacement's own length: this only
/// reads as a field replacement when the fields are one character each, which
/// is what the lines it is used on look like.
///
/// A field number of one names the first field, and past the end the counting
/// stops making progress and the replacement lands at the last separator.
#[must_use]
pub fn replace_single_character_field(
    line: &str,
    separator: char,
    field: i32,
    replacement: &str,
) -> String {
    let mut consumed = 0;
    let mut rest = line;
    for _ in 1..field {
        let Some(position) = rest.find(separator) else {
            break;
        };
        let step = position + separator.len_utf8();
        consumed += step;
        rest = &rest[step..];
    }

    let head = &line[..consumed];
    let tail_from = (consumed + 1).min(line.len());
    let tail = &line[next_boundary(line, tail_from)..];
    format!("{head}{replacement}{tail}")
}

/// The next place a string may be cut, at or after one byte.
///
/// Part of Ghidra function `FUN_012edab0` at `0x012EDAB0`.
///
/// The recovered code counts in characters that are all one unit wide, and
/// steps over exactly one of them. Stepping over one byte is the same thing
/// for everything it is used on, and for anything else this moves on to where
/// a cut is possible rather than refusing.
fn next_boundary(text: &str, from: usize) -> usize {
    let mut at = from.min(text.len());
    while at < text.len() && !text.is_char_boundary(at) {
        at += 1;
    }
    at
}

/// Implements Ghidra function `FUN_012f49c0` at `0x012F49C0`.
///
/// Takes one character off each end of a string, where it is there to take.
///
/// The two ends are not treated alike. The opening one is removed whenever the
/// string begins with the character. The closing one is removed only when the
/// character's **first** occurrence is the last character of what is left — so
/// a string carrying the character anywhere in the middle keeps its closing
/// one, and only a string with nothing else like it inside comes apart at both
/// ends.
///
/// A string left empty by the opening strip satisfies the closing test too in
/// the recovered code, because a character that is nowhere is at position zero
/// and the length is zero as well. Nothing comes of it either way: there is
/// nothing left to take.
///
/// The character itself is an untyped constant that did not survive, so the
/// caller says which it is.
#[must_use]
pub fn strip_surrounding(text: &str, character: char) -> String {
    let mut stripped = text;
    if stripped.starts_with(character) {
        stripped = &stripped[character.len_utf8()..];
    }

    let closing = stripped.len().saturating_sub(character.len_utf8());
    if stripped.find(character) == Some(closing) {
        stripped = &stripped[..closing];
    }
    stripped.to_owned()
}

#[cfg(test)]
#[path = "delimited_fields_tests.rs"]
mod delimited_fields_tests;
