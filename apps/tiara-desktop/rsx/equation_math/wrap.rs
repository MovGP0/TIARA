use js_sys::Function;
use wasm_bindgen::prelude::*;

const INVALID_WIDTH: &str =
    "Cannot measure the text area or font. Return to Edit or turn off Wrap lines.";

fn wrap(line: &str, columns: usize, output: &mut String) {
    // Character offsets in the original memo are UTF-16 code units. Store the
    // corresponding UTF-8 byte position only at valid separator boundaries.
    let mut quote = None;
    let mut column = 0;
    let mut start = (0, 0);
    let mut boundary = start;
    let end = line.trim_end_matches([' ', '\t']).len();
    for (offset, ch) in line.char_indices() {
        let next = offset + ch.len_utf8();
        if next >= end {
            break;
        }
        if matches!(ch, '\'' | '"') {
            if quote.is_none() {
                quote = Some(ch);
            } else if quote == Some(ch) {
                quote = None;
            }
        }
        let previous = column;
        column += ch.len_utf16();
        if quote.is_some() {
            continue;
        }
        if previous > start.1 && matches!(ch, ' ' | '\t') {
            boundary = (next, column);
        }
        if column - start.1 >= columns && boundary.1 > start.1 {
            output.push_str(&line[start.0..boundary.0]);
            output.push('\n');
            start = boundary;
        }
    }
    output.push_str(&line[start.0..]);
}

#[wasm_bindgen]
pub fn reflow_memo(source: &str, width: f64, measure: &Function) -> Result<String, JsValue> {
    if source.is_empty() {
        return Ok(String::new());
    }
    let first = source
        .split('\n')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("History");
    let measured = measure
        .call1(&JsValue::UNDEFINED, &JsValue::from_str(first))?
        .as_f64()
        .filter(|n| n.is_finite() && *n > 0.0 && width.is_finite() && width > 0.0)
        .ok_or_else(|| JsError::new(INVALID_WIDTH))?;
    let units =
        u32::try_from(first.encode_utf16().count()).map_err(|_| JsError::new(INVALID_WIDTH))?;
    // A validated memo fits in u32. A larger line limit is equivalent to no wrapping.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Positive rounded column count saturates at the largest line length"
    )]
    let columns = (width / measured * f64::from(units)).round().max(1.0) as usize;
    let mut output = String::with_capacity(source.len());
    for (index, line) in source.split('\n').enumerate() {
        if index > 0 {
            output.push('\n');
        }
        wrap(line, columns, &mut output);
    }
    Ok(output)
}
