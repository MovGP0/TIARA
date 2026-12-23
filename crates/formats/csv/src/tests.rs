use super::*;

#[test]
fn quoted_fields_ragged_rows_and_blank_cells() -> io::Result<()> {
    let source = b"\"V(a,b)\",\"x\"\"y\",,\r\n\"line\r\nbreak\"\r\n";
    let rows = Csv.import(source)?;
    assert_eq!(rows[0], ["V(a,b)", "x\"y", "", ""]);
    assert_eq!(rows[1], ["line\r\nbreak"]);
    let mut output = Vec::new();
    Csv.export(&rows, &mut output)?;
    assert_eq!(output, source);
    Ok(())
}

#[test]
fn raw_bytes_survive_but_invalid_utf8_is_not_a_text_table() -> io::Result<()> {
    let bytes = b"name,\xff\r\n";
    let record = Document::read(bytes)?;
    let mut output = Vec::new();
    record.write(&mut output)?;
    assert_eq!(output, bytes);
    assert!(Csv.to_model(&record).is_err());
    assert!(Csv.export(&[vec![]], &mut output).is_err());
    assert_eq!(output, bytes);
    Ok(())
}
