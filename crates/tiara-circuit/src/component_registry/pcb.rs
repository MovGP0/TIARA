//! PCB-only component wizard registration (`FUN_01bc3070`).
//!
//! A registry edit splices one declaration into the original bytes. It never
//! expands includes or rewrites existing captions, icons, comments or whitespace.
use std::path::Path;

use super::tcr::{File, Row};

/// Register an absolute path to the wizard's accepted macro in a visible group.
///
/// An empty registry starts with a new group. Names are compared against the
/// supplied registry, without reading any files named by includes.
///
/// # Errors
/// Rejects invalid or ambiguous fields, unsupported encodings, duplicate names
/// and groups whose ownership or visibility cannot be established.
pub fn register(
    previous: &[u8],
    group: &str,
    component: &str,
    path: &Path,
) -> Result<Vec<u8>, String> {
    for (field, name) in [(group, "group"), (component, "component")] {
        validate(field, name)?;
        if field.contains(['[', ']', ';', '%']) || field.starts_with(['!', '$']) {
            return Err(format!("Invalid registry {name} name."));
        }
    }
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("tsm"))
    {
        return Err("Choose an absolute .tsm macro path for registration.".into());
    }
    let path = path
        .to_str()
        .ok_or("The macro path is not representable in a TCR file.")?;
    validate(path, "macro path")?;
    let insertion = insertion_point(previous, group, component)?;
    let (before, after) = previous.split_at(insertion.unwrap_or(previous.len()));
    let eol = line_ending(before);
    let start = if !before.is_empty() && !before.ends_with(b"\n") {
        eol
    } else {
        ""
    };
    let header = if insertion.is_none() {
        let last = before
            .strip_suffix(b"\n")
            .unwrap_or(before)
            .rsplit(|&b| b == b'\n')
            .next();
        let separator = if last.is_some_and(|line| !line.trim_ascii().is_empty()) {
            eol
        } else {
            ""
        };
        format!("{separator}[!{group}]{eol}")
    } else {
        String::new()
    };
    let end = if previous.is_empty() || before.ends_with(b"\n") {
        eol
    } else {
        ""
    };
    let added = format!("{start}{header}{component},57,TMacroHandler,{path},0{end}");
    let mut result = Vec::with_capacity(previous.len() + added.len());
    result.extend_from_slice(before);
    for c in added.chars() {
        result.push(u8::try_from(c).map_err(|_| "TCR requires Latin-1 text.")?);
    }
    result.extend_from_slice(after);
    Ok(result)
}

fn validate(value: &str, field: &str) -> Result<(), String> {
    if value.is_empty()
        || value.trim() != value
        || value.contains(',')
        || value
            .chars()
            .any(|c| c.is_control() || u8::try_from(c).is_err())
    {
        return Err(format!(
            "Enter a nonempty Latin-1 {field} without commas, controls or surrounding whitespace."
        ));
    }
    Ok(())
}

fn line_ending(before: &[u8]) -> &'static str {
    if let Some(i) = before.iter().rposition(|&b| b == b'\n')
        && !before[..i].ends_with(b"\r")
    {
        "\n"
    } else {
        "\r\n"
    }
}

fn insertion_point(bytes: &[u8], group: &str, component: &str) -> Result<Option<usize>, String> {
    if (!bytes.is_ascii() && std::str::from_utf8(bytes).is_ok())
        || bytes
            .iter()
            .any(|&b| matches!(b, 0..=8 | 11..=12 | 14..=31 | 127..=159))
        || bytes
            .split_inclusive(|&b| b == b'\n')
            .any(|line| line.strip_suffix(b"\r\n").unwrap_or(line).contains(&b'\r'))
    {
        return Err("Expected an ASCII or Latin-1 TCR file with LF or CRLF line endings.".into());
    }
    let file = File::parse(bytes).map_err(|e| format!("Cannot edit this TCR file: {e}"))?;
    let wanted = group.to_lowercase();
    let name = component.to_lowercase();
    let mut at = 0;
    let mut in_group = false;
    let mut target = false;
    let mut insertion = None;
    for (line, row) in bytes.split_inclusive(|&b| b == b'\n').zip(file.rows) {
        at += line.len();
        match row {
            Row::Header(header) => {
                if !matches!(header.marker, '!' | '$') {
                    return Err(format!("Unknown registry group marker for {}.", header.id));
                }
                in_group = true;
                target = header.id.to_lowercase() == wanted;
                if target {
                    if insertion.is_some() {
                        return Err(format!("Registry group {group} is ambiguous."));
                    }
                    if header.marker != '!' {
                        return Err(format!("Registry group {group} is hidden."));
                    }
                    insertion = Some(at);
                }
            }
            Row::Button(button) => {
                if !in_group {
                    return Err("Registry button precedes its group.".into());
                }
                if button.id.to_lowercase() == name {
                    return Err(format!("Component {component} is already registered."));
                }
                if target {
                    insertion = Some(at);
                }
            }
            Row::Include(_) if target => {
                return Err(format!(
                    "An include can change the active registry group {group}."
                ));
            }
            Row::Other(text) if !text.is_empty() && !text.starts_with(';') => {
                return Err("Unrecognized registry line. Check the TCR file.".into());
            }
            Row::Other(_) | Row::Include(_) => {}
        }
    }
    Ok(insertion)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component_registry::{Source, Tcr};
    use tiara_format_ports::Import;

    #[cfg(windows)]
    const FILE: &str = r"C:\PCB components\Mount.TSM";
    #[cfg(not(windows))]
    const FILE: &str = "/PCB components/Mount.TSM";

    #[test]
    fn new_registry_imports_with_the_native_handler_code_and_default_icon() -> Result<(), String> {
        let bytes = register(&[], "Board parts", "Clip", Path::new(FILE))?;
        assert_eq!(
            bytes,
            format!("[!Board parts]\r\nClip,57,TMacroHandler,{FILE},0\r\n").as_bytes()
        );
        let registry = Tcr.import(&bytes).map_err(|why| why.to_string())?;
        assert_eq!(registry.buttons(), 1);
        assert_eq!(registry.tabs()[0].id, "Board parts");
        let inserted = &registry.tabs()[0].entries[0];
        assert_eq!(inserted.id, "Clip");
        assert_eq!(inserted.handler, "TMacroHandler");
        assert_eq!(inserted.code, 57);
        assert_eq!(inserted.icon, 0);
        assert!(inserted.icon_path.is_empty());
        assert_eq!(inserted.source, Source::Library(FILE.into()));
        Ok(())
    }

    #[test]
    fn only_splices_the_entry_before_trailing_comments_and_blank_lines() -> Result<(), String> {
        let prefix = b"; Caf\xe9\r\n%vendor.tcr\n [!Parts]:{custom}  ; header\r\n;keep\nA, -2,T,[Cat],004,,extra , 2\n";
        let suffix = b"  ; after\r\n \t \n[$Tools]:{t}\r\nB,3,T,Library,0";
        let input = [prefix.as_slice(), suffix.as_slice()].concat();
        let result = register(&input, "parts", "Bügel", Path::new(FILE))?;
        let mut expected = prefix.to_vec();
        expected.extend_from_slice(b"B\xfcgel,57,TMacroHandler,");
        expected.extend_from_slice(FILE.as_bytes());
        expected.extend_from_slice(b",0\n");
        expected.extend_from_slice(suffix);
        assert_eq!(result, expected);
        assert!(register(&result, "Other", "BÜGEL", Path::new(FILE)).is_err());
        Ok(())
    }

    #[test]
    fn preserves_terminated_and_unterminated_registries() -> Result<(), String> {
        for (original, front, back) in [
            ("[!Parts]", "[!Parts]\r\n", ""),
            (
                "[!Other]\nA,1,H,L,0",
                "[!Other]\nA,1,H,L,0\n\n[!Parts]\n",
                "",
            ),
            ("[!Other]\r\n\r\n", "[!Other]\r\n\r\n[!Parts]\r\n", "\r\n"),
            ("[!Parts]\n; note", "[!Parts]\n", "\n; note"),
            ("[!Parts]\r\n[!Other]\n", "[!Parts]\r\n", "\r\n[!Other]\n"),
        ] {
            let result = register(original.as_bytes(), "Parts", "New", Path::new(FILE))?;
            assert_eq!(
                result,
                format!("{front}New,57,TMacroHandler,{FILE},0{back}").as_bytes()
            );
            assert_eq!(
                Tcr.import(&result)
                    .map_err(|why| why.to_string())?
                    .groups()
                    .iter()
                    .find(|g| g.id == "Parts")
                    .ok_or("Missing group")?
                    .entries[0]
                    .id,
                "New"
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_ambiguous_registries_and_unsafe_field_boundaries() {
        for input in [
            b"[!parts]\n[!Parts]".as_slice(),
            b"[$PARTS]\n",
            b"[!Parts]\n%linked.tcr\n[!Tools]\n",
            b"[!Other]\nclip,1,T,L,0\n",
            b"[!Parts]\nBad,1\n",
            b"[!Parts",
            b"[?Parts]\n",
            b"Orphan,1,T,L,0",
            b"\xff\xfe[\x00!\x00",
            b"\xef\xbb\xbf[!Parts]\n",
            b"[!Parts]\r[!Tools]\r",
            "[!Füße]\n".as_bytes(),
        ] {
            assert!(
                register(input, "Parts", "Clip", Path::new(FILE)).is_err(),
                "{input:?}"
            );
        }
        for invalid in [
            "", "Space ", " R", "A,B", ";comment", "%incl", "[!new]", "A\nB", "A\rB", "X\0Y", "Ω",
        ] {
            assert!(register(&[], invalid, "Clip", Path::new(FILE)).is_err());
            assert!(register(&[], "Parts", invalid, Path::new(FILE)).is_err());
        }
        for invalid in [
            "relative.tsm".into(),
            format!("{FILE}.tsc"),
            format!("{FILE},x.tsm"),
            format!("{FILE}\nname.tsm"),
            format!("{FILE}Ω.tsm"),
        ] {
            assert!(register(&[], "Parts", "Clip", Path::new(&invalid)).is_err());
        }
    }
}
