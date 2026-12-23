use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_INPUT: AtomicU64 = AtomicU64::new(1);

struct InputFile {
    directory: PathBuf,
    path: PathBuf,
}

impl InputFile {
    fn new(bytes: &[u8]) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp");
        std::fs::create_dir_all(&root).unwrap();
        let directory = root.join(format!(
            "equation-input-{}-{}",
            std::process::id(),
            NEXT_INPUT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&directory).unwrap();
        assert!(
            directory
                .canonicalize()
                .unwrap()
                .starts_with(root.canonicalize().unwrap())
        );
        let path = directory.join("source.teq");
        std::fs::write(&path, bytes).unwrap();
        Self { directory, path }
    }
}

impl Drop for InputFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_dir(&self.directory);
    }
}

#[test]
fn bounded_file_reader_preserves_empty_and_utf16_sources_and_names_io_errors() {
    let input = InputFile::new(b"\xff\xfeA\0\r\0\n\0");
    assert_eq!(read(&input.path).unwrap(), "A\n");
    assert!(read(&input.directory).unwrap_err().contains("file"));
    assert!(
        read(&input.directory.join("missing.teq"))
            .unwrap_err()
            .contains("opened")
    );
    std::fs::write(&input.path, b"").unwrap();
    assert_eq!(read(&input.path).unwrap(), "");
    std::fs::File::options()
        .write(true)
        .open(&input.path)
        .unwrap()
        .set_len(u64::try_from(MAX_FILE_BYTES + 1).unwrap())
        .unwrap();
    assert!(
        read(&input.path)
            .unwrap_err()
            .contains("encoded input limit")
    );
}

#[test]
fn equation_files_decode_utf8_and_both_utf16_orders_without_changing_markup() {
    let source = "Ω \\s(b) 😀\r\nnext\rlast\n";
    let expected = "Ω \\s(b) 😀\nnext\nlast\n";
    assert_eq!(decode(source.as_bytes()).unwrap(), expected);
    let utf8 = [b"\xef\xbb\xbf".as_slice(), source.as_bytes()].concat();
    assert_eq!(decode(&utf8).unwrap(), expected);
    for little in [true, false] {
        let mut bytes = if little {
            vec![0xff, 0xfe]
        } else {
            vec![0xfe, 0xff]
        };
        bytes.extend(source.encode_utf16().flat_map(|unit| {
            if little {
                unit.to_le_bytes()
            } else {
                unit.to_be_bytes()
            }
        }));
        assert_eq!(decode(&bytes).unwrap(), expected);
    }
    for empty in [b"".as_slice(), b"\xef\xbb\xbf", b"\xff\xfe", b"\xfe\xff"] {
        assert_eq!(decode(empty).unwrap(), "");
    }
}

#[test]
fn malformed_encoding_controls_and_limits_are_refused_without_lossy_conversion() {
    for invalid in [b"\x80".as_slice(), b"\xef\xbb\xbf\xff"] {
        assert!(decode(invalid).unwrap_err().contains("UTF-8"));
    }
    for invalid in [
        b"\xff\xfeA".as_slice(),
        b"\xfe\xff\xd8\x00",
        b"\xff\xfe\x00\xdc",
    ] {
        assert!(decode(invalid).unwrap_err().contains("UTF-16"));
    }
    assert!(decode(b"text\0").unwrap_err().contains("control"));
    assert!(decode(&vec![b'x'; 65_537]).unwrap_err().contains("65,536"));
    assert!(
        decode(&vec![b'x'; MAX_FILE_BYTES + 1])
            .unwrap_err()
            .contains("file")
    );
}

#[test]
fn decoded_limit_is_applied_after_line_normalization_and_not_to_the_encoded_byte_count() {
    let source = "\r\n".repeat(65_536);
    assert_eq!(decode(source.as_bytes()).unwrap().len(), 65_536);
    let mut utf16 = vec![0xff, 0xfe];
    utf16.extend(source.encode_utf16().flat_map(u16::to_le_bytes));
    assert!(utf16.len() <= MAX_FILE_BYTES);
    assert_eq!(decode(&utf16).unwrap(), "\n".repeat(65_536));
}

#[test]
fn equation_writer_saves_exact_raw_utf8_source_and_truncates_a_present_empty_memo() {
    let input = InputFile::new(b"old destination bytes");
    let source = "Ω 😀 \\s(b) \\q(unsupported)\n\tend\n";
    write(&input.path, source).unwrap();
    assert_eq!(std::fs::read(&input.path).unwrap(), source.as_bytes());
    write(&input.path, "").unwrap();
    assert!(std::fs::read(&input.path).unwrap().is_empty());
}

#[test]
fn invalid_output_source_cannot_truncate_the_destination_and_io_failures_are_named() {
    let input = InputFile::new(b"preserve me");
    for source in ["bad\0source".into(), "x".repeat(65_537)] {
        assert!(write(&input.path, &source).is_err());
        assert_eq!(std::fs::read(&input.path).unwrap(), b"preserve me");
    }
    assert!(
        write(&input.directory, "source")
            .unwrap_err()
            .contains("written")
    );
}

#[test]
fn equation_port_validates_before_output_and_preserves_a_leading_text_mark() -> io::Result<()> {
    let mut bytes = Vec::new();
    Teq.export("\u{feff}Ω\n", &mut bytes)?;
    assert_eq!(Teq.import(&bytes)?, "\u{feff}Ω\n");
    let before = bytes.clone();
    assert!(Teq.export("bad\0", &mut bytes).is_err());
    assert_eq!(bytes, before);
    assert_eq!(Teq.import(b"\xfe\xff\0A\0\r\0\n")?, "A\n");
    Ok(())
}
