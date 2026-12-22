use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

static NEXT_FILE_ID: AtomicU64 = AtomicU64::new(0);

#[test]
fn loads_u16_tokens_with_recovered_separators_and_truncation() -> io::Result<()> {
    let path = write_test_file("a B|c\tD\n\n10000 123456789")?;
    let mut output = [0xAAAA; 7];

    let result = load_hexadecimal_u16_file(&path, &mut output);
    fs::remove_file(path)?;

    assert!(result.is_ok());
    assert_eq!(output, [0xA, 0xB, 0xC, 0xD, 0, 0x6789, 0xAAAA]);
    Ok(())
}

#[test]
fn loads_u32_tokens_with_wrapping_accumulation_and_keeps_short_tail() -> io::Result<()> {
    let path = write_test_file("FFFFFFFF 100000000")?;
    let mut output = [7, 8, 9];

    let result = load_hexadecimal_u32_file(&path, &mut output);
    fs::remove_file(path)?;

    assert!(result.is_ok());
    assert_eq!(output, [u32::MAX, 0, 9]);
    Ok(())
}

#[test]
fn validates_surplus_tokens_after_output_is_full() -> io::Result<()> {
    let path = write_test_file("1 2\n3 bad-token\n")?;
    let mut output = [0_u16; 2];

    let error =
        load_hexadecimal_u16_file(&path, &mut output).expect_err("invalid surplus text must fail");
    fs::remove_file(path)?;

    assert!(matches!(
        error,
        HexadecimalTextFileError::HexNumberExpected { line_number: 2 }
    ));
    assert_eq!(output, [1, 2]);
    Ok(())
}

#[test]
fn reports_the_line_and_keeps_values_written_before_an_error() -> io::Result<()> {
    let path = write_test_file("1\n2\n 3")?;
    let mut output = [9_u32; 3];

    let error =
        load_hexadecimal_u32_file(&path, &mut output).expect_err("a leading separator must fail");
    fs::remove_file(path)?;

    assert_eq!(error.to_string(), "Hex number expected, lineno: 3");
    assert_eq!(output, [1, 2, 9]);
    Ok(())
}

#[test]
fn rejects_a_hexadecimal_prefix() -> io::Result<()> {
    let path = write_test_file("0x12")?;
    let mut output = [9_u16; 2];

    let error = load_hexadecimal_u16_file(&path, &mut output)
        .expect_err("the recovered grammar does not accept a prefix");
    fs::remove_file(path)?;

    assert!(matches!(
        error,
        HexadecimalTextFileError::HexNumberExpected { line_number: 1 }
    ));
    assert_eq!(output, [0, 9]);
    Ok(())
}

#[test]
fn reports_a_missing_file_with_its_path() {
    let path = Path::new("missing-tiara-hexadecimal-file.txt");
    let mut output = [4_u16];

    let error =
        load_hexadecimal_u16_file(path, &mut output).expect_err("the path is deliberately absent");

    assert_eq!(
        error.to_string(),
        "File not found: missing-tiara-hexadecimal-file.txt"
    );
    assert_eq!(output, [4]);
}

fn write_test_file(contents: &str) -> io::Result<PathBuf> {
    let id = NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed);
    let folder = Path::new(".temp");
    fs::create_dir_all(folder)?;
    let path = folder.join(format!(
        "hexadecimal-text-file-{}-{id}.txt",
        std::process::id()
    ));
    fs::write(&path, contents)?;
    Ok(path)
}

#[test]
fn import_and_export_use_the_application_ports() -> Result<(), Box<dyn std::error::Error>> {
    let input: &dyn Import<Vec<u32>, Error = HexadecimalTextFileError> = &HexText;
    let output: &dyn Export<[u32], Error = io::Error> = &HexText;
    let values = input.import(b"00af | 100000000\r\nFFFFFFFF")?;
    assert_eq!(values, [175, 0, u32::MAX]);
    let mut encoded = Vec::new();
    output.export(&values, &mut encoded)?;
    assert_eq!(encoded, b"AF\n0\nFFFFFFFF\n");
    assert_eq!(input.import(&encoded)?, values);
    assert!(matches!(
        input.import(b"0\n1 zz"),
        Err(HexadecimalTextFileError::HexNumberExpected { line_number: 2 })
    ));
    assert!(input.import(&[0xFF]).is_err());
    let mut buffer = &mut [0_u8; 1][..];
    assert!(output.export(&values, &mut buffer).is_err());
    Ok(())
}
