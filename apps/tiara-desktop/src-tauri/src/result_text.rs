use serde::Deserialize;
use tiara_text::equation_text::{self, EquationText, TextFormat};

use crate::AxisFont;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResultTextDraft {
    pub body: String,
    pub format: TextFormat,
    pub font: AxisFont,
    pub background: Option<String>,
    pub border: bool,
}

impl ResultTextDraft {
    /// Validates staged appearance and lays out source for the result editor.
    ///
    /// # Errors
    /// Rejects empty or malformed text and invalid presentation data.
    pub fn prepare(&self) -> Result<EquationText, String> {
        self.font.validate_for("Text")?;
        if self.background.as_ref().is_some_and(|color| {
            color.len() != 7
                || !color.starts_with('#')
                || !color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        }) {
            return Err("Text background color must be #RRGGBB or transparent.".into());
        }
        let content =
            equation_text::interpret(&self.body, self.format).map_err(|why| why.to_string())?;
        if content.lines.is_empty() {
            return Err("Enter at least one line of text.".into());
        }
        crate::symbol_font::validate(&content)?;
        Ok(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_text::equation_text::EquationNode;

    #[test]
    fn result_text_respects_source_format_and_validates_appearance() -> Result<(), String> {
        let mut draft = ResultTextDraft {
            body: r"Gain = \f(Vout,Vin)".into(),
            format: TextFormat::Plain,
            font: AxisFont {
                family: "Arial".into(),
                size_points: 10,
                bold: true,
                italic: false,
                underline: false,
                strikeout: false,
                color: None,
            },
            background: Some("#1f2530".into()),
            border: true,
        };
        assert!(matches!(
            draft.prepare()?.lines[0].as_slice(),
            [EquationNode::Text { .. }]
        ));
        draft.format = TextFormat::Tina;
        assert!(matches!(
            draft.prepare()?.lines[0].as_slice(),
            [EquationNode::Text { .. }, EquationNode::Fraction { .. }]
        ));
        draft.background = Some("red".into());
        assert!(draft.prepare().unwrap_err().contains("background"));
        draft.background = None;
        draft.body.clear();
        assert!(draft.prepare().unwrap_err().contains("one line"));
        Ok(())
    }
}
