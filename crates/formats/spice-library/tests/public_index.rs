use std::path::Path;
use tiara_format_spice_library::index::{Declaration, index};

fn verify(
    dir: &Path,
    file: &str,
    target: &str,
    family: Option<&str>,
    pins: usize,
) -> std::io::Result<()> {
    let declarations = index(&std::fs::read(dir.join(file))?)?;
    let mut hits = declarations
        .iter()
        .filter(|d| d.name().eq_ignore_ascii_case(target));
    match hits.next() {
        Some(Declaration::Model { family: kind, .. }) => assert_eq!(Some(kind.as_str()), family),
        Some(Declaration::Subcircuit(s)) => {
            assert!(family.is_none());
            assert_eq!(s.nodes.len(), pins);
        }
        _ => panic!("Missing or unsupported {target} in {file}"),
    }
    assert!(hits.next().is_none());
    Ok(())
}

#[test]
fn repository_libraries_include_mixed_vendor_syntax() -> std::io::Result<()> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../TIARA2/TIARA/examples/Spice");
    verify(&dir, "diodes.lib", "BA582_X", Some("D"), 0)?;
    verify(&dir, "transist.lib", "BC237BP_X", Some("NPN"), 0)?;
    verify(&dir, "spicetst.lib", "xMAX4200", None, 4)
}

#[test]
fn installed_model_headers_are_indexed_without_retaining_parameters() -> std::io::Result<()> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let dir = Path::new(&home).join("Spicelib");
    for (file, target, family, pins) in [
        ("APT.LIB", "APT15D60K", Some("D"), 0),
        ("PHILIFET.LIB", "BF245A", Some("NJF"), 0),
        ("NIOPA.LIB", "LM358/NS", None, 5),
        ("ZMODELS.LIB", "Q2N2222A", Some("NPN"), 0),
    ] {
        if dir.join(file).is_file() {
            verify(&dir, file, target, family, pins)?;
        }
    }
    Ok(())
}
