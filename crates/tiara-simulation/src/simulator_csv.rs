//! Conversion between CSV records and TIARA simulation result tables.
use super::{Error, Table, csv_without_layout};
use std::io::{self, Write};
use tiara_format_csv::codec::Document;
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

/// Simulator output may include a layout trailer and missing numeric samples.
pub struct TableCsv;

fn text(bytes: &[u8]) -> Result<&str, Error> {
    std::str::from_utf8(bytes).map_err(|why| Error::Unreadable(why.to_string()))
}

impl ImportMapper<Document, Table> for TableCsv {
    type Error = Error;

    fn to_model(&self, document: &Document) -> Result<Table, Error> {
        let mut records = document
            .records
            .iter()
            .filter(|r| r.len() != 1 || !r[0].iter().all(u8::is_ascii_whitespace));
        let header = records
            .next()
            .ok_or_else(|| Error::Unreadable("the simulator wrote nothing".to_owned()))?;
        let columns = header
            .iter()
            .map(|name| Ok(text(name)?.trim().to_owned()))
            .collect::<Result<_, Error>>()?;
        // RSpice can report partial rows. Keep missing or non-numeric cells as
        // gaps, preserving the legacy plotting behavior.
        let rows = records
            .map(|row| {
                row.iter()
                    .map(|cell| Ok(text(cell)?.trim().parse::<f64>().unwrap_or(f64::NAN)))
                    .collect::<Result<Vec<_>, Error>>()
            })
            .collect::<Result<_, _>>()?;
        Ok(Table { columns, rows })
    }
}

impl Import<Table> for TableCsv {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Table, Error> {
        let data = csv_without_layout(text(bytes)?);
        let document =
            Document::read(data.as_bytes()).map_err(|why| Error::Unreadable(why.to_string()))?;
        self.to_model(&document)
    }
}

impl ExportMapper<Table, Document> for TableCsv {
    type Error = io::Error;

    fn to_record(&self, table: &Table) -> io::Result<Document> {
        if table.columns.is_empty()
            || table
                .columns
                .iter()
                .any(|name| name.trim().is_empty() || name.trim() != name)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Simulation CSV requires nonempty, trimmed column names",
            ));
        }
        let mut records = Vec::with_capacity(table.rows.len() + 1);
        records.push(table.columns.iter().map(String::as_bytes).collect());
        for (index, row) in table.rows.iter().enumerate() {
            if row.len() != table.columns.len() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "Simulation row {} has {} values for {} columns",
                        index + 1,
                        row.len(),
                        table.columns.len()
                    ),
                ));
            }
            records.push(row.iter().map(f64::to_string).collect());
        }
        Ok(Document { records })
    }
}

impl Export<Table> for TableCsv {
    type Error = io::Error;
    fn export(&self, table: &Table, out: &mut dyn Write) -> io::Result<()> {
        self.to_record(table)?.write(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn result_columns_containing_commas_survive_export() -> Result<(), Box<dyn std::error::Error>> {
        let bytes = b"time,\"V(a,b)\"\r\n0,1.25\r\n";
        let table = TableCsv.import(bytes)?;
        assert_eq!(table.columns, ["time", "V(a,b)"]);
        assert_eq!(table.rows, [vec![0.0, 1.25]]);
        let mut out = Vec::new();
        TableCsv.export(&table, &mut out)?;
        assert_eq!(out, bytes);
        Ok(())
    }

    #[test]
    fn partial_rows_remain_readable_but_are_not_silently_exported() -> Result<(), Error> {
        let table = TableCsv.import(b"time,signal\n0,?\n1\n")?;
        assert!(table.rows[0][1].is_nan());
        let mut out = Vec::new();
        assert!(TableCsv.export(&table, &mut out).is_err());
        assert!(out.is_empty());
        Ok(())
    }
}
