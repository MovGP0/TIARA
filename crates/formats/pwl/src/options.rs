//! Scale directives are part of PWL source. Retain all other source bytes,
//! including comments, FILE arguments and matching native rows.

use super::{Token, has_forever, number, take_word, tokenize_line};

const KEYS: [&str; 2] = ["TIME_SCALE_FACTOR", "VALUE_SCALE_FACTOR"];

pub fn tokens(text: &str) -> Result<Vec<Token<'_>>, String> {
    let mut tokens = Vec::new();
    for line in text.lines() {
        tokenize_line(line, &mut tokens)?;
    }
    Ok(tokens)
}

fn header<'a>(tokens: &mut &[Token<'a>]) -> Result<[Option<&'a str>; 2], String> {
    let mut fields = [None; 2];
    while let Some((Token::Word(head), tail)) = tokens.split_first() {
        let Some(index) = KEYS.iter().position(|key| head.eq_ignore_ascii_case(key)) else {
            break;
        };
        if fields[index].is_some() {
            return Err(format!("duplicate {head}"));
        }
        *tokens = tail;
        fields[index] = Some(take_word(tokens, head)?);
    }
    Ok(fields)
}

fn validate([time, value]: [&str; 2]) -> Result<[f64; 2], String> {
    let time = number(time, KEYS[0])?;
    if time <= 0.0 {
        return Err("TIME_SCALE_FACTOR must be positive".into());
    }
    Ok([time, number(value, KEYS[1])?])
}

pub fn parse_scales(tokens: &mut &[Token<'_>]) -> Result<[f64; 2], String> {
    validate(header(tokens)?.map(|field| field.unwrap_or("1")))
}

/// The editable scale header, independent of the validity of the point list.
pub struct ScaleOptions<'a> {
    text: &'a str,
    fields: [Option<&'a str>; 2],
    pub has_forever: bool,
}

impl<'a> ScaleOptions<'a> {
    /// Read raw values so the editor can also repair an invalid scale.
    /// # Errors
    /// Reports ambiguous directives and malformed FILE arguments.
    pub fn read(text: &'a str) -> Result<Self, String> {
        let lexed = tokens(text)?;
        let mut tokens = lexed.as_slice();
        Ok(Self {
            text,
            fields: header(&mut tokens)?,
            has_forever: has_forever(tokens),
        })
    }

    /// Time and value scale in source spelling, with unit defaults.
    #[must_use]
    pub fn values(&self) -> [&'a str; 2] {
        self.fields.map(|field| field.unwrap_or("1"))
    }

    /// Update the two token spans only. Missing non-unit factors are prepended.
    /// # Errors
    /// Reports the first invalid factor using the same rules as playback.
    pub fn rewrite(&self, values: [&str; 2]) -> Result<String, String> {
        let values = values.map(str::trim);
        let factors = validate(values)?;
        let newline = if self.text.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let mut prefix = String::new();
        let mut changes = Vec::new();
        for (index, field) in self.fields.iter().enumerate() {
            if let Some(token) = field {
                let start = token.as_ptr().addr() - self.text.as_ptr().addr();
                changes.push((start..start + token.len(), values[index]));
            } else if factors[index].to_bits() != 1.0_f64.to_bits() {
                prefix.push_str(KEYS[index]);
                prefix.push('=');
                prefix.push_str(values[index]);
                prefix.push_str(newline);
            }
        }
        changes.sort_by_key(|(span, _)| span.start);
        let mut offset = 0;
        for (span, value) in changes {
            prefix.push_str(&self.text[offset..span.start]);
            prefix.push_str(value);
            offset = span.end;
        }
        prefix.push_str(&self.text[offset..]);
        Ok(prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;

    #[test]
    fn options_preserve_reverse_order_comments_separators_and_quoted_files() -> Result<(), String> {
        let text = "* TIME_SCALE_FACTOR=3\r\nValue_scale_factor (2) ; gain\r\ntime_scale_factor = 1m FILE 'FOREVER; .pwl'\r\n";
        let options = ScaleOptions::read(text)?;
        assert_eq!(options.values(), ["1m", "2"]);
        assert!(!options.has_forever);
        assert_eq!(options.rewrite(options.values())?, text);
        let changed = options.rewrite([" 2u ", "-3.5"])?;
        assert_eq!(changed, text.replace("(2)", "(-3.5)").replace("1m", "2u"));
        let parsed = Document::parse(&changed)?;
        assert_eq!(parsed.time_scale().to_bits(), 2e-6_f64.to_bits());
        assert_eq!(parsed.value_scale().to_bits(), (-3.5_f64).to_bits());
        Ok(())
    }

    #[test]
    fn missing_directives_default_to_one_and_keep_explicit_repeat_intact() -> Result<(), String> {
        let text = "REPEAT FOREVER\r\n0 1\r\n2 0\r\nENDREPEAT\r\n";
        let options = ScaleOptions::read(text)?;
        assert_eq!(options.values(), ["1", "1"]);
        assert!(options.has_forever);
        assert_eq!(options.rewrite(["1", "1.0"])?, text);
        let edited = options.rewrite(["1m", "0"])?;
        assert_eq!(
            edited,
            format!("TIME_SCALE_FACTOR=1m\r\nVALUE_SCALE_FACTOR=0\r\n{text}")
        );
        assert!(Document::parse(&edited)?.has_forever());
        Ok(())
    }

    #[test]
    fn reject_invalid_scales_without_requiring_a_complete_point_list() -> Result<(), String> {
        let options = ScaleOptions::read("TIME_SCALE_FACTOR=-5\n")?;
        assert_eq!(options.rewrite(["1", "1"])?, "TIME_SCALE_FACTOR=1\n");
        for bad in [
            ["0", "1"],
            ["-1", "0"],
            ["1", "NaN"],
            ["1", "1e500"],
            ["2m", "1 2"],
        ] {
            assert!(options.rewrite(bad).is_err());
        }
        assert!(ScaleOptions::read("TIME_SCALE_FACTOR=1 time_scale_factor=3 0 0").is_err());
        assert_eq!(
            ScaleOptions::read("")?.rewrite(["1", "2"])?,
            "VALUE_SCALE_FACTOR=2\n"
        );
        Ok(())
    }
}
