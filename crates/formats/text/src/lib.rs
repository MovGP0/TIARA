//! `Plain text report` import and export boundary (TIARA-8a4.36.67).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "text",
    name: "Plain text report",
    extensions: &["txt"],
};

use std::io::{self, Write};

/// The native bill of materials prints a growing header prefix per line.
/// Each body string contains the tab-separated fields after the row number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub headers: Vec<String>,
    pub rows: Vec<String>,
}

impl Report {
    /// # Errors
    /// Require unambiguous fields for the round-trip codec.
    pub fn validate(&self) -> io::Result<()> {
        if self.headers.is_empty()
            || self.headers.iter().any(|h| h.contains(['\t', '\r', '\n']))
            || self.rows.iter().any(|row| {
                row.contains(['\r', '\n']) || row.split('\t').count() + 1 != self.headers.len()
            })
        {
            return Err(io::Error::other(
                "invalid report header, field count or line break",
            ));
        }
        Ok(())
    }
}

/// # Errors
/// Checks accumulated headers and consecutive numbered rows.
pub fn decode(bytes: &[u8]) -> io::Result<Report> {
    let text = std::str::from_utf8(bytes).map_err(io::Error::other)?;
    let mut report = Report {
        headers: Vec::new(),
        rows: Vec::new(),
    };
    let mut prefix = "";
    for line in text.lines() {
        if report.rows.is_empty()
            && let Some(field) = line
                .strip_prefix(prefix)
                .and_then(|tail| tail.strip_suffix('\t'))
            && !field.contains('\t')
        {
            report.headers.push(field.to_owned());
            prefix = line;
            continue;
        }
        let number = report.rows.len() + 1;
        let row = line
            .strip_prefix(&format!("{number}.\t"))
            .ok_or_else(|| io::Error::other(format!("expected report row {number}")))?;
        report.rows.push(row.to_owned());
    }
    report.validate()?;
    Ok(report)
}

/// # Errors
/// Validates the report before writing and reports I/O failures.
pub fn encode(report: &Report, mut output: impl Write) -> io::Result<()> {
    report.validate()?;
    write_report_text(&mut output, &report.headers, &report.rows)
}

/// Writes recovered accumulated header prefixes and numbered internal rows.
/// # Errors
/// Returns the first stream write error; previous writes remain in the stream.
pub fn write_report_text(
    writer: &mut impl Write,
    headers: &[String],
    generated_rows: &[String],
) -> io::Result<()> {
    let mut prefix = String::new();
    for header in headers {
        prefix.push_str(header);
        prefix.push('\t');
        write_line(writer, &prefix)?;
    }
    for (index, generated_row) in generated_rows.iter().enumerate() {
        write_line(writer, &format!("{}.\t{generated_row}", index + 1))?;
    }
    Ok(())
}

fn write_line(writer: &mut impl Write, line: &str) -> io::Result<()> {
    writer.write_all(line.as_bytes())?;
    writer.write_all(b"\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_rows_include_empty_cells_and_non_ascii_labels() -> io::Result<()> {
        let text = "#\t\r\n#\tQuantity\t\r\n#\tQuantity\tLabel\t\r\n1.\t2\tΩ\r\n2.\t1\t\r\n";
        let record = decode(text.as_bytes())?;
        assert_eq!(record.headers, ["#", "Quantity", "Label"]);
        assert_eq!(record.rows, ["2\tΩ", "1\t"]);
        let mut saved = Vec::new();
        encode(&record, &mut saved)?;
        assert_eq!(saved, text.as_bytes());
        Ok(())
    }
    #[test]
    fn rejects_bad_prefixes_and_missing_rows() {
        for text in [
            "",
            "#\t\nQ\t\n",
            "#\t\n#\tQ\t\n2.\t5\n",
            "#\t\n#\tQ\t\n1.\t2\t3\n",
        ] {
            assert!(decode(text.as_bytes()).is_err());
        }
    }
}
