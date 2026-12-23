use super::{Entry, Group, REGISTRY_FILE, Registry, Source, in_words, read_entry, read_group};
use std::path::PathBuf;

fn a_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("tiara-registry-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_group_header_says_what_it_is_and_whether_it_is_shown() {
    let shown = read_group("[!id_group_basic]:{basic}").unwrap();
    assert_eq!(shown.id, "id_group_basic");
    assert!(shown.shown);
    assert_eq!(shown.icon_path.as_deref(), Some("basic"));
    assert_eq!(shown.caption(), "Basic");

    // The one the bar does not show carries a different marker.
    let hidden = read_group("[$id_group_train_exam]:{train_exam}").unwrap();
    assert!(!hidden.shown);
    assert_eq!(hidden.caption(), "Train Exam");

    // And one with no icon of its own.
    let plain = read_group("[!id_group_rf]").unwrap();
    assert_eq!(plain.icon_path, None);
    assert_eq!(plain.caption(), "Rf");

    assert_eq!(read_group("[]"), None);
}

#[test]
fn a_button_says_what_draws_it() {
    let entry =
        read_entry("id_component_resistor,9,TResistor,AnaComps.dll,2,basic/resistor").unwrap();

    assert_eq!(entry.id, "id_component_resistor");
    assert_eq!(entry.code, 9);
    assert_eq!(entry.handler, "TResistor");
    assert_eq!(entry.source, Source::Library("AnaComps.dll".to_owned()));
    assert_eq!(entry.icon, 2);
    assert_eq!(entry.caption(), "Resistor");
}

#[test]
fn a_button_may_stand_for_a_whole_category_instead_of_a_library() {
    let entry = read_entry(
        "id_component_operational_amplifiers,-1100,TSpiceMacroCompHandler,[OpAmp],119,manufacturers_models/operational_amplifiers",
    )
    .unwrap();

    assert_eq!(entry.code, -1100);
    assert_eq!(entry.source, Source::Category("[OpAmp]".to_owned()));
    assert_eq!(entry.caption(), "Operational Amplifiers");
}

#[test]
fn a_button_with_no_icon_path_is_named_by_its_own_id() {
    let entry = read_entry("id_component_jumper,3,TJumper,AnaComps.dll,1").unwrap();
    assert_eq!(entry.caption(), "Jumper");
}

#[test]
fn a_line_that_is_not_a_button_is_passed_over() {
    assert_eq!(read_entry(""), None);
    assert_eq!(read_entry("one,two"), None);
    // A code that is not a number is not a button.
    assert_eq!(read_entry("id,notanumber,T,AnaComps.dll,0,a/b"), None);
}

#[test]
fn a_registry_reads_its_groups_and_their_buttons_in_order() {
    let folder = a_folder("whole");
    let path = folder.join(REGISTRY_FILE);
    std::fs::write(
        &path,
        "; TINA Component Registry V2.0\n\
         \n\
         [!id_group_basic]:{basic}\n\
         id_component_ground,2,TGnd,AnaComps.dll,0,basic/ground\n\
         id_component_resistor,9,TResistor,AnaComps.dll,2,basic/resistor\n\
         \n\
         [!id_group_switches]:{switches}\n\
         id_component_switch,52,TSwitch,AnaComps.dll,9,switches/switch\n",
    )
    .unwrap();

    let registry = Registry::read(&path);
    assert!(registry.is_loaded());
    assert_eq!(registry.groups().len(), 2);
    assert_eq!(registry.tabs().len(), 2);
    assert_eq!(registry.buttons(), 3);
    assert_eq!(registry.groups()[0].entries[1].caption(), "Resistor");

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_registry_reads_in_the_ones_it_names() {
    let folder = a_folder("included");
    std::fs::write(
        folder.join("extra.tcr"),
        "[!id_group_extra]:{extra}\nid_component_thing,1,TThing,AnaComps.dll,0,extra/thing\n",
    )
    .unwrap();
    let path = folder.join(REGISTRY_FILE);
    std::fs::write(
        &path,
        "%extra.tcr\n[!id_group_basic]:{basic}\nid_component_ground,2,TGnd,AnaComps.dll,0,basic/ground\n",
    )
    .unwrap();

    let registry = Registry::read(&path);
    assert_eq!(registry.groups().len(), 2);
    // What is read in comes first, because it is named first.
    assert_eq!(registry.groups()[0].id, "id_group_extra");

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_registry_that_names_itself_stops() {
    let folder = a_folder("circular");
    let path = folder.join(REGISTRY_FILE);
    std::fs::write(
        &path,
        format!("%{REGISTRY_FILE}\n[!id_group_basic]:{{basic}}\n"),
    )
    .unwrap();

    let registry = Registry::read(&path);
    assert_eq!(registry.groups().len(), 1);

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_registry_that_is_not_there_gives_an_empty_bar() {
    let missing = std::env::temp_dir().join("tiara-no-such-registry.tcr");
    let _ = std::fs::remove_file(&missing);

    let registry = Registry::read(&missing);
    assert!(!registry.is_loaded());
    assert!(registry.tabs().is_empty());
}

#[test]
fn a_hidden_group_is_read_and_not_shown() {
    let registry = Registry::holding(vec![
        Group {
            id: "id_group_basic".to_owned(),
            shown: true,
            icon_path: None,
            entries: vec![Entry {
                id: "id_component_ground".to_owned(),
                code: 2,
                handler: "TGnd".to_owned(),
                source: Source::Library("AnaComps.dll".to_owned()),
                icon: 0,
                icon_path: "basic/ground".to_owned(),
            }],
        },
        Group {
            id: "id_group_train_exam".to_owned(),
            shown: false,
            icon_path: None,
            entries: Vec::new(),
        },
    ]);

    assert_eq!(registry.groups().len(), 2);
    assert_eq!(registry.tabs().len(), 1);
}

#[test]
fn an_identifier_reads_as_words() {
    assert_eq!(in_words("basic"), "Basic");
    assert_eq!(in_words("analog_control"), "Analog Control");
    assert_eq!(in_words("flip-flops"), "Flip-flops");
    assert_eq!(in_words(""), "");
}

#[test]
fn the_installed_registry_holds_the_bar_the_port_draws() {
    // Read from the installation at run time and never committed.
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return;
    };
    let path = super::file_in(&installation);
    if !path.is_file() {
        return;
    }

    let registry = Registry::read(&path);
    assert!(registry.is_loaded());
    // Fifteen tabs, which is what the editor's own strip shows.
    assert_eq!(registry.tabs().len(), 15);
    assert!(registry.buttons() > 200);
    assert_eq!(registry.tabs()[0].id, "id_group_basic");
}

#[test]
fn standalone_registry_maps_all_button_fields_and_refuses_unresolved_includes() {
    use tiara_format_ports::{Export, Import};
    let input = b"[!basic]:{basic}\r\nid,-3,Handler,[FET],7,x/y\r\n[$hidden]\r\nr,2,T,A.dll,1";
    let registry = super::Tcr.import(input).unwrap();
    let mut output = Vec::new();
    super::Tcr.export(&registry, &mut output).unwrap();
    assert_eq!(
        super::Tcr.import(&output).unwrap().groups(),
        registry.groups()
    );
    assert!(super::Tcr.import(b"%test.tcr").is_err());
    assert!(super::Tcr.import(b"id,-3,H,S,0").is_err());
    let mut groups = registry.groups().to_vec();
    groups[0].entries[0].source = Source::Library("[FET]".into());
    let mut out = Vec::new();
    assert!(
        super::Tcr
            .export(&Registry::holding(groups), &mut out)
            .is_err()
    );
    assert!(out.is_empty());
}
