//! `FUN_01d32800` reads named OBSS records. `FUN_01d328d0` and
//! `FUN_01d32990` count narrow bytes and UTF-16 code units respectively.
use crate::{Record, invalid};
use std::io::{self, Read};
use tiara_formats::windows_1252::{ansi_byte, ansi_char};

fn take<'a>(input: &mut &'a [u8], len: usize) -> io::Result<&'a [u8]> {
    input
        .split_off(..len)
        .ok_or_else(|| invalid("Truncated FPL data"))
}

pub fn fixed<const N: usize>(input: &mut &[u8]) -> io::Result<[u8; N]> {
    let mut field = [0; N];
    input.read_exact(&mut field)?;
    Ok(field)
}

pub fn word(input: &mut &[u8]) -> io::Result<u32> {
    Ok(u32::from_le_bytes(fixed(input)?))
}

pub fn record(input: &mut &[u8]) -> io::Result<Record> {
    let [len] = fixed(input)?;
    let tag = take(input, usize::from(len))?.to_vec();
    let subtype = u16::from_le_bytes(fixed(input)?);
    let len = word(input)? as usize;
    let data = take(input, len)?.to_vec();
    Ok(Record { tag, subtype, data })
}

pub fn text(input: &mut &[u8], wide: bool) -> io::Result<String> {
    let len = usize::try_from(i32::from_le_bytes(fixed(input)?))
        .map_err(|_| invalid("Negative FPL string length"))?;
    if !wide {
        return Ok(take(input, len)?.iter().copied().map(ansi_char).collect());
    }
    let raw = take(
        input,
        len.checked_mul(2)
            .ok_or_else(|| invalid("FPL text length overflow"))?,
    )?;
    char::decode_utf16(
        raw.as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes),
    )
    .collect::<Result<_, _>>()
    .map_err(|_| invalid("Invalid UTF-16 in FPL"))
}

pub fn put_record(out: &mut Vec<u8>, record: &Record, prefix: &[u8]) -> io::Result<()> {
    out.push(u8::try_from(record.tag.len()).map_err(|_| invalid("FPL tag exceeds 255 bytes"))?);
    out.extend(&record.tag);
    out.extend(record.subtype.to_le_bytes());
    let len = prefix
        .len()
        .checked_add(record.data.len())
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| invalid("Oversized FPL record"))?;
    out.extend(len.to_le_bytes());
    out.extend(prefix);
    out.extend(&record.data);
    Ok(())
}

pub fn put_text(out: &mut Vec<u8>, value: &str, wide: bool) -> io::Result<()> {
    let units = if wide {
        value.encode_utf16().count()
    } else {
        value.chars().count()
    };
    let len = i32::try_from(units).map_err(|_| invalid("Oversized FPL string"))?;
    out.extend(len.to_le_bytes());
    if wide {
        out.extend(value.encode_utf16().flat_map(u16::to_le_bytes));
    } else {
        for c in value.chars() {
            out.push(ansi_byte(c).ok_or_else(|| invalid("Cannot represent text in ANSI FPL"))?);
        }
    }
    Ok(())
}
