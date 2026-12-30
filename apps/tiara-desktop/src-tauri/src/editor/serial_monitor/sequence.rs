//! Timed sends are absolute simulator times followed by one quoted string
//! or a comma-separated list of hexadecimal octets. Manual line endings are
//! intentionally absent here: the sequence specifies every transmitted byte.
use encoding_rs::WINDOWS_1252;
use tiara_core::hterm::ParseErrorReason;
use tiara_formats::numeric_format::parse_engineering_number;
use tiara_simulation::digital_solver::timing::picoseconds;

const MAX_TEXT: usize = 256 * 1024;
const MAX_BYTES: usize = 4096;

/// Use a deterministic ANSI code page on all platforms. Do not silently
/// substitute for a character or send a truncated NUL-terminated command.
pub(super) fn encode(text: &str) -> Result<Vec<u8>, String> {
    if text.contains('\0') {
        return Err("Serial text cannot contain NUL.".into());
    }
    let (bytes, _, replaced) = WINDOWS_1252.encode(text);
    if replaced {
        return Err("Serial text must use characters available in Windows-1252.".into());
    }
    Ok(bytes.into_owned())
}

fn quoted(body: &str) -> Result<Vec<u8>, String> {
    let mut chars = body.chars();
    let mut text = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                if !chars.as_str().trim().is_empty() {
                    return Err("Unexpected data after the closing quote.".into());
                }
                if text.is_empty() {
                    return Err("Expected at least one character inside the quotes.".into());
                }
                return encode(&text);
            }
            '\\' => text.push(match chars.next() {
                Some('r') => '\r',
                Some('n') => '\n',
                Some(c @ ('\\' | '"')) => c,
                _ => return Err(r#"Use \r, \n, \" or \\ inside the string."#.into()),
            }),
            _ => text.push(ch),
        }
    }
    Err("Missing closing quote.".into())
}

fn octet(token: &str) -> Result<u8, String> {
    let token = token.trim();
    let digits = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
        .ok_or("Expected a hexadecimal byte such as 0x41.")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ParseErrorReason::InvalidLiteral.to_string());
    }
    u8::from_str_radix(digits, 16)
        .map_err(|_| ParseErrorReason::OnlyEightBitValuesAccepted.to_string())
}

fn message(line: &str) -> Result<(u64, Vec<u8>), String> {
    let (time, data) = line
        .split_once(',')
        .ok_or_else(|| ParseErrorReason::CommaExpected.to_string())?;
    let seconds = parse_engineering_number(time)
        .map_err(|_| ParseErrorReason::InvalidTimeValue.to_string())?;
    let at = picoseconds(seconds).map_err(|_| ParseErrorReason::InvalidTimeValue.to_string())?;
    if seconds > 0.0 && at == 0 {
        return Err("Time is below simulator resolution.".into());
    }
    let data = data.trim();
    let bytes = if let Some(body) = data.strip_prefix('"') {
        quoted(body)?
    } else {
        data.split(',').map(octet).collect::<Result<_, _>>()?
    };
    Ok((at, bytes))
}

pub(super) fn parse(text: &str) -> Result<Vec<(u64, Vec<u8>)>, String> {
    if text.len() > MAX_TEXT {
        return Err("Timed sequence exceeds 256 KiB.".into());
    }
    let mut messages = Vec::new();
    let mut previous = None;
    let mut remaining = MAX_BYTES;
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let error = |why: &str| format!("Timed sequence line {}: {why}", index + 1);
        let (at, bytes) = message(line).map_err(|why| error(&why))?;
        if previous.is_some_and(|last| at <= last) {
            return Err(error("Times must be strictly increasing."));
        }
        remaining = remaining
            .checked_sub(bytes.len())
            .ok_or_else(|| error("Sequence exceeds 4096 transmitted bytes."))?;
        previous = Some(at);
        messages.push((at, bytes));
    }
    Ok(messages)
}

#[cfg(test)]
mod tests {
    use super::{MAX_BYTES, MAX_TEXT, encode, parse};

    #[test]
    fn text_and_hex_use_absolute_picoseconds_and_explicit_endings() -> Result<(), String> {
        let input = " 0, 0x00,0xFf\r\n\r\n 750u, \"A,\\\"B\\\\C\\r\\n\" \r\n1.25m, 0x2a\r\n";
        assert_eq!(
            parse(input)?,
            [
                (0, vec![0, 255]),
                (750_000_000, b"A,\"B\\C\r\n".to_vec()),
                (1_250_000_000, vec![42]),
            ]
        );
        assert!(parse(" \t\r\n\n")?.is_empty());
        Ok(())
    }

    #[test]
    fn manual_and_timed_text_share_a_lossless_single_byte_encoding() -> Result<(), String> {
        let expected = vec![0x80, 0xf6];
        assert_eq!(encode("€ö")?, expected);
        assert_eq!(parse("1, \"€ö\"")?, [(1_000_000_000_000, expected)]);
        assert!(encode("bad\0suffix").is_err());
        assert!(encode("💡").is_err());
        assert!(encode("")?.is_empty());
        Ok(())
    }

    #[test]
    fn invalid_rows_report_the_original_line_and_return_no_partial_schedule() {
        for (row, reason) in [
            ("1 0x20", "comma expected"),
            ("1, 0x1ff", "8bit"),
            ("1, 0x1, ", "hexadecimal"),
            ("1, 0x2g", "literal"),
            ("1, \"test", "closing quote"),
            ("1, \"ok\",0x0d", "after the closing quote"),
            ("1, \"\\q\"", "inside the string"),
            ("1, \"💡\"", "Windows-1252"),
            ("-1, 0x12", "time value"),
            ("1f, 0x12", "resolution"),
            ("NaN, 0x12", "time value"),
            ("0, 0x12", "increasing"),
        ] {
            let result = parse(&format!("\n0, 0x77\n{row}"));
            assert!(
                result
                    .as_ref()
                    .is_err_and(|e| e.contains("line 3:") && e.contains(reason)),
                "{row:?} => {result:?}"
            );
        }
    }

    #[test]
    fn limits_apply_to_utf8_source_and_combined_encoded_bytes() -> Result<(), String> {
        let exact = format!("0, \"{}\"", "é".repeat(MAX_BYTES));
        assert_eq!(parse(&exact)?[0].1.len(), MAX_BYTES);
        assert!(parse(&format!("{exact}\n1,0x10")).is_err());
        assert!(parse(&" ".repeat(MAX_TEXT))?.is_empty());
        assert!(parse(&" ".repeat(MAX_TEXT + 1)).is_err());
        Ok(())
    }
}
