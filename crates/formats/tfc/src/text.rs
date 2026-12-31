//! Revision 111 prefixes text with a little-endian count of UTF-16 code
//! units. Binary blocks (including the MCU payload extent) still count bytes.
use std::io;

use crate::{block, count, sized, word};

pub fn read(data: &mut &[u8], version: u32) -> io::Result<Vec<u8>> {
    if version != 111 {
        return Ok(block(data)?.to_vec());
    }
    let len = (word(data)? as usize)
        .checked_mul(2)
        .ok_or_else(|| io::Error::other("TFC text length overflow."))?;
    let raw = data
        .split_off(..len)
        .ok_or_else(|| io::Error::other("Truncated TFC UTF-16 text."))?;
    let units = raw
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes);
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .map(String::into_bytes)
        .map_err(io::Error::other)
}

pub fn write(out: &mut Vec<u8>, bytes: &[u8], version: u32) -> io::Result<()> {
    if version != 111 {
        return sized(out, bytes);
    }
    let text = std::str::from_utf8(bytes).map_err(io::Error::other)?;
    count(out, text.encode_utf16().count())?;
    out.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    Ok(())
}
