//! `Plain text report` import and export boundary (TIARA-8a4.36.67).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "text",
    name: "Plain text report",
    extensions: &["txt"],
};

use std::io::{self, Write};

/// A bill of materials with one tab-delimited heading row.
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
/// Checks a complete header (or legacy TIARA prefixes) and consecutive row numbers.
pub fn decode(bytes: &[u8]) -> io::Result<Report> {
    let text = std::str::from_utf8(bytes).map_err(io::Error::other)?;
    let mut lines = text.lines().peekable();
    let mut header = lines
        .next()
        .and_then(|line| line.strip_suffix('\t'))
        .ok_or_else(|| io::Error::other("expected tab-terminated report header"))?;
    // Older TIARA builds wrote one line for each growing prefix. Accept
    // that layout only if it starts with one field and grows one at a time.
    if !header.contains('\t') {
        while let Some(next) = lines.peek().and_then(|line| line.strip_suffix('\t')) {
            if next.starts_with("1.\t")
                || next
                    .strip_prefix(header)
                    .and_then(|tail| tail.strip_prefix('\t'))
                    .is_none_or(|field| field.contains('\t'))
            {
                break;
            }
            header = next;
            lines.next();
        }
    }
    let mut report = Report {
        headers: header.split('\t').map(str::to_owned).collect(),
        rows: Vec::new(),
    };
    for line in lines {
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

/// The native writer (`FUN_01984650`) appends one line after assembling all headings.
/// # Errors
/// Returns the first stream write error; previous writes remain in the stream.
pub fn write_report_text(
    writer: &mut impl Write,
    headers: &[String],
    generated_rows: &[String],
) -> io::Result<()> {
    for header in headers {
        writer.write_all(header.as_bytes())?;
        writer.write_all(b"\t")?;
    }
    writer.write_all(b"\r\n")?;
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
        assert_eq!(
            saved,
            "#\tQuantity\tLabel\t\r\n1.\t2\tΩ\r\n2.\t1\t\r\n".as_bytes()
        );
        assert_eq!(decode(&saved)?, record);
        Ok(())
    }

    #[test]
    fn renamed_headers_survive_empty_reports_and_trailing_empty_values() -> io::Result<()> {
        for data in ["", "1.\t1\tA\t\r\n"] {
            let text = format!("#\tQuantity\tBatch\tBatch\t\r\n{data}");
            let report = decode(text.as_bytes())?;
            assert_eq!(report.headers, ["#", "Quantity", "Batch", "Batch"]);
            let mut out = Vec::new();
            encode(&report, &mut out)?;
            assert_eq!(out, text.as_bytes());
        }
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
