//! Clean-room adapters for recovered Delphi RTL helper behavior.

use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

const STREAM_BUFFER_LIMIT: usize = 0xf000;
const STREAM_BUFFER_LIMIT_U64: u64 = 0xf000;

/// Copies bytes between streams with Delphi `TStream.CopyFrom` semantics.
///
/// This ports Ghidra function `FUN_004b8ba0` at `0x004B8BA0`. A positive
/// `count` copies exactly that many bytes from the source's current position.
/// A zero or negative count resets the source to position zero and copies its
/// complete size. Transfers use at most `0xF000` bytes per buffer. Rust's
/// [`Read::read_exact`] and [`Write::write_all`] supply the recovered buffered
/// read/write error behavior.
///
/// # Errors
///
/// Returns the first seek, read, or write error. Completed earlier chunks are
/// not rolled back.
pub fn copy_stream<Source, Destination>(
    destination: &mut Destination,
    source: &mut Source,
    count: i64,
) -> io::Result<u64>
where
    Source: Read + Seek + ?Sized,
    Destination: Write + ?Sized,
{
    let copy_count = if count < 1 {
        source.seek(SeekFrom::Start(0))?;
        let size = source.seek(SeekFrom::End(0))?;
        source.seek(SeekFrom::Start(0))?;
        size
    } else {
        count.unsigned_abs()
    };
    if copy_count == 0 {
        return Ok(0);
    }

    let buffer_size =
        usize::try_from(copy_count.min(STREAM_BUFFER_LIMIT_U64)).unwrap_or(STREAM_BUFFER_LIMIT);
    let mut buffer = vec![0_u8; buffer_size];
    let mut remaining = copy_count;
    while remaining != 0 {
        let chunk_size = usize::try_from(
            remaining.min(u64::try_from(buffer_size).unwrap_or(STREAM_BUFFER_LIMIT_U64)),
        )
        .unwrap_or(buffer_size);
        source.read_exact(&mut buffer[..chunk_size])?;
        destination.write_all(&buffer[..chunk_size])?;
        remaining -= u64::try_from(chunk_size).unwrap_or(remaining);
    }
    Ok(copy_count)
}

/// Packs two signed 32-bit coordinates into their recovered 64-bit point.
///
/// This ports Ghidra function `FUN_00498310` at `0x00498310`. The first
/// coordinate keeps its complete bit pattern in bits 0 through 31. The second
/// coordinate keeps its complete bit pattern in bits 32 through 63.
#[must_use]
// `From<u32>` is not stable in const contexts on the workspace toolchain.
#[allow(clippy::cast_lossless)]
pub const fn pack_coordinate_pair(first: i32, second: i32) -> u64 {
    let first_bits = u32::from_ne_bytes(first.to_ne_bytes());
    let second_bits = u32::from_ne_bytes(second.to_ne_bytes());
    (first_bits as u64) | ((second_bits as u64) << 32)
}

/// Tests whether a path identifies a file under recovered Delphi link rules.
///
/// This ports Ghidra function `FUN_00440a20` at `0x00440A20`, likely Delphi
/// `System.SysUtils.FileExists`. Directories and missing paths return `false`.
/// When `follow_links` is `false`, any filesystem link or Windows reparse point
/// returns `true`, including a broken link or a link to a directory. When it is
/// `true`, metadata lookup follows the link and returns `true` only for a file.
/// Regular files do not require a second metadata lookup.
#[must_use]
pub fn file_exists(path: impl AsRef<Path>, follow_links: bool) -> bool {
    let path = path.as_ref();
    let Ok(link_metadata) = fs::symlink_metadata(path) else {
        return false;
    };
    if is_link_or_reparse_point(&link_metadata) {
        if !follow_links {
            return true;
        }
        return fs::metadata(path).is_ok_and(|metadata| metadata.is_file());
    }
    link_metadata.is_file()
}

#[cfg(windows)]
fn is_link_or_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_link_or_reparse_point(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

/// Formats a signed 32-bit integer as a decimal string.
///
/// This ports Ghidra function `FUN_0043f750` at `0x0043F750`, likely Delphi
/// `System.SysUtils.IntToStr`. [`i32::to_string`] preserves the recovered
/// leading-minus behavior and handles `i32::MIN` without overflowing while
/// obtaining its magnitude.
#[must_use]
pub fn int_to_string(value: i32) -> String {
    value.to_string()
}

#[cfg(test)]
#[path = "rtl_helpers_tests.rs"]
mod rtl_helpers_tests;
