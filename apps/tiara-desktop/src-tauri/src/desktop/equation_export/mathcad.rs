//! `MathCad` stays hidden without an installation template.
//! Conversion only supports explicit circuit constants and simple equation records.
use super::super::{
    EditorState, ExitPending, LibraryState, Ordering, with_library, with_workspace,
};
use std::io::Read;
use std::path::{Path, PathBuf};
use tiara_circuit::{spice_commands::parse_number, spice_netlist::Netlist};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    native_clipboard: bool,
    mathcad: bool,
    windows_help: bool,
}

fn template(library: &LibraryState<'_>) -> Result<Option<PathBuf>, String> {
    let root = with_library(library, |library| Ok(library.root()))?;
    Ok(root
        .map(|folder| folder.join("base.mcd"))
        .filter(|path| path.is_file()))
}

#[tauri::command]
pub fn equation_capabilities(library: LibraryState<'_>) -> Result<Capabilities, String> {
    Ok(Capabilities {
        native_clipboard: cfg!(windows),
        windows_help: cfg!(windows) && crate::help::file().is_some(),
        mathcad: template(&library)?.is_some(),
    })
}

fn assignments(netlist: &Netlist) -> Result<Vec<(String, String)>, String> {
    if !netlist.wanting.is_empty() {
        return Err(netlist.wanting.join("\n"));
    }
    netlist.lines.iter().map(|line| assignment(line)).collect()
}

fn assignment(line: &str) -> Result<(String, String), String> {
    let fields = line.split_whitespace().collect::<Vec<_>>();
    let (name, value) = match fields.as_slice() {
        [name, _, _, value] if name.starts_with(['R', 'C', 'L', 'V', 'I']) => (*name, *value),
        [name, _, _, dc, value]
            if name.starts_with(['V', 'I']) && dc.eq_ignore_ascii_case("dc") =>
        {
            (*name, *value)
        }
        _ => {
            return Err(format!(
                "MathCad needs a constant resistor, capacitor, inductor or DC source. \
                 Unsupported circuit card: {line}"
            ));
        }
    };
    let number = parse_number(value).map_err(|why| format!("MathCad symbol {name}: {why}"))?;
    Ok((name.to_owned(), number.to_string()))
}

fn worksheet(
    template: &Path,
    path: &Path,
    netlist: &Netlist,
    source: &str,
) -> Result<Vec<u8>, String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mcd"))
    {
        return Err("Choose a .mcd worksheet.".into());
    }
    if path.try_exists().map_err(|e| e.to_string())?
        && same_file::is_same_file(template, path).map_err(|e| e.to_string())?
    {
        return Err("Choose a destination other than the MathCad template.".into());
    }
    let mut bytes = vec![];
    std::fs::File::open(template)
        .map_err(|e| e.to_string())?
        .take(tiara_text::mathcad::MAX_TEMPLATE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    tiara_text::mathcad::encode(&bytes, &assignments(netlist)?, source)
}

#[tauri::command]
pub async fn export_equation_mathcad(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    exiting: tauri::State<'_, ExitPending>,
    source: String,
) -> Result<Option<String>, String> {
    let base = template(&library)?.ok_or("The MathCad template base.mcd is unavailable.")?;
    let owner = with_workspace(&state, |workspace| {
        Ok(workspace.active_mut().interactive_owner())
    })?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Export to MathCad")
        .add_filter("MathCad file", &["mcd"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    with_workspace(&state, |workspace| {
        if exiting.0.load(Ordering::Acquire) || owner != workspace.active_mut().interactive_owner()
        {
            return Err("The circuit changed or is closing. Start the export again.".into());
        }
        let path = file.path();
        workspace.protect_output_path(path)?;
        let bytes = worksheet(
            &base,
            path,
            &workspace.active_mut().equation_netlist(),
            &source,
        )?;
        tiara_formats::atomic_file::write(path, &bytes).map_err(|why| why.to_string())?;
        Ok(Some(path.display().to_string()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn template_is_preserved_and_constant_cards_become_numeric_assignments()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let base = folder.path().join("base.mcd");
        let target = folder.path().join("output.mcd");
        let fixture = b".EQN 6 0 2 0\r\n1\x11\r\n";
        std::fs::write(&base, fixture)?;
        let mut netlist = Netlist {
            lines: vec!["R1 1 0 1k".into(), "V1 1 0 DC 3.3".into()],
            ..Netlist::default()
        };
        assert_eq!(
            assignments(&netlist)?,
            [("R1".into(), "1000".into()), ("V1".into(), "3.3".into())]
        );
        let result = worksheet(&base, &target, &netlist, "U=V1")?;
        assert!(result.starts_with(fixture));
        assert!(result.windows(4).any(|s| s == b"1000"));
        std::fs::hard_link(&base, &target)?;
        assert!(worksheet(&base, &target, &netlist, "U=V1").is_err());
        assert_eq!(std::fs::read(&base)?, fixture);
        netlist.lines.push("D1 1 0 D".into());
        assert!(assignments(&netlist).is_err());
        Ok(())
    }
}
