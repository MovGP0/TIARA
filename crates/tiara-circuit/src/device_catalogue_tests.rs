use super::{Catalogue, Kind, Symbol, read_file, read_line};
use std::path::PathBuf;

const MAKER: &str = "Würth Elektronik";

fn a_folder(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("tiara-catalogue-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_subcircuit_line_gives_its_name_pins_symbol_and_category() {
    let entry = read_line(
        "SUBCKT WE_171011801       VOUT FB VIN PGND EN    TinaICS:171011801  [SMPS]  ; No processable comment",
        MAKER,
    )
    .unwrap();

    assert_eq!(entry.kind, Kind::Subcircuit);
    assert_eq!(entry.name, "WE_171011801");
    assert_eq!(entry.pins, ["VOUT", "FB", "VIN", "PGND", "EN"]);
    assert_eq!(
        entry.symbol,
        Symbol::Stored {
            library: "TinaICS".to_owned(),
            device: "171011801".to_owned()
        }
    );
    assert_eq!(entry.category, "SMPS");
    assert_eq!(entry.maker, MAKER);
    assert!(!entry.is_internal());
}

#[test]
fn a_model_line_has_a_drawn_symbol_and_no_pins() {
    let entry = read_line("MODEL  MHCNEN          <NMOSE> [Internal]", MAKER).unwrap();

    assert_eq!(entry.kind, Kind::Model);
    assert_eq!(entry.name, "MHCNEN");
    assert!(entry.pins.is_empty());
    assert_eq!(entry.symbol, Symbol::Drawn("NMOSE".to_owned()));
    assert!(entry.is_internal());
}

#[test]
fn a_vhdl_macro_line_is_read_too() {
    let entry = read_line("VHDLMACRO AD7394 MCU:AD7394 [ADDA]", MAKER).unwrap();
    assert_eq!(entry.kind, Kind::VhdlMacro);
    assert_eq!(entry.name, "AD7394");
    assert!(entry.pins.is_empty());
    assert_eq!(entry.bracketed_group(), "[ADDA]");
}

#[test]
fn a_line_that_is_not_an_entry_is_passed_over() {
    // The marker an encrypted library leaves behind.
    assert_eq!(read_line("LOCKED Yss=", MAKER), None);
    assert_eq!(read_line("", MAKER), None);
    assert_eq!(read_line("   ", MAKER), None);
    // A category with nothing in front of it.
    assert_eq!(read_line("[SMPS]", MAKER), None);
    // A word that is not a kind.
    assert_eq!(read_line("SOMETHING X <Y> [SMPS]", MAKER), None);
}

#[test]
fn a_makers_own_grouping_after_the_category_is_kept_but_not_counted() {
    let entry = read_line(
        "SUBCKT BSC0902NSI D G S Infineon:BSC0902NSI [NMOS|OptiMOS 30V-40V-N]",
        MAKER,
    )
    .unwrap();

    assert_eq!(entry.category, "NMOS|OptiMOS 30V-40V-N");
    assert_eq!(entry.group(), "NMOS");
    assert_eq!(entry.bracketed_group(), "[NMOS]");
}

#[test]
fn a_file_names_its_maker_once_and_its_parts_after() {
    let folder = a_folder("one-file");
    let path = folder.join("parts.tld");
    std::fs::write(
        &path,
        "Texas Instruments\r\n\
         SUBCKT OPA364 In+ In- Out Texas:OPA364 [OpAmp] ; nothing\r\n\
         SUBCKT Stage_0 A B <AutoShape> [Internal]\r\n\
         LOCKED Yss=\r\n",
    )
    .unwrap();

    let entries = read_file(&path);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name, "OPA364");
    assert_eq!(entries[0].maker, "Texas Instruments");
    assert!(entries[1].is_internal());

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_file_written_the_other_way_round_reads_the_same() {
    let folder = a_folder("utf16");
    let path = folder.join("wide.tld");
    let text = "Infineon\r\nSUBCKT 2EDF8275F OUTA GNDA Infineon:2EDF8275F [Gate_Driver]\r\n";
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(&path, bytes).unwrap();

    let entries = read_file(&path);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "2EDF8275F");
    assert_eq!(entries[0].maker, "Infineon");

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_accented_maker_survives_a_single_byte_file() {
    let folder = a_folder("latin");
    let path = folder.join("wurth.tld");
    // The installed files are Latin-1, not UTF-8.
    let mut bytes = b"W\xfcrth Elektronik\r\n".to_vec();
    bytes.extend_from_slice(b"SUBCKT WE_1 A B TinaICS:1 [SMPS]\r\n");
    std::fs::write(&path, bytes).unwrap();

    let entries = read_file(&path);
    assert_eq!(entries[0].maker, "Würth Elektronik");

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_folder_is_read_whole_and_sorted_by_name() {
    let folder = a_folder("folder");
    std::fs::write(
        folder.join("second.tld"),
        "Texas\nSUBCKT ZZZ A Texas:ZZZ [OpAmp]\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("first.tld"),
        "Texas\nSUBCKT AAA A Texas:AAA [NPN]\n",
    )
    .unwrap();
    // Not a catalogue file, and not read.
    std::fs::write(folder.join("first.lib"), "<Encrypted Library>\n").unwrap();

    let catalogue = Catalogue::read_folder(&folder);
    assert!(catalogue.is_loaded());
    assert_eq!(catalogue.entries().len(), 2);
    assert_eq!(catalogue.entries()[0].name, "AAA");

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_folder_that_is_not_there_gives_an_empty_catalogue() {
    let missing = std::env::temp_dir().join("tiara-no-such-catalogue");
    let _ = std::fs::remove_dir_all(&missing);

    let catalogue = Catalogue::read_folder(&missing);
    assert!(!catalogue.is_loaded());
    assert!(catalogue.categories().is_empty());
    assert!(!catalogue.knows("[OpAmp]"));
}

#[test]
fn the_pieces_parts_are_built_from_are_kept_out_of_the_interface() {
    let catalogue = Catalogue::holding(vec![
        read_line("SUBCKT OPA364 A B Texas:OPA364 [OpAmp]", MAKER).unwrap(),
        read_line("SUBCKT Stage_0 A <AutoShape> [Internal]", MAKER).unwrap(),
    ]);

    assert_eq!(catalogue.entries().len(), 2);
    assert_eq!(catalogue.parts().count(), 1);
    assert_eq!(catalogue.categories(), ["[OpAmp]"]);
    assert!(catalogue.knows("[OpAmp]"));
    assert!(!catalogue.knows("[Internal]"));
}

#[test]
fn the_categories_are_asked_of_the_catalogue_however_they_are_written() {
    let catalogue = Catalogue::holding(vec![
        read_line("SUBCKT OPA364 A B Texas:OPA364 [OpAmp]", MAKER).unwrap(),
    ]);

    assert!(catalogue.knows("[opamp]"));
    assert_eq!(catalogue.in_category("[OPAMP]").len(), 1);
    assert!(catalogue.find("opa364").is_some());
    assert!(catalogue.find("nothing").is_none());
}

#[test]
fn an_installed_catalogue_reads() {
    // Read from the installation at run time and never committed. Where
    // there is no installation there is nothing to check, and every other
    // test here stands on files it writes itself.
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return;
    };
    let folder = super::folder_in(&installation);
    if !folder.is_dir() {
        return;
    }

    let catalogue = Catalogue::read_folder(&folder);
    assert!(catalogue.is_loaded());
    // The installed catalogue is large, in many categories, and most of
    // it is parts rather than pieces.
    assert!(catalogue.entries().len() > 10_000);
    assert!(catalogue.categories().len() > 40);
    // Named rather than counted, so that a change in what is installed
    // does not quietly make this test say nothing.
    for category in ["[OpAmp]", "[NPN]", "[PNP]", "[NMOS]", "[SMPS]"] {
        assert!(catalogue.knows(category), "{category} should be known");
    }
    assert!(catalogue.parts().count() * 2 > catalogue.entries().len());
    assert!(catalogue.knows("[OpAmp]"));
}

#[test]
fn a_number_where_the_symbol_goes_means_the_default_library() {
    // DEVICES.DDB names its devices by number, and this is where those
    // numbers are referred to from.
    let entry = read_line("SUBCKT AD1580     C A     43     [Ref]", MAKER).unwrap();

    assert_eq!(entry.name, "AD1580");
    assert_eq!(entry.pins, ["C", "A"]);
    assert_eq!(entry.symbol, Symbol::Default("43".to_owned()));
    assert!(entry.is_placeable());
}

#[test]
fn a_part_whose_pinout_was_never_resolved_is_listed_and_not_offered() {
    let entry = read_line(
        "SUBCKT OPA1/BB         Unresolved pinout 6 terminals  [-]",
        MAKER,
    )
    .unwrap();

    assert_eq!(entry.name, "OPA1/BB");
    // The words where the pins would be are not pins, so none are kept.
    assert!(entry.pins.is_empty());
    assert_eq!(entry.symbol, Symbol::Unresolved);
    assert!(entry.is_unresolved());
    assert!(!entry.is_placeable());

    let catalogue = Catalogue::holding(vec![entry]);
    assert_eq!(catalogue.entries().len(), 1);
    assert_eq!(catalogue.parts().count(), 0);
    assert!(catalogue.categories().is_empty());
}

#[test]
fn the_catalogue_is_the_library_the_recovered_sorting_asks() {
    use crate::component_categories::{INTERNAL_CATEGORY, settle_category};

    let mut catalogue = Catalogue::holding(vec![
        read_line("SUBCKT OPA364 A B Texas:OPA364 [OpAmp]", MAKER).unwrap(),
        read_line("SUBCKT WE_1 A B TinaICS:1 [SMPS]", MAKER).unwrap(),
    ]);

    // A category the installation has parts in is kept as it is.
    assert_eq!(settle_category(&mut catalogue, "[OpAmp]"), "[OpAmp]");
    assert_eq!(settle_category(&mut catalogue, "[SMPS]"), "[SMPS]");

    // One it has no parts in goes where an unknown category goes, even
    // though the compiled-in list has it - which is the difference a
    // loaded library makes, and what the recovered code turns on.
    assert!(
        crate::component_categories::KNOWN_CATEGORIES.contains(&"[NPN]"),
        "the compiled-in list should have it"
    );
    assert_eq!(settle_category(&mut catalogue, "[NPN]"), INTERNAL_CATEGORY);

    // With nothing loaded the compiled-in list stands in, and then it is
    // kept.
    let mut empty = Catalogue::default();
    assert_eq!(settle_category(&mut empty, "[NPN]"), "[NPN]");
}

#[test]
fn tld_maps_file_origin_kinds_and_symbols_without_inventing_references() {
    use tiara_format_ports::{Export, Import};
    let port = super::Tld {
        source: "items.tld".into(),
        encoding: tiara_format_tld::Encoding::Utf16Le,
    };
    let catalogue=port.import(b"Maker\nSUBCKT X P N Lib:D [A]\nMODEL Y 001 [B]\nVHDLMACRO V <draw> [C]\nTSMMACRO U unresolved [-]").unwrap();
    assert_eq!(catalogue.entries().len(), 4);
    assert_eq!(catalogue.entries()[1].source, port.source);
    let mut output = Vec::new();
    port.export(&catalogue, &mut output).unwrap();
    assert!(output.starts_with(&[255, 254]));
    assert_eq!(port.import(&output).unwrap().entries(), catalogue.entries());
    let mut entries = catalogue.entries().to_vec();
    entries[1].maker = "Other".into();
    let mut out = Vec::new();
    assert!(
        port.export(&Catalogue::holding(entries.clone()), &mut out)
            .is_err()
    );
    entries[1].maker = "Maker".into();
    entries[0].symbol = Symbol::Automatic(vec!["P".into(), "N".into()]);
    assert!(port.export(&Catalogue::holding(entries), &mut out).is_err());
    assert!(out.is_empty());
}
