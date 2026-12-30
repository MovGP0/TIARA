//! Editor palettes and the separate choices made in Editor Options.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scheme {
    pub id: String,
    pub name: String,
    pub mode: Mode,
    pub colors: [String; 27],
    /// Replacement colors in the editor's fixed source order.
    pub mappings: [String; 16],
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ColorSchemes {
    /// Empty until the first palette edit. The editor supplies the defaults.
    pub definitions: Vec<Scheme>,
    /// Follow the current theme when no scheme is selected.
    pub active: Option<String>,
    pub auto_shape: u8,
}

impl ColorSchemes {
    /// # Errors
    /// Rejects an unknown scheme or an invalid autoshape palette index.
    pub fn validate_selection(&self) -> Result<(), &'static str> {
        if self.auto_shape > 3 {
            return Err("Choose an autoshape color scheme from 0 to 3.");
        }
        if let Some(id) = &self.active
            && !matches!(id.as_str(), "light" | "dark")
            && !self.definitions.iter().any(|scheme| scheme.id == *id)
        {
            return Err("The selected color scheme no longer exists.");
        }
        Ok(())
    }

    /// # Errors
    /// Rejects invalid palette edits, including deletion of either built-in scheme.
    pub fn replace_definitions(&mut self, definitions: Vec<Scheme>) -> Result<(), &'static str> {
        validate_definitions(&definitions)?;
        if let Some(id) = &self.active
            && !definitions.iter().any(|scheme| scheme.id == *id)
        {
            self.active = None;
        }
        self.definitions = definitions;
        Ok(())
    }
}

fn validate_definitions(definitions: &[Scheme]) -> Result<(), &'static str> {
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for scheme in definitions {
        for value in [&scheme.id, &scheme.name] {
            if value.is_empty() || value.trim() != value || value.contains(char::is_control) {
                return Err(
                    "Use nonempty, trimmed color scheme IDs and names without control characters.",
                );
            }
        }
        if !ids.insert(scheme.id.to_lowercase()) || !names.insert(scheme.name.to_lowercase()) {
            return Err("Use unique color scheme IDs and names.");
        }
        for color in scheme.colors.iter().chain(&scheme.mappings) {
            if color.len() != 7
                || !color.starts_with('#')
                || !color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            {
                return Err("Use #rrggbb for every schematic and mapped color.");
            }
        }
    }
    for (id, mode) in [("light", Mode::Light), ("dark", Mode::Dark)] {
        if !definitions
            .iter()
            .any(|scheme| scheme.id == id && scheme.mode == mode)
        {
            return Err("Keep both system color schemes in their original modes.");
        }
    }
    Ok(())
}

// Ignore only the damaged palette field when reading settings. IPC remains strict.
pub(super) fn read<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Option<ColorSchemes>, D::Error> {
    let value = serde_json::Value::deserialize(input)?;
    Ok(serde_json::from_value::<ColorSchemes>(value)
        .ok()
        .filter(|schemes| {
            schemes.validate_selection().is_ok()
                && (schemes.definitions.is_empty()
                    || validate_definitions(&schemes.definitions).is_ok())
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor_settings::EditorSettings;
    use serde_json::json;

    fn palette(id: &str, mode: Mode) -> Scheme {
        Scheme {
            id: id.into(),
            name: id.into(),
            mode,
            colors: std::array::from_fn(|_| "#ffffff".into()),
            mappings: std::array::from_fn(|_| "#ABCDEF".into()),
        }
    }

    #[test]
    fn rejects_invalid_definitions_before_replacing_the_palette() -> Result<(), &'static str> {
        let system = vec![palette("light", Mode::Light), palette("dark", Mode::Dark)];
        let mut current = ColorSchemes::default();
        current.replace_definitions(system.clone())?;
        let saved = current.clone();
        assert!(current.replace_definitions(vec![]).is_err());
        assert!(current.replace_definitions(system[1..].to_vec()).is_err());
        let mut reversed = system.clone();
        reversed[1].mode = Mode::Light;
        assert!(current.replace_definitions(reversed).is_err());
        for (id, name) in [
            ("", "Blue"),
            ("DARK", "Blue"),
            ("blue", "Light"),
            ("blue", " light "),
            ("blue", " "),
            ("blue", "Bad\nname"),
        ] {
            let mut list = system.clone();
            list.push(Scheme {
                name: name.into(),
                ..palette(id, Mode::Dark)
            });
            assert!(current.replace_definitions(list).is_err());
        }
        for invalid in ["fff", "abcedf", "#fff", "#00000000", "#12345g", "#aé012"] {
            let mut list = system.clone();
            list[1].mappings[15] = invalid.into();
            assert!(current.replace_definitions(list).is_err());
        }
        assert_eq!(saved, current);
        Ok(())
    }

    #[test]
    fn damaged_palette_keeps_unrelated_preferences() -> Result<(), Box<dyn std::error::Error>> {
        let schemes = ColorSchemes {
            active: Some("dark".into()),
            auto_shape: 3,
            definitions: vec![palette("light", Mode::Light), palette("dark", Mode::Dark)],
        };
        let valid = json!({"language": "French", "colorSchemes": schemes});
        let restored: EditorSettings = serde_json::from_value(valid.clone())?;
        assert_eq!(restored.color_schemes, Some(schemes));
        for (key, value) in [
            ("/active", json!("missing")),
            ("/autoShape", json!(4)),
            ("/definitions/0/colors/26", json!("no hex")),
            ("/definitions/0/colors", json!([])),
            ("/definitions/0/mappings", json!(["#123456"])),
            ("/definitions/1/mode", json!("sepia")),
        ] {
            let mut damaged = valid.clone();
            *damaged["colorSchemes"]
                .pointer_mut(key)
                .ok_or("missing test key")? = value;
            let settings: EditorSettings = serde_json::from_value(damaged)?;
            assert_eq!(settings.language, "French");
            assert!(settings.color_schemes.is_none());
            assert!(
                serde_json::to_value(settings)?
                    .get("colorSchemes")
                    .is_none()
            );
        }
        Ok(())
    }
}
