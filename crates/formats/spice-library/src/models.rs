//! Selection from a local library of independent .MODEL statements.
use tiara_format_spice::{model, source};

#[derive(Debug)]
pub struct Model {
    pub name: String,
    pub family: String,
    pub assignments: Vec<(String, String)>,
}

/// Select the requested declaration, or the sole model if the name is blank.
/// This adapter only accepts standalone declarations and an optional final .END.
/// # Errors
/// Reject malformed, missing or ambiguous definitions and any other statements.
pub fn select(bytes: &[u8], requested: &str) -> Result<Model, String> {
    let text = super::text(bytes).map_err(|why| why.to_string())?;
    // The deck scanner consumes its first line as a title. In a library the
    // very first line can already be a directive, including an unsafe one.
    let deck = format!("\n{text}");
    let source = source::scan(&deck).map_err(|why| why.message)?;
    let mut selected = None;
    for (index, record) in source.records.iter().enumerate() {
        if record.head.text.eq_ignore_ascii_case(".END")
            && record.fields.is_empty()
            && index + 1 == source.records.len()
        {
            break;
        }
        let declaration = model::parse(record).map_err(|why| {
            format!(
                "Cannot read {} in a model-only library. {}",
                record.head.text, why.message
            )
        })?;
        let name = declaration.name.text;
        if !requested.is_empty() && !name.eq_ignore_ascii_case(requested) {
            continue;
        }
        if selected.is_some() {
            return Err(if requested.is_empty() {
                "This file contains several models. Specify a model name.".into()
            } else {
                format!("Duplicate .MODEL declaration for {requested}.")
            });
        }
        selected = Some(Model {
            name: name.into(),
            family: declaration.family.text.to_ascii_uppercase(),
            assignments: declaration
                .assignments
                .into_iter()
                .map(|(key, value)| (key.text.to_ascii_uppercase(), value.text.into()))
                .collect(),
        });
    }
    selected.ok_or_else(|| format!("No matching .MODEL declaration found for {requested}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_first_line_and_continuations() -> Result<(), String> {
        let model = select(
            b"\xef\xbb\xbf.model A D(IS=1p,\n+N=2)\n.MODEL B NPN\n.end\n",
            "a",
        )?;
        assert_eq!(model.name, "A");
        assert_eq!(model.family, "D");
        assert_eq!(
            model.assignments,
            [("IS".into(), "1p".into()), ("N".into(), "2".into())]
        );
        assert_eq!(select(b"* title\n.model ONLY D\n", "")?.name, "ONLY");
        Ok(())
    }

    #[test]
    fn rejects_other_statements_and_ambiguous_names() {
        for source in [
            ".include source\n.model a d",
            ".model a d\n.lib other",
            ".model a d\n.control\n.endc",
            ".if 0\n.model a d\n.endif",
            ".model a d\n.end\n.model b d",
            ".model a d\n.model A D",
            ".model a d (bad)",
            ".model b d",
            ".model a d\0",
        ] {
            assert!(select(source.as_bytes(), "a").is_err(), "{source}");
        }
        assert!(select(b".model a d\n.model b d", "").is_err());
    }
}
