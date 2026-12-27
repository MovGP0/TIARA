//! `KiCad` embedded-file MMH3 checksums.
//!
//! The on-disk hexadecimal string prints the first 64-bit lane first.
//! Modern files use ordinary `MurmurHash3` x64-128. `KiCad` 10.0.9 and
//! earlier used the compatibility rule documented as `addDataV1` at
//! <https://docs.kicad.org/doxygen/mmh3__hash_8h_source.html>.
use murmur3::murmur3_x64_128;
use std::io::{Read, Result};

const SEED: u32 = 0xABBA_2345;

pub fn mmh3(source: &[u8], expected: &str) -> Result<Option<bool>> {
    let hash = murmur3_x64_128(&mut &source[..], SEED)?.rotate_left(64);
    if format!("{hash:032X}").eq_ignore_ascii_case(expected) {
        return Ok(Some(false));
    }
    let tail = source.len() % 16;
    let old = match tail {
        0 => return Ok(None),
        1..=11 => {
            let padding = &[0_u8; 4][..4 - tail % 4];
            let mut reader = source.chain(padding);
            murmur3_x64_128(&mut reader, SEED)?.rotate_left(64)
        }
        _ => legacy_full_tail(source),
    };
    Ok(format!("{old:032X}")
        .eq_ignore_ascii_case(expected)
        .then_some(true))
}

// In the last v1 case padding fills a block. KiCad includes that block
// in the byte count but never submits it to the block mixer. This unusual
// final length cannot be requested from the standard streaming API.
// Block operations from Austin Appleby's public-domain MurmurHash3:
// https://github.com/aappleby/smhasher/blob/master/src/MurmurHash3.cpp
fn legacy_full_tail(bytes: &[u8]) -> u128 {
    const FIRST: u64 = 0x87c3_7b91_1142_53d5;
    const SECOND: u64 = 0x4cf5_ad43_2745_937f;
    let mut left = u64::from(SEED);
    let mut right = left;
    for block in bytes.as_chunks::<16>().0 {
        let words = block.as_chunks::<8>().0;
        let (a, b) = (words[0], words[1]);
        left ^= u64::from_le_bytes(a)
            .wrapping_mul(FIRST)
            .rotate_left(31)
            .wrapping_mul(SECOND);
        left = left
            .rotate_left(27)
            .wrapping_add(right)
            .wrapping_mul(5)
            .wrapping_add(0x52dc_e729);
        right ^= u64::from_le_bytes(b)
            .wrapping_mul(SECOND)
            .rotate_left(33)
            .wrapping_mul(FIRST);
        right = right
            .rotate_left(31)
            .wrapping_add(left)
            .wrapping_mul(5)
            .wrapping_add(0x3849_5ab5);
    }
    let count = bytes.len().next_multiple_of(16) as u64;
    let first = (left ^ count).wrapping_add(right ^ count);
    let second = (right ^ count).wrapping_add(first);
    let low = finish(second);
    let high = finish(first).wrapping_add(low);
    (u128::from(high) << 64) | u128::from(low.wrapping_add(high))
}

const fn finish(word: u64) -> u64 {
    let word = (word ^ (word >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    let word = (word ^ (word >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    word ^ (word >> 33)
}
