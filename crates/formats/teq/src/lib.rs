//! `TINA equation` import and export boundary (TIARA-8a4.36.6).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "teq",
    name: "TINA equation",
    extensions: &["teq"],
};

use std::io;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

/// Original source text, including line endings and unrecognized markup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquationFile {
    pub encoding: Encoding,
    pub text: String,
}

/// # Errors
/// Rejects invalid UTF-8, partial UTF-16 code units and unpaired surrogates.
pub fn decode(bytes: &[u8]) -> io::Result<EquationFile> {
    let (encoding, text) = if let Some(body) = bytes.strip_prefix(&[0xff, 0xfe]) {
        (Encoding::Utf16Le, decode_utf16(body, u16::from_le_bytes)?)
    } else if let Some(body) = bytes.strip_prefix(&[0xfe, 0xff]) {
        (Encoding::Utf16Be, decode_utf16(body, u16::from_be_bytes)?)
    } else {
        let (encoding, body) = bytes
            .strip_prefix(&[0xef, 0xbb, 0xbf])
            .map_or((Encoding::Utf8, bytes), |b| (Encoding::Utf8Bom, b));
        let text = std::str::from_utf8(body).map_err(|why| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("The equation file is not valid UTF-8: {why}"),
            )
        })?;
        (encoding, text.to_owned())
    };
    Ok(EquationFile { encoding, text })
}

fn decode_utf16(bytes: &[u8], convert: fn([u8; 2]) -> u16) -> io::Result<String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "The equation file has an incomplete UTF-16 code unit.",
        ));
    }
    char::decode_utf16(
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| convert([unit[0], unit[1]])),
    )
    .collect::<Result<String, _>>()
    .map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("The equation file is not valid UTF-16: {error}"),
        )
    })
}

/// # Errors
/// A leading U+FEFF in a BOM-free file would be lost on the next read.
pub fn encode(file: &EquationFile) -> io::Result<Vec<u8>> {
    let mut bytes = match file.encoding {
        Encoding::Utf8 if file.text.starts_with('\u{feff}') => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "A leading U+FEFF needs an explicit byte order mark.",
            ));
        }
        Encoding::Utf8 => Vec::new(),
        Encoding::Utf8Bom => vec![0xef, 0xbb, 0xbf],
        Encoding::Utf16Le => vec![0xff, 0xfe],
        Encoding::Utf16Be => vec![0xfe, 0xff],
    };
    match file.encoding {
        Encoding::Utf8 | Encoding::Utf8Bom => bytes.extend_from_slice(file.text.as_bytes()),
        Encoding::Utf16Le => bytes.extend(file.text.encode_utf16().flat_map(u16::to_le_bytes)),
        Encoding::Utf16Be => bytes.extend(file.text.encode_utf16().flat_map(u16::to_be_bytes)),
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encodings_preserve_markup_and_line_breaks() -> io::Result<()> {
        for encoding in [
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
        ] {
            let record = EquationFile {
                encoding,
                text: "Ω 😀 \\x(bad)\r\nnext\rlast\n".into(),
            };
            assert_eq!(decode(&encode(&record)?)?, record);
        }
        let bytes = b"\xfe\xff\0A\0\r\0\n";
        assert_eq!(encode(&decode(bytes)?)?, bytes);
        Ok(())
    }
    #[test]
    fn rejects_damaged_or_ambiguous_text() {
        for bytes in [b"\x80".as_slice(), b"\xff\xfe\0", b"\xfe\xff\xd8\0"] {
            assert!(decode(bytes).is_err());
        }
        assert!(
            encode(&EquationFile {
                encoding: Encoding::Utf8,
                text: "\u{feff}a".into()
            })
            .is_err()
        );
    }
}
