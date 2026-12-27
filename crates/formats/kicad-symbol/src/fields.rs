//! Expand `${name}` references to symbol fields inside text graphics.

use std::collections::BTreeMap;

use tiara_parts::{Component, drawing::Geometry};

use super::{Result, charge};

/// Replace each `${name}` in text graphics with the effective (inherited)
/// field value. Unknown, malformed and project variables stay literal.
/// Inserted values are never rescanned, so expansion cannot recurse.
pub fn expand(component: &mut Component, budget: &mut usize) -> Result<()> {
    if component.fields.is_empty()
        || !component
            .artwork
            .graphics
            .iter()
            .any(|g| matches!(&g.geometry, Geometry::Text { label } if label.value.contains("${")))
    {
        return Ok(());
    }
    // KiCad treats field references in graphic text as case insensitive.
    // Avoid guessing when different values share a folded name.
    let mut fields = BTreeMap::new();
    for field in &component.fields {
        let entry = fields
            .entry(field.name.to_uppercase())
            .or_insert(Some(field.value.as_str()));
        if *entry != Some(field.value.as_str()) {
            *entry = None;
        }
    }
    for graphic in &mut component.artwork.graphics {
        if let Geometry::Text { label } = &mut graphic.geometry
            && let Some(text) = substitute(&label.value, &fields, budget)?
        {
            label.value = text;
        }
    }
    Ok(())
}

/// Returns `None` when nothing was substituted, avoiding a reallocation.
fn substitute(
    text: &str,
    fields: &BTreeMap<String, Option<&str>>,
    budget: &mut usize,
) -> Result<Option<String>> {
    let mut out = String::new();
    let mut copied = 0;
    let mut cursor = 0;
    while let Some(found) = text[cursor..].find("${") {
        let open = cursor + found;
        let start = open + 2;
        let Some(len) = text[start..].find('}') else {
            break;
        };
        // Consume even malformed tokens once. Re-scanning nested or unmatched
        // openers would make a long run of them quadratic.
        cursor = start + len + 1;
        let name = &text[start..start + len];
        if name.is_empty() || name.contains(['$', '{']) {
            continue;
        }
        let Some(&Some(value)) = fields.get(&name.to_uppercase()) else {
            continue;
        };
        charge(budget, value.len())?;
        if copied == 0 {
            out.reserve(text.len() + value.len());
        }
        out.push_str(&text[copied..open]);
        out.push_str(value);
        copied = cursor;
    }
    if copied == 0 {
        return Ok(None);
    }
    out.push_str(&text[copied..]);
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::{BTreeMap, Result, substitute};

    fn run(text: &str, budget: &mut usize) -> Result<Option<String>> {
        let fields = BTreeMap::from([
            ("VALUE".into(), Some("10k")),
            ("REFERENCE".into(), Some("R1")),
            ("LOOP".into(), Some("${Value}")),
        ]);
        substitute(text, &fields, budget)
    }

    #[test]
    fn replaces_known_fields() -> Result<()> {
        let mut budget = 100;
        let text = run("${Value} at ${Reference}", &mut budget)?;
        assert_eq!(text.as_deref(), Some("10k at R1"));
        assert_eq!(budget, 100 - "10k".len() - "R1".len());
        Ok(())
    }

    #[test]
    fn keeps_unknown_and_project_variables() -> Result<()> {
        let mut budget = 100;
        assert_eq!(
            run("${PROJECTNAME} ${missing} ${other}", &mut budget)?,
            None
        );
        assert_eq!(budget, 100);
        Ok(())
    }

    #[test]
    fn keeps_malformed_references() -> Result<()> {
        let mut budget = 100;
        for text in ["${", "${}", "${Value", "$Value", "{Value}", "$ {Value}"] {
            assert_eq!(run(text, &mut budget)?, None, "{text}");
        }
        let nested = run("${a${Value}}", &mut budget)?;
        assert_eq!(nested, None);
        Ok(())
    }

    #[test]
    fn expands_once_without_recursion() -> Result<()> {
        let mut budget = 100;
        let text = run("${Loop}", &mut budget)?;
        assert_eq!(text.as_deref(), Some("${Value}"));
        Ok(())
    }

    #[test]
    fn preserves_surrounding_unicode() -> Result<()> {
        let mut budget = 100;
        let text = run("Ω${Value}µ", &mut budget)?;
        assert_eq!(text.as_deref(), Some("Ω10kµ"));
        Ok(())
    }

    #[test]
    fn ambiguous_fields_stay_literal() -> Result<()> {
        use tiara_format_ports::Import;
        use tiara_parts::drawing::Geometry;

        let symbols = crate::Symbols.import(
            br#"(kicad_symbol_lib(version 20241209)
          (symbol "Part"
            (property "Grade" "A")
            (property "GRADE" "B")
            (symbol "Part_1_0"
              (text "${grade}" (at 0 0 0) (effects (font (size 1 1)))))))"#,
        )?;
        let Geometry::Text { label } = &symbols[0].artwork.graphics[0].geometry else {
            panic!("expected text");
        };
        assert_eq!(label.value, "${grade}");
        Ok(())
    }

    #[test]
    fn charges_budget_before_growing() {
        let mut budget = 2;
        assert!(run("${Value}", &mut budget).is_err());
        assert_eq!(budget, 2);
    }

    #[test]
    fn inherited_text_uses_alias_properties_and_preserves_project_tokens() -> Result<()> {
        use tiara_format_ports::Import;
        use tiara_parts::drawing::Geometry;

        let symbols = crate::Symbols.import(
            br#"(kicad_symbol_lib(version 20241209)
          (symbol "Base"
            (property "Grade" "A")
            (symbol "Base_1_0"
              (text_box "${GRADE}/${grade} in ${YEAR}" (at 0 0 0) (size 20 4)
                (effects (font (size 1 1))))))
          (symbol "Derived" (extends "Base") (property "Grade" "B")))"#,
        )?;
        assert_eq!(symbols.len(), 2);
        for symbol in symbols {
            let Geometry::Text { label } = &symbol.artwork.graphics[0].geometry else {
                panic!("expected a text box");
            };
            assert_eq!(
                label.value,
                if symbol.name == "Base" {
                    "A/A in ${YEAR}"
                } else {
                    "B/B in ${YEAR}"
                }
            );
        }
        Ok(())
    }
}
