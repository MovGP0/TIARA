//! Installed TSMLD catalogues, read by `FUN_01baa480` and `FUN_01baa930`.
//!
//! Each line names a macro, its path under `MacroLib`, and a category. Asterisks
//! encode spaces in the first two whitespace-delimited fields. The files and
//! the embedded symbols remain external to TIARA.

use crate::device_catalogue::{Entry, Kind, Symbol};
use std::path::Path;

pub fn read(root: &Path) -> Vec<Entry> {
    let folder = root.join("MACROLIB");
    let Ok(files) = std::fs::read_dir(&folder) else {
        return Vec::new();
    };
    files
        .flatten()
        .filter(|file| {
            file.path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tsmld"))
        })
        .flat_map(|file| {
            let source = file.path();
            let text = crate::device_catalogue::decode(&std::fs::read(&source).unwrap_or_default());
            text.lines()
                .filter_map(|line| entry(line, &source))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn entry(line: &str, source: &Path) -> Option<Entry> {
    let line = line.split(';').next()?.trim();
    let opened = line.rfind('[')?;
    let closed = line.rfind(']')?;
    let category = line.get(opened + 1..closed)?.trim();
    if category.is_empty() {
        return None;
    }
    let mut fields = line.get(..opened)?.split_whitespace();
    let name = fields.next()?.replace('*', " ");
    let relative = format!(
        "MACROLIB/{}",
        fields.next()?.replace('*', " ").replace('\\', "/")
    );
    if fields.next().is_some() || crate::macro_symbol::file_in(Path::new("."), &relative).is_none()
    {
        return None;
    }
    Some(Entry {
        kind: Kind::NativeMacro,
        name,
        pins: Vec::new(),
        symbol: Symbol::Macro(relative),
        category: category.to_owned(),
        maker: "Installed macro library".into(),
        source: source.to_path_buf(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsml_descriptors_preserve_category_and_relative_macro_identity() {
        let entry = entry(
            "OWNED*BOARD Boards\\OWNED*BOARD.TSM [ModuleBreakout]",
            Path::new("owned.TSMLD"),
        )
        .unwrap();
        assert_eq!(entry.name, "OWNED BOARD");
        assert_eq!(
            entry.symbol,
            Symbol::Macro("MACROLIB/Boards/OWNED BOARD.TSM".into())
        );
        assert_eq!(entry.identity().catalogue, "owned.TSMLD");
        assert_eq!(entry.group(), "ModuleBreakout");
        assert!(
            entry.pins.is_empty(),
            "terminals must be read from the macro, not this descriptor"
        );
    }

    #[test]
    fn bad_descriptors_cannot_supply_an_external_file_or_fake_pinout() {
        for line in [
            "BAD ..\\private.TSM [X]",
            "BAD C:\\private.TSM [X]",
            "BAD owned.dll [X]",
            "BAD owned.TSM",
            "BAD 1 2 owned.TSM [X]",
        ] {
            assert!(entry(line, Path::new("owned.TSMLD")).is_none(), "{line}");
        }
    }
}
