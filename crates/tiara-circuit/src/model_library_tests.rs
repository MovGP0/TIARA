use super::{ENCRYPTED, Model, defines, is_encrypted, library_for, model_for};
use crate::device_catalogue::{Entry, Kind, Symbol};
use std::path::{Path, PathBuf};

/// A folder of this test's own. Tests run side by side and each one
/// clears up after itself, so sharing one would have them deleting each
/// other's files.
fn a_folder(which: &str) -> PathBuf {
    std::env::temp_dir().join(format!("tiara-models-{}-{which}", std::process::id()))
}

fn an_entry(name: &str, source: &str, kind: Kind) -> Entry {
    Entry {
        kind,
        name: name.to_owned(),
        pins: Vec::new(),
        symbol: Symbol::Drawn("<AutoShape>".to_owned()),
        category: "Misc".to_owned(),
        maker: "Someone".to_owned(),
        source: PathBuf::from(source),
    }
}

#[test]
fn a_readable_library_defining_the_part_can_be_included() {
    let folder = a_folder("readable");
    std::fs::create_dir_all(&folder).unwrap();
    let catalogue = folder.join("osc.tld");
    std::fs::write(&catalogue, "Maxim\n").unwrap();
    std::fs::write(
        folder.join("osc.lib"),
        "* a comment\n.SUBCKT MAX7375AXR105 V+ GND Clock\n.ENDS\n",
    )
    .unwrap();

    let found = model_for(
        &folder,
        &an_entry("MAX7375AXR105", "osc.tld", Kind::Subcircuit),
    );
    assert!(found.can_be_simulated());
    assert!(
        found
            .include()
            .is_some_and(|line| line.starts_with(".INCLUDE"))
    );

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_library_the_maker_keeps_to_itself_is_named_and_not_opened() {
    let folder = a_folder("encrypted");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("secret.lib"),
        format!("{ENCRYPTED}\n\u{1}\u{2}\u{3}"),
    )
    .unwrap();

    let found = model_for(&folder, &an_entry("PART", "secret.tld", Kind::Subcircuit));
    assert!(matches!(found, Model::Encrypted { .. }));
    // Nothing can be included, and nothing pretends otherwise.
    assert!(!found.can_be_simulated());
    assert_eq!(found.include(), None);

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_part_with_no_library_at_all_is_missing() {
    let folder = a_folder("missing");
    std::fs::create_dir_all(&folder).unwrap();
    let found = model_for(&folder, &an_entry("PART", "nothing.tld", Kind::Subcircuit));
    assert_eq!(found, Model::Missing);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_part_written_in_vhdl_has_no_spice_model_to_look_for() {
    let folder = a_folder("vhdl");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("hdl.lib"), ".SUBCKT PART A B\n.ENDS\n").unwrap();

    let found = model_for(&folder, &an_entry("PART", "hdl.tld", Kind::VhdlMacro));
    assert_eq!(found, Model::Missing);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_library_that_does_not_define_the_part_is_not_claimed_to() {
    let folder = a_folder("other");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("other.lib"), ".SUBCKT SOMETHINGELSE A B\n").unwrap();

    let found = model_for(&folder, &an_entry("PART", "other.tld", Kind::Subcircuit));
    assert_eq!(found, Model::Missing);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_model_card_counts_as_a_definition_as_well_as_a_subcircuit() {
    let folder = a_folder("modelcard");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("diodes.lib"), ".MODEL D1N4148 D(IS=2.5n)\n").unwrap();

    let found = model_for(&folder, &an_entry("D1N4148", "diodes.tld", Kind::Model));
    assert!(found.can_be_simulated());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_name_in_another_case_is_still_that_name() {
    let folder = a_folder("case");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("mixed.lib"), ".subckt max7375axr105 a b\n").unwrap();

    assert!(defines(&folder.join("mixed.lib"), "MAX7375AXR105"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_library_is_found_whatever_case_its_ending_is_in() {
    let folder = a_folder("ending");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("upper.LIB"), ".SUBCKT PART A\n").unwrap();

    assert!(library_for(&folder, Path::new("upper.tld")).is_some());
    assert_eq!(library_for(&folder, Path::new("none.tld")), None);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_installed_libraries_are_a_mixture_and_both_kinds_are_told_apart() {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return;
    };
    let folder = crate::device_catalogue::folder_in(&installation);
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return;
    };

    let (mut encrypted, mut readable) = (0_u32, 0_u32);
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|it| it.eq_ignore_ascii_case("lib"))
        {
            continue;
        }
        if is_encrypted(&path) {
            encrypted += 1;
        } else {
            readable += 1;
        }
    }

    // Both kinds are there on the installation here - 408 and 266 - and
    // what matters is that neither is mistaken for the other.
    assert!(encrypted > 0, "no encrypted libraries were recognised");
    assert!(readable > 0, "no readable libraries were recognised");
}

#[test]
fn optional_header_does_not_create_a_phantom_pin() {
    let declarations = super::declarations_from(
        ".subckt Demo B A\n+ Optional: VCC=$G_PWR\n+ params: gain=2\n.ends Demo",
    );
    let [super::Declaration::Subcircuit(pins)] = declarations["demo"].as_slice() else {
        panic!("missing subcircuit");
    };
    assert_eq!(pins, &["B", "A"]);
}
