//! Syntax of the line-oriented hexadecimal word format.

use std::{
    borrow::Cow,
    io::{self, Write},
};

use super::HexadecimalTextFileError;

/// Keep the external spelling until the mapper chooses a numeric width.
/// Leading zeroes, case and values wider than a machine word are significant
/// to the reader even though they may map to the same output value.
#[derive(Debug, PartialEq, Eq)]
pub struct Word<'a> {
    pub digits: Cow<'a, str>,
}

/// Deliver one word at a time so the legacy fixed-buffer API preserves a
/// valid prefix and checks even the tokens beyond the destination buffer.
pub fn read(text: &str, mut visit: impl FnMut(&Word<'_>)) -> Result<(), HexadecimalTextFileError> {
    for (index, line) in text.lines().enumerate() {
        let mut tail = line;
        while !tail.is_empty() {
            let count = tail.bytes().take_while(u8::is_ascii_hexdigit).count();
            if count == 0 {
                return Err(HexadecimalTextFileError::HexNumberExpected {
                    line_number: index + 1,
                });
            }
            let (literal, rest) = tail.split_at(count);
            visit(&Word {
                digits: Cow::Borrowed(literal),
            });
            tail = rest.trim_start_matches([' ', '\t', '|']);
        }
    }
    Ok(())
}

pub fn write(output: &mut dyn Write, word: &Word<'_>) -> io::Result<()> {
    writeln!(output, "{}", word.digits)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_the_literal_spelling_of_each_word() -> Result<(), super::HexadecimalTextFileError> {
        let mut seen = Vec::new();
        super::read("00aF|10\r\n100000000", |word| {
            seen.push(word.digits.to_string());
        })?;
        assert_eq!(seen, ["00aF", "10", "100000000"]);
        Ok(())
    }
}
