use super::{EditorSettings, LANGUAGES, PCB_LIBRARIES};

#[test]
fn extended_spice_export_defaults_off_and_reads_both_setting_names() {
    assert!(!EditorSettings::default().extended_spice_export);
    assert!(
        !serde_json::from_str::<EditorSettings>("{}")
            .unwrap()
            .extended_spice_export
    );
    for key in ["extended_spice_export", "ExtendedSpiceExport"] {
        let settings: EditorSettings =
            serde_json::from_value(serde_json::json!({ key: true })).unwrap();
        assert!(settings.extended_spice_export);
        let encoded = serde_json::to_value(&settings).unwrap();
        assert_eq!(encoded["extended_spice_export"], true);
        assert!(
            serde_json::from_value::<EditorSettings>(encoded)
                .unwrap()
                .extended_spice_export
        );
    }
}

/// What the running original was seen to tick, and nothing else.
const TICKED_AT_START: [&str; 14] = [
    "mn2DView",
    "mnGrid",
    "mnPinMarkers",
    "mnAppendValueToLabel",
    "mnShowLabels",
    "mnPackageNumbers",
    "mnToolBar",
    "mnComponentBar",
    "mnShowDigitalNodeStates",
    "mnNormalView",
    "mnNative",
    "AltiumPCBProject1",
    "FixSchematicEditor",
    "mnDockNetlistEditor",
];

#[test]
fn it_starts_where_the_original_starts() {
    let settings = EditorSettings::default();
    for command in TICKED_AT_START {
        assert_eq!(
            settings.is_checked(command),
            Some(true),
            "{command} is ticked in the original"
        );
    }
}

#[test]
fn nothing_else_starts_ticked() {
    let settings = EditorSettings::default();
    for command in EditorSettings::commands() {
        if TICKED_AT_START.contains(&command) || command == "mnAutoReWire" {
            continue;
        }
        assert_eq!(
            settings.is_checked(command),
            Some(false),
            "{command} is not ticked in the original"
        );
    }
}

#[test]
fn auto_wire_starts_on_which_is_not_what_one_would_assume() {
    // Read off the original's Insert menu, where it is ticked.
    assert!(EditorSettings::default().auto_wire);
}

#[test]
fn the_pcb_library_starts_on_altium_rather_than_tina() {
    let settings = EditorSettings::default();
    assert_eq!(settings.pcb_library, "ALTIUM");
    assert_eq!(settings.is_checked("TINAPCB1"), Some(false));
}

#[test]
fn a_switch_goes_off_and_on_again() {
    let mut settings = EditorSettings::default();
    assert!(settings.apply("mnGrid"));
    assert_eq!(settings.is_checked("mnGrid"), Some(false));

    assert!(settings.apply("mnGrid"));
    assert_eq!(settings.is_checked("mnGrid"), Some(true));
}

#[test]
fn the_two_layouts_are_one_choice_rather_than_two_switches() {
    let mut settings = EditorSettings::default();
    assert_eq!(settings.is_checked("mnNormalView"), Some(true));
    assert_eq!(settings.is_checked("mnPageLayoutView"), Some(false));

    settings.apply("mnPageLayoutView");
    assert_eq!(settings.is_checked("mnNormalView"), Some(false));
    assert_eq!(settings.is_checked("mnPageLayoutView"), Some(true));
}

#[test]
fn choosing_a_language_unchooses_the_last_one() {
    let mut settings = EditorSettings::default();
    settings.apply("mnLanguage.de");

    assert_eq!(settings.language, "German");
    assert_eq!(settings.is_checked("mnLanguage.de"), Some(true));
    assert_eq!(settings.is_checked("mnNative"), Some(false));
    assert_eq!(LANGUAGES.len(), 10);
}

#[test]
fn choosing_a_pcb_library_unchooses_the_last_one() {
    let mut settings = EditorSettings::default();
    settings.apply("TINAPCB1");

    assert_eq!(settings.pcb_library, "TINA");
    assert_eq!(settings.is_checked("AltiumPCBProject1"), Some(false));
    assert_eq!(PCB_LIBRARIES.len(), 8);
}

#[test]
fn a_command_that_is_not_a_setting_is_left_alone() {
    let mut settings = EditorSettings::default();
    assert!(!settings.apply("mnNew"));
    assert!(!settings.apply("Cut"));
    assert_eq!(settings.is_checked("mnNew"), None);
    assert_eq!(settings, EditorSettings::default());
}

#[test]
fn every_command_is_answered_and_can_be_ticked() {
    let mut settings = EditorSettings::default();
    for command in EditorSettings::commands() {
        assert!(settings.apply(command), "{command} should be answered");
        assert!(
            settings.is_checked(command).is_some(),
            "{command} should say whether it is ticked"
        );
    }
}

#[test]
fn there_are_as_many_commands_as_the_menus_carry() {
    // 21 switches, 2 layouts, 1 supported shape view, 10 languages, 8 libraries.
    assert_eq!(EditorSettings::commands().len(), 42);
}

#[test]
fn what_is_written_is_what_is_read_back() {
    let directory = std::env::temp_dir().join("tiara-settings-round-trip");
    let path = directory.join("settings.json");
    let _ = std::fs::remove_file(&path);

    let mut settings = EditorSettings::default();
    settings.apply("mnGrid");
    settings.apply("mnLanguage.fr");
    settings.write(&path).expect("the settings are written");

    assert_eq!(EditorSettings::read(&path), settings);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn settings_that_were_never_written_are_the_ones_to_start_with() {
    let missing = std::path::Path::new("no/such/settings.json");
    assert_eq!(EditorSettings::read(missing), EditorSettings::default());
}

#[test]
fn a_file_that_makes_no_sense_is_not_a_fault() {
    let directory = std::env::temp_dir().join("tiara-settings-nonsense");
    let path = directory.join("settings.json");
    std::fs::create_dir_all(&directory).expect("a directory to write into");
    std::fs::write(&path, "this is not settings").expect("a file to read back");

    assert_eq!(EditorSettings::read(&path), EditorSettings::default());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_file_missing_a_value_keeps_the_one_to_start_with() {
    let directory = std::env::temp_dir().join("tiara-settings-partial");
    let path = directory.join("settings.json");
    std::fs::create_dir_all(&directory).expect("a directory to write into");
    std::fs::write(&path, r#"{"grid": false}"#).expect("a file to read back");

    let settings = EditorSettings::read(&path);
    assert!(!settings.grid);
    assert!(settings.labels, "the rest are left where they start");
    let _ = std::fs::remove_dir_all(&directory);
}
