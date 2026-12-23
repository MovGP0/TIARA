//! SIMPLIS fields are at most 80 bytes, physical lines at most 160 bytes.

/// # Errors
/// Rejects nonfinite values and numbers that exceed the field width.
pub fn number(value: f64) -> Result<String, String> {
    if !value.is_finite() {
        return Err("SIMPLIS requires finite numeric fields.".into());
    }
    let canonical = format!("{value:e}");
    let (mantissa, exponent) = canonical
        .split_once('e')
        .ok_or("SIMPLIS numeric conversion failed.")?;
    let exponent = exponent.parse::<i32>().map_err(|error| error.to_string())?;
    let bounded = exponent.clamp(-99, 99);
    let negative = mantissa.starts_with('-');
    let digits = mantissa.trim_start_matches('-').replace('.', "");
    let position = 1 + exponent - bounded;
    let mantissa = if position <= 0 {
        format!(
            "0.{}{}",
            "0".repeat(usize::try_from(-position).map_err(|error| error.to_string())?),
            digits
        )
    } else {
        let position = usize::try_from(position).map_err(|error| error.to_string())?;
        if position >= digits.len() {
            format!("{digits}{}", "0".repeat(position - digits.len()))
        } else {
            format!("{}.{}", &digits[..position], &digits[position..])
        }
    };
    let sign = if negative { "-" } else { "" };
    let field = format!("{sign}{mantissa}e{bounded:+}");
    if field.len() > 80 {
        return Err("SIMPLIS numeric field exceeds 80 bytes.".into());
    }
    Ok(field)
}

/// # Errors
/// Rejects fields too wide for a continuation line.
pub fn statement(text: &str) -> Result<String, String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for field in text.split_whitespace() {
        if field.len() > 80 {
            return Err("SIMPLIS field exceeds 80 bytes.".into());
        }
        if line.len() + 1 + field.len() > 160 {
            lines.push(line);
            line = "+".into();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(field);
    }
    lines.push(line);
    Ok(lines.join("\n"))
}
