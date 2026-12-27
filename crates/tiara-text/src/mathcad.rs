//! Template-based legacy Mathcad export. The application supplies the installation
//! template and circuit values. Never open the destination before conversion succeeds.

use crate::equation_text::{self, MAX_SOURCE_BYTES};
use std::collections::BTreeSet;

mod expression;
#[cfg(test)]
mod tests;

/// Application limit for the installation template.
pub const MAX_TEMPLATE_BYTES: usize = 4 * 1024 * 1024;
const HEADER: &[u8] = b".EQN 6 0 ";
const END: &[u8] = b"\x11\r\n";

/// Append symbol assignments followed by all logical equation lines to a
/// legacy worksheet.
///
/// Values are decimal numbers, with optional E notation.
/// Only the common ASCII subset of the original system code page is emitted.
///
/// # Errors
/// Returns an error for an unrecognized template, unsupported syntax, malformed
/// circuit values, or input exceeding the equation editor's limits.
pub fn encode(
    template: &[u8],
    symbols: &[(String, String)],
    source: &str,
) -> Result<Vec<u8>, String> {
    let suffix = header_suffix(template)?;
    crate::equation_file::encode(source)?;
    let mut worksheet = template.to_vec();
    let mut row = 10;
    let mut names = BTreeSet::new();
    let mut budget = MAX_SOURCE_BYTES;
    for (name, value) in symbols {
        budget = budget
            .checked_sub(name.len())
            .and_then(|n| n.checked_sub(value.len()))
            .ok_or("MathCad circuit symbols exceed the input limit.")?;
        if !names.insert(name.as_str()) {
            return Err(format!("Duplicate MathCad symbol {name}."));
        }
        let lhs = expression::circuit_name(name)?;
        let rhs = expression::number(&value.trim().replace(',', "."))
            .map_err(|why| format!("MathCad symbol {name}: {why}"))?;
        append(&mut worksheet, suffix, row, &format!("{lhs}:{rhs}"));
        row += 2;
    }
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = source.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        if line.trim().is_empty() {
            continue;
        }
        let mut logical = line.to_owned();
        while logical.ends_with(['|', '\\', '=']) {
            let Some((_, next)) = lines.next() else {
                return Err(format!(
                    "MathCad line {} has a dangling continuation.",
                    index + 1
                ));
            };
            if logical.ends_with('=') {
                logical.push_str(next.trim_start().strip_prefix('+').unwrap_or(next));
            } else {
                logical.pop();
                logical.push_str(next);
            }
        }
        let parsed = equation_text::parse(&logical)
            .map_err(|why| format!("MathCad line {}: {}", index + 1, why.message))?;
        let [nodes] = parsed.lines.as_slice() else {
            return Err(format!(
                "MathCad line {} has an empty continuation.",
                index + 1
            ));
        };
        let body = expression::convert(nodes, &names)
            .map_err(|why| format!("MathCad line {}: {why}", index + 1))?;
        append(&mut worksheet, suffix, row, &body);
        row += 2;
    }
    if row == 10 {
        return Err("There are no equations to export to MathCad.".into());
    }
    worksheet.extend_from_slice(END);
    Ok(worksheet)
}

// The record writer specifies the row and a short fixed trailer, but its
// literal trailer bytes are unavailable. Use a matching record in base.mcd
// as evidence rather than guessing which legacy dialect a user installed.
fn header_suffix(template: &[u8]) -> Result<&[u8], String> {
    if template.len() > MAX_TEMPLATE_BYTES {
        return Err("MathCad base.mcd exceeds the template size limit.".into());
    }
    if !template.ends_with(b"\r\n") {
        return Err("MathCad base.mcd is missing or incomplete.".into());
    }
    let mut found = None;
    let mut lines = template.split(|byte| *byte == b'\n');
    while let Some(line) = lines.next() {
        let Some(header) = line
            .strip_prefix(HEADER)
            .and_then(|s| s.strip_suffix(b"\r"))
        else {
            continue;
        };
        let digits = header
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let suffix = &header[digits..];
        if digits == 0
            || suffix.is_empty()
            || suffix.len() > 3
            || !suffix.iter().all(|b| b.is_ascii_graphic() || *b == b' ')
            || !lines.next().is_some_and(|body| body.ends_with(b"\x11\r"))
            || found.is_some_and(|value| value != suffix)
        {
            return Err("MathCad base.mcd has an unsupported equation record.".into());
        }
        found = Some(suffix);
    }
    found
        .ok_or_else(|| "MathCad base.mcd has no matching .EQN 6 0 record for this exporter.".into())
}

fn append(bytes: &mut Vec<u8>, suffix: &[u8], row: u32, body: &str) {
    bytes.extend_from_slice(HEADER);
    bytes.extend_from_slice(row.to_string().as_bytes());
    bytes.extend_from_slice(suffix);
    bytes.extend_from_slice(b"\r\n");
    bytes.extend_from_slice(body.as_bytes());
    bytes.extend_from_slice(END);
}
