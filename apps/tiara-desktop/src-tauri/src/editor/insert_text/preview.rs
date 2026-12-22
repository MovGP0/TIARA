use tiara_text::equation_text::{self, EquationText, TextFormat};

use super::{Editor, validate_entry_text};

impl Editor {
    /// Interpret a staged source without changing the document or entry token.
    /// # Errors
    /// Refuses stale entry, unsupported storage and invalid or unsupported source.
    pub fn preview_text(
        &self,
        token: &str,
        body: &str,
        format: TextFormat,
    ) -> Result<EquationText, String> {
        self.current_text_session(token)?;
        validate_entry_text(body)?;
        let content = equation_text::interpret(body, format).map_err(|error| error.to_string())?;
        crate::symbol_font::validate(&content)?;
        Ok(content)
    }
}
