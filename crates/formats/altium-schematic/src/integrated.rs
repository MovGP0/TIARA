//! Schematic members of an Altium integrated library.
use super::MAX_BYTES;
use flate2::bufread::ZlibDecoder;
use std::io::{Cursor, Read};

const SIGNATURE: &[u8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1";

/// Visit each embedded schematic library in a bounded working buffer.
///
/// # Errors
/// Invalid archives, unsupported wrappers and callback failures stop the
/// import. The caller must publish only after the whole archive succeeds.
pub fn visit(
    bytes: &[u8],
    mut emit: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<(), String> {
    if bytes.len() > MAX_BYTES {
        return Err("IntLib exceeds 64 MiB.".into());
    }
    let mut file = cfb::CompoundFile::open(Cursor::new(bytes)).map_err(|why| why.to_string())?;
    let paths = file
        .read_storage("/SchLib")
        .map_err(|_| "No SchLib storage in this IntLib.")?
        .filter(|entry| {
            entry.is_stream()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("schlib"))
        })
        .map(|entry| entry.path().to_owned())
        .take(1025)
        .collect::<Vec<_>>();
    if paths.is_empty() || paths.len() > 1024 {
        return Err("Expected between 1 and 1024 SchLib members.".into());
    }
    let mut remaining = MAX_BYTES;
    for path in paths {
        let stream = file.open_stream(&path).map_err(|why| why.to_string())?;
        let mut member = Vec::new();
        stream
            .take((MAX_BYTES + 1) as u64)
            .read_to_end(&mut member)
            .map_err(|why| why.to_string())?;
        if member.len() > MAX_BYTES {
            return Err("Oversized IntLib member.".into());
        }
        let result = unpack(&member, remaining, &mut emit)
            .map_err(|why| format!("{}: {why}", path.display()))?;
        remaining -= result;
    }
    Ok(())
}

fn unpack(
    member: &[u8],
    remaining: usize,
    emit: &mut impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<usize, String> {
    let mut expanded = Vec::new();
    let data = match member {
        [2, compressed @ ..] => {
            let mut reader = ZlibDecoder::new(compressed);
            reader
                .by_ref()
                .take((remaining + 1) as u64)
                .read_to_end(&mut expanded)
                .map_err(|why| why.to_string())?;
            if !reader.get_ref().is_empty() {
                return Err("Oversized or trailing compressed member data.".into());
            }
            expanded.as_slice()
        }
        raw => raw.strip_prefix(&[0]).unwrap_or(raw),
    };
    if data.len() > remaining || !data.starts_with(SIGNATURE) {
        return Err("Unsupported, invalid or oversized SchLib member.".into());
    }
    emit(data)?;
    Ok(data.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    #[test]
    fn visits_schematic_members_only_and_limits_expansion() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut archive = cfb::CompoundFile::create(Cursor::new(Vec::new()))?;
        archive.create_storage("/SchLib")?;
        archive.create_storage("/PCBLib")?;
        archive
            .create_stream("/PCBLib/0.PcbLib")?
            .write_all(b"untouched")?;
        archive
            .create_stream("/SchLib/0.SchLib")?
            .write_all(SIGNATURE)?;
        let mut encoder = ZlibEncoder::new(vec![2], Compression::fast());
        encoder.write_all(SIGNATURE)?;
        let packed = encoder.finish()?;
        archive
            .create_stream("/SchLib/1.schlib")?
            .write_all(&packed)?;
        let data = archive.into_inner().into_inner();
        let mut seen = 0;
        visit(&data, |inner| {
            assert_eq!(inner, SIGNATURE);
            seen += 1;
            Ok(())
        })?;
        assert_eq!(seen, 2);
        assert!(visit(&data, |_| Err("stop".into())).is_err());
        assert!(unpack(&packed, 4, &mut |_| Ok(())).is_err());
        assert!(unpack(&[2, 1, 1], MAX_BYTES, &mut |_| Ok(())).is_err());
        Ok(())
    }
}
