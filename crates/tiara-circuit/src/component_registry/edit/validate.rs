//! Syntax checks only. The desktop validates availability of the selected
//! registration against its inventory before accepting a new binding.

use super::{Document, Item, Row};
use std::path::Path;

impl Document {
    pub(super) fn check_item(&self, item: &Item, previous: Option<&Row>) -> Result<(), String> {
        let name = item.name();
        field(name, "name")?;
        if name.starts_with([';', '%', '!', '$']) || name.contains(['[', ']', '{', '}', '@']) {
            return Err("The name contains a reserved registry marker.".into());
        }
        let folded = name.to_lowercase();
        if previous.is_none_or(|row| row.item.name().to_lowercase() != folded)
            && self
                .lines
                .iter()
                .filter_map(|line| line.row.as_ref())
                .any(|row| {
                    std::mem::discriminant(&row.item) == std::mem::discriminant(item)
                        && row.item.name().to_lowercase() == folded
                })
        {
            return Err(format!(
                "The name {name} is already registered in this file."
            ));
        }
        match item {
            Item::Group { icon, .. } => icon_path(icon),
            Item::Component {
                code,
                handler,
                source,
                icon,
                path,
                ..
            } => {
                if *code == 0 || *code == i32::MIN {
                    return Err("Enter a nonzero component or family code.".into());
                }
                if *icon > i32::MAX.unsigned_abs() {
                    return Err("The icon index exceeds the registry integer range.".into());
                }
                field(handler, "handler")?;
                if !handler.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                    || !handler
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    return Err(
                        "Enter a handler identifier using letters, digits and underscores.".into(),
                    );
                }
                binding(*code, handler, source)?;
                icon_path(path)
            }
            Item::Include { .. } => Err(super::LOCKED.into()),
        }
    }
}

impl Item {
    fn name(&self) -> &str {
        match self {
            Self::Group { name, .. } | Self::Component { name, .. } | Self::Include { name } => {
                name
            }
        }
    }
}

fn field(text: &str, label: &str) -> Result<(), String> {
    if text.is_empty()
        || text.trim() != text
        || text.contains(',')
        || text
            .chars()
            .any(|c| c.is_control() || u8::try_from(c).is_err())
    {
        return Err(format!(
            "Enter a nonempty Latin-1 {label} without commas, controls or surrounding whitespace."
        ));
    }
    Ok(())
}

fn relative(value: &str) -> bool {
    !value.contains([':', '*', '?', '"', '<', '>', '|'])
        && value
            .split(['/', '\\'])
            .all(|part| !part.is_empty() && !part.ends_with(['.', ' ']) && part.trim() == part)
}

fn icon_path(value: &str) -> Result<(), String> {
    if !value.is_empty() {
        field(value, "icon path")?;
        if !relative(value) || value.contains(['{', '}']) {
            return Err("Enter a relative icon path without braces or traversal.".into());
        }
    }
    Ok(())
}

fn binding(code: i32, handler: &str, source: &str) -> Result<(), String> {
    field(source, "source")?;
    if handler.eq_ignore_ascii_case("TMacroHandler") {
        if handler == "TMacroHandler"
            && code == 57
            && source.strip_prefix("$TINA\\").is_some_and(|path| {
                relative(path) && crate::macro_symbol::file_in(Path::new("."), path).is_some()
            })
        {
            return Ok(());
        }
        return Err(r"Use code 57, TMacroHandler and a .tsm file under $TINA\MACROLIB.".into());
    }
    if let Some(category) = source.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        field(category, "category")?;
        if code >= 0 || category.contains(['[', ']']) {
            return Err("Use a negative family code and a single [category].".into());
        }
        return Ok(());
    }
    if !source.contains(['/', '\\', '[', ']'])
        && relative(source)
        && source.len() > 4
        && source.to_ascii_lowercase().ends_with(".dll")
    {
        return Ok(());
    }
    Err("Choose a DLL filename, [category] or a supported macro registration.".into())
}
