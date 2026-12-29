//! Collect only the advertised terminals of the captured sheet. Individual
//! symbol pins are internal, even when they are not yet wired.
use super::{Choice, Document, Draft, Editor, Input, Loaded};
use std::collections::BTreeSet;

impl Choice {
    pub(super) fn schematic(
        body: &Document,
        name: String,
        defaults: String,
    ) -> Result<Self, String> {
        let ports = body.macro_ports();
        if ports.is_empty() {
            return Err("The draft has no Macro Pin components. Label each external terminal with a Macro Pin.".into());
        }
        if ports.len() > 512 {
            return Err("A macro can have at most 512 external terminals.".into());
        }
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        for (id, label) in &ports {
            if label.is_empty()
                || label.trim() != label
                || label.chars().count() > 128
                || label.chars().any(char::is_control)
            {
                return Err("Give each Macro Pin a name of 1–128 characters without surrounding spaces or control characters.".into());
            }
            if !ids.insert(*id) || !names.insert(label.to_lowercase()) {
                return Err(format!(
                    "Duplicate Macro Pin {label}. Give each terminal a unique name."
                ));
            }
        }
        for part in body.parts() {
            if ids.contains(&part.id) && part.pins.len() != 1 {
                return Err(format!(
                    "Macro Pin {} must have exactly one electrical pin.",
                    part.label
                ));
            }
        }
        Ok(Self {
            name,
            terminals: ports.into_iter().map(|(_, label)| label).collect(),
            optional_terminals: Vec::new(),
            defaults,
            line: 0,
            end_line: 0,
        })
    }
}

impl Editor {
    pub(crate) fn current_macro_source(&mut self, owner: &str) -> Result<Draft, String> {
        let origin = self.wizard_context(owner)?;
        let body = origin.0.document();
        let name = body
            .macro_interface()
            .map(|interface| interface.name.as_str())
            .or_else(|| self.path.as_deref()?.file_stem()?.to_str())
            .unwrap_or("Circuit");
        let choice = Choice::schematic(body, name.to_owned(), String::new())?;
        self.start_wizard(
            origin,
            Loaded {
                input: Input::Current,
                choices: vec![choice],
            },
        )
    }
}
