//! Numeric interpretation is separate from the text grammar.

use super::codec::Word;
use std::convert::Infallible;
use tiara_format_ports::{ExportMapper, ImportMapper};

pub struct WordMapper;

impl ImportMapper<Word<'_>, u32> for WordMapper {
    type Error = Infallible;

    fn to_model(&self, word: &Word<'_>) -> Result<u32, Infallible> {
        // The codec has already verified every digit. The legacy loader
        // accumulates modulo 2^32 even for arbitrarily long tokens.
        Ok(word.digits.bytes().fold(0_u32, |value, byte| {
            let nibble = if byte.is_ascii_digit() {
                byte - b'0'
            } else {
                byte.to_ascii_lowercase() - b'a' + 10
            };
            value.wrapping_mul(16).wrapping_add(u32::from(nibble))
        }))
    }
}

impl ExportMapper<u32, Word<'static>> for WordMapper {
    type Error = Infallible;

    fn to_record(&self, value: &u32) -> Result<Word<'static>, Infallible> {
        Ok(Word {
            digits: format!("{value:X}").into(),
        })
    }
}

pub const fn low_u16(value: u32) -> u16 {
    let [first, second, ..] = value.to_le_bytes();
    u16::from_le_bytes([first, second])
}
