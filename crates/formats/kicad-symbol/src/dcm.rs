//! Legacy Eeschema documentation libraries. Each record belongs to a
//! symbol or alias by exact name, independently of the order in the .lib.
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Result};
use tiara_format_ports::Import;

pub const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_RECORDS: usize = 100_000;
const MAX_LINE: usize = 64 * 1024;

pub struct Dcm;

#[derive(Debug, Default)]
pub struct Documentation(BTreeMap<String, Entry>);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub description: String,
    pub keywords: String,
    pub datasheet: String,
}

impl Documentation {
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.0.get(name)
    }
}

fn invalid(line: usize, reason: &str) -> Error {
    Error::new(
        ErrorKind::InvalidData,
        format!("KiCad .dcm line {line}: {reason}"),
    )
}

impl Import<Documentation> for Dcm {
    type Error = Error;

    fn import(&self, bytes: &[u8]) -> Result<Documentation> {
        if bytes.len() > MAX_BYTES {
            return Err(invalid(1, "documentation exceeds 32 MiB"));
        }
        let text =
            std::str::from_utf8(bytes).map_err(|_| invalid(1, "expected UTF-8 documentation"))?;
        let mut lines = text.trim_start_matches('\u{feff}').lines().enumerate();
        let (_, header) = lines.next().ok_or_else(|| invalid(1, "empty document"))?;
        if !header
            .split_ascii_whitespace()
            .eq(["EESchema-DOCLIB", "Version", "2.0"])
        {
            return Err(invalid(1, "expected EESchema-DOCLIB Version 2.0"));
        }
        let mut docs = Documentation::default();
        let mut current = None;
        let mut ended = false;
        for (index, line) in lines {
            let at = index + 1;
            if line.len() > MAX_LINE || line.contains('\0') {
                return Err(invalid(at, "oversized line or NUL in documentation"));
            }
            let line = line.trim();
            if line == "#End Doc Library" {
                ended = true;
            }
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if ended {
                return Err(invalid(at, "unexpected data after end of library"));
            }
            let (key, value) = line
                .split_once(char::is_whitespace)
                .map_or((line, ""), |(k, v)| (k, v.trim()));
            if key == "$CMP" {
                if current.is_some() || value.is_empty() {
                    return Err(invalid(at, "expected a named, non-nested $CMP"));
                }
                if docs.0.len() >= MAX_RECORDS {
                    return Err(invalid(at, "too many documentation records"));
                }
                current = Some((value, at, Entry::default(), [false; 3]));
            } else if line == "$ENDCMP" {
                let (name, _, entry, _) = current
                    .take()
                    .ok_or_else(|| invalid(at, "unmatched $ENDCMP"))?;
                if docs.0.insert(name.into(), entry).is_some() {
                    return Err(invalid(at, "duplicate documentation for the same symbol"));
                }
            } else {
                let (_, _, entry, seen) = current
                    .as_mut()
                    .ok_or_else(|| invalid(at, "expected $CMP"))?;
                let (slot, field) = match key {
                    "D" => (0, &mut entry.description),
                    "K" => (1, &mut entry.keywords),
                    "F" => (2, &mut entry.datasheet),
                    _ => return Err(invalid(at, "unknown documentation field")),
                };
                if std::mem::replace(&mut seen[slot], true) {
                    return Err(invalid(at, "duplicate documentation field"));
                }
                value.clone_into(field);
            }
        }
        if let Some((_, start, _, _)) = current {
            return Err(invalid(start, "missing $ENDCMP"));
        }
        Ok(docs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const HEADER: &str = "EESchema-DOCLIB  Version 2.0\n";

    #[test]
    fn exact_alias_lookup_and_opaque_datasheet_paths() -> Result<()> {
        let text = format!(
            "\u{feff}{HEADER}#\n$CMP U\nD 10 µA #1\nK low power\nF ../docs/data sheet.pdf\n$ENDCMP\n$CMP U_A\nD Alternate\n$ENDCMP\n#End Doc Library\n"
        );
        let docs = Dcm.import(text.replace('\n', "\r\n").as_bytes())?;
        let base = docs.get("U").ok_or_else(|| Error::other("missing U"))?;
        assert_eq!(base.description, "10 µA #1");
        assert_eq!(base.keywords, "low power");
        assert_eq!(base.datasheet, "../docs/data sheet.pdf");
        assert!(docs.get("u").is_none());
        let alias = docs.get("U_A").ok_or_else(|| Error::other("missing U_A"))?;
        assert_eq!(alias.description, "Alternate");
        assert!(alias.datasheet.is_empty());
        Ok(())
    }

    #[test]
    fn refuses_ambiguous_truncated_and_unrelated_files() {
        for body in [
            "D missing",
            "$CMP X\nX unsupported\n$ENDCMP",
            "$CMP X\nD a\nD b\n$ENDCMP",
            "$CMP X\n$CMP Y\n$ENDCMP",
            "$CMP X\n#End Doc Library",
            "$ENDCMP",
            "$CMP X\n$ENDCMP\n$CMP X\n$ENDCMP",
            "#End Doc Library\n$CMP X\n$ENDCMP",
        ] {
            assert!(
                Dcm.import(format!("{HEADER}{body}").as_bytes()).is_err(),
                "{body}"
            );
        }
        assert!(Dcm.import(b"* model\n.SUBCKT X A B\n.ENDS\n").is_err());
        assert!(
            Dcm.import(format!("{HEADER}#{}", "x".repeat(MAX_LINE)).as_bytes())
                .is_err()
        );
    }
}
