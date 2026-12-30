use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

struct SettingsFile(PathBuf);

impl SettingsFile {
    fn new() -> std::io::Result<Self> {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&directory)?;
        Ok(Self(directory.join(format!(
            "page-settings-{}-{}.json",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ))))
    }
}

impl Drop for SettingsFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn schematic_options_default_and_persist_together() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|why| why.to_string())?;
    std::fs::write(&file.0, r#"{"language":"German","auto_wire":false}"#)
        .map_err(|why| why.to_string())?;
    let mut preferences = EditorPreferences::read(&file.0);
    let defaults = SchematicEditorOptions {
        ac_base_function: AcBaseFunction::Cosine,
        renumber_on_paste: true,
        autosave_minutes: 5,
        autosave_history: 5,
        save_picture_as_gif: false,
        mouse_wheel_zooming: Some(true),
        measurement_unit: Some(MeasurementUnit::Millimetre),
        resume_workspace: Some(false),
        compress_tsc: Some(true),
        bom_headings: Some([const { String::new() }; 4]),
        color_schemes: None,
    };
    assert_eq!(preferences.schematic_options(), defaults);
    let original = preferences.settings.clone();
    let changed = SchematicEditorOptions {
        ac_base_function: AcBaseFunction::Sine,
        renumber_on_paste: false,
        autosave_minutes: 0,
        autosave_history: 18,
        save_picture_as_gif: true,
        mouse_wheel_zooming: Some(false),
        measurement_unit: Some(MeasurementUnit::Inch),
        resume_workspace: Some(true),
        compress_tsc: Some(false),
        bom_headings: Some(["Part", "", "Bin", "Code"].map(str::to_owned)),
        color_schemes: None,
    };
    for options in [&changed, &defaults] {
        preferences.set_schematic_options(options.clone())?;
        let expected = EditorSettings {
            ac_base_function: options.ac_base_function,
            renumber_on_paste: options.renumber_on_paste,
            autosave_minutes: options.autosave_minutes,
            autosave_history: options.autosave_history,
            save_picture_as_gif: options.save_picture_as_gif,
            mouse_wheel_zooming: options.mouse_wheel_zooming.unwrap_or_default(),
            measurement_unit: options.measurement_unit.unwrap_or_default(),
            start_as_new: !options.resume_workspace.unwrap_or_default(),
            compress_tsc: options.compress_tsc.unwrap_or_default(),
            bom_headings: options.bom_headings.clone().unwrap_or_default(),
            ..original.clone()
        };
        assert_eq!(preferences.settings, expected);
        assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    }
    let mut blocked = EditorPreferences::read(&file.0.join("settings.json"));
    blocked.set_schematic_options(defaults.clone())?;
    assert!(blocked.set_schematic_options(changed).is_err());
    assert_eq!(blocked.schematic_options(), defaults);
    Ok(())
}

#[test]
fn schematic_options_preserve_scroll_when_older_clients_save() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|why| why.to_string())?;
    std::fs::write(
        &file.0,
        r#"{"MouseWheelZooming":false,"CompressedTSCFormat":false}"#,
    )
    .map_err(|why| why.to_string())?;
    let mut prefs = EditorPreferences::read(&file.0);
    assert_eq!(prefs.schematic_options().mouse_wheel_zooming, Some(false));
    prefs.set_schematic_options(SchematicEditorOptions {
        mouse_wheel_zooming: None,
        compress_tsc: None,
        renumber_on_paste: false,
        ..prefs.schematic_options()
    })?;
    let reopened = EditorPreferences::read(&file.0);
    assert_eq!(
        reopened.schematic_options().mouse_wheel_zooming,
        Some(false)
    );
    assert!(!reopened.schematic_options().renumber_on_paste);
    assert_eq!(reopened.schematic_options().compress_tsc, Some(false));
    Ok(())
}

fn palettes() -> Vec<Scheme> {
    use tiara_core::editor_settings::color_schemes::Mode;

    [
        ("light", Mode::Light),
        ("dark", Mode::Dark),
        ("blue", Mode::Light),
    ]
    .into_iter()
    .map(|(id, mode)| Scheme {
        id: id.into(),
        name: id.into(),
        mode,
        colors: std::array::from_fn(|_| "#88ccff".into()),
        mappings: std::array::from_fn(|_| "#101112".into()),
    })
    .collect()
}

#[test]
fn color_schemes_commit_definitions_separately_and_preserve_choices()
-> Result<(), Box<dyn std::error::Error>> {
    let file = SettingsFile::new()?;
    let mut prefs = EditorPreferences::read(&file.0);
    let mut choice = ColorSchemes {
        active: Some("dark".into()),
        auto_shape: 3,
        definitions: vec![],
    };
    let mut options = prefs.schematic_options();
    options.color_schemes = Some(choice.clone());
    let payload = serde_json::to_value(&options)?;
    assert_eq!(
        payload["colorSchemes"],
        serde_json::json!({"definitions": [], "active": "dark", "autoShape": 3})
    );
    prefs.set_schematic_options(serde_json::from_value(payload)?)?;
    let accepted = prefs.settings.clone();

    // Saving only the inner dialog must survive a restart and outer cancellation.
    prefs.save_color_schemes(palettes())?;
    choice.definitions = palettes();
    let expected = EditorSettings {
        color_schemes: Some(choice.clone()),
        ..accepted
    };
    assert_eq!(prefs.settings, expected);
    assert_eq!(EditorPreferences::read(&file.0).settings, expected);

    // An older form can still choose an ID but cannot undo a later palette edit.
    let mut newer = palettes();
    newer[2].colors[26] = "#113355".into();
    prefs.save_color_schemes(newer.clone())?;
    choice.active = Some("blue".into());
    options.color_schemes = Some(choice.clone());
    prefs.set_schematic_options(options.clone())?;
    choice.definitions = newer;
    prefs.set_schematic_options(SchematicEditorOptions {
        color_schemes: None,
        renumber_on_paste: false,
        ..prefs.schematic_options()
    })?;
    assert_eq!(
        EditorPreferences::read(&file.0)
            .settings
            .color_schemes
            .as_ref(),
        Some(&choice)
    );

    choice.definitions.pop();
    choice.active = None;
    prefs.save_color_schemes(choice.definitions.clone())?;
    assert!(prefs.set_schematic_options(options).is_err());
    assert!(!prefs.settings.renumber_on_paste);
    assert_eq!(prefs.settings.color_schemes, Some(choice));
    assert_eq!(EditorPreferences::read(&file.0).settings, prefs.settings);
    Ok(())
}

#[test]
fn color_schemes_validation_and_failed_writes_leave_accepted_state_intact()
-> Result<(), Box<dyn std::error::Error>> {
    let file = SettingsFile::new()?;
    let mut prefs = EditorPreferences::read(&file.0);
    prefs.save_color_schemes(palettes())?;
    let accepted = prefs.settings.clone();
    let bytes = std::fs::read(&file.0)?;
    let mut invalid = palettes();
    invalid[1].colors[0] = "#abc".into();
    assert!(prefs.save_color_schemes(invalid).is_err());
    for (id, auto_shape) in [("missing", 0), ("dark", 4)] {
        let mut options = prefs.schematic_options();
        options.renumber_on_paste = false;
        let schemes = options.color_schemes.as_mut().ok_or("no saved palettes")?;
        schemes.active = Some(id.into());
        schemes.auto_shape = auto_shape;
        assert!(prefs.set_schematic_options(options).is_err());
    }
    let mut options = prefs.schematic_options();
    options
        .color_schemes
        .as_mut()
        .ok_or("no saved palettes")?
        .auto_shape = 2;
    prefs.path = file.0.join("blocked.json");
    assert!(prefs.set_schematic_options(options).is_err());
    assert_eq!(prefs.settings, accepted);
    assert!(prefs.save_color_schemes(palettes()[..2].to_vec()).is_err());
    assert_eq!(prefs.settings, accepted);
    assert_eq!(std::fs::read(&file.0)?, bytes);
    Ok(())
}

#[test]
fn bom_headings_survive_legacy_commands_and_reject_report_separators() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|why| why.to_string())?;
    let mut prefs = EditorPreferences::read(&file.0);
    let names = ["Supplier", "  ", "Lot", "Bin"].map(str::to_owned);
    prefs.set_schematic_options(SchematicEditorOptions {
        bom_headings: Some(names.clone()),
        ..prefs.schematic_options()
    })?;
    prefs.set_schematic_options(SchematicEditorOptions {
        bom_headings: None,
        renumber_on_paste: false,
        ..prefs.schematic_options()
    })?;
    let accepted = EditorPreferences::read(&file.0);
    assert_eq!(accepted.settings.bom_headings, names);
    assert!(!accepted.settings.renumber_on_paste);
    for bad in ["Bad\tname", "Bad\r\nfield", "Bad\0heading"] {
        let mut invalid = names.clone();
        invalid[2] = bad.to_owned();
        assert!(
            prefs
                .set_schematic_options(SchematicEditorOptions {
                    bom_headings: Some(invalid),
                    renumber_on_paste: true,
                    ..prefs.schematic_options()
                })
                .is_err()
        );
        assert_eq!(prefs.settings, accepted.settings);
        assert_eq!(EditorPreferences::read(&file.0).settings, accepted.settings);
    }
    Ok(())
}

#[test]
fn save_picture_as_gif_defaults_off_loads_old_files_and_persists_alone() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|why| why.to_string())?;
    // A settings file written before the option existed.
    std::fs::write(
        &file.0,
        r#"{"language":"German","auto_wire":false,"renumber_on_paste":false}"#,
    )
    .map_err(|why| why.to_string())?;
    let mut preferences = EditorPreferences::read(&file.0);
    assert!(!preferences.save_picture_as_gif());
    assert!(!EditorSettings::default().save_picture_as_gif);
    let original = preferences.settings.clone();
    assert_eq!(original.language, "German");
    assert!(!original.auto_wire);
    assert!(!original.renumber_on_paste);
    for enabled in [true, true, false, true] {
        preferences.set_schematic_options(SchematicEditorOptions {
            save_picture_as_gif: enabled,
            ..preferences.schematic_options()
        })?;
        let expected = EditorSettings {
            save_picture_as_gif: enabled,
            ..original.clone()
        };
        assert_eq!(preferences.save_picture_as_gif(), enabled);
        assert_eq!(preferences.settings, expected);
        assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    }

    // The original's own key name is accepted as well.
    std::fs::write(&file.0, r#"{"SavePictureAsGIF":true,"language":"French"}"#)
        .map_err(|why| why.to_string())?;
    let reopened = EditorPreferences::read(&file.0);
    assert!(reopened.save_picture_as_gif());
    assert_eq!(reopened.settings.language, "French");

    // A failed save keeps the accepted value and leaves the disk untouched.
    let bytes = std::fs::read(&file.0).map_err(|why| why.to_string())?;
    let mut blocked = EditorPreferences::read(&file.0.join("blocked.json"));
    let before = blocked.settings.clone();
    assert!(
        blocked
            .set_schematic_options(SchematicEditorOptions {
                save_picture_as_gif: true,
                ..blocked.schematic_options()
            })
            .is_err()
    );
    assert!(!blocked.save_picture_as_gif());
    assert_eq!(blocked.settings, before);
    assert_eq!(
        std::fs::read(&file.0).map_err(|why| why.to_string())?,
        bytes
    );
    Ok(())
}

#[test]
fn autosave_options_validate_before_writing_and_handle_legacy_settings() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|why| why.to_string())?;
    std::fs::write(
        &file.0,
        r#"{"AutoSaveInterval":0,"AutoSaveHistoryDepth":2,"auto_wire":false}"#,
    )
    .map_err(|why| why.to_string())?;
    let mut prefs = EditorPreferences::read(&file.0);
    let original = prefs.schematic_options();
    assert_eq!(
        (original.autosave_minutes, original.autosave_history),
        (0, 2)
    );
    for (autosave_minutes, autosave_history) in [(1441, 3), (0, 0), (10, 101)] {
        assert!(
            prefs
                .set_schematic_options(SchematicEditorOptions {
                    autosave_minutes,
                    autosave_history,
                    renumber_on_paste: false,
                    ..original.clone()
                })
                .is_err()
        );
        assert_eq!(prefs.schematic_options(), original);
        assert_eq!(
            EditorPreferences::read(&file.0).schematic_options(),
            original
        );
    }
    for (autosave_minutes, autosave_history) in [(1440, 100), (1, 1)] {
        let changed = SchematicEditorOptions {
            autosave_minutes,
            autosave_history,
            ..original.clone()
        };
        prefs.set_schematic_options(changed.clone())?;
        assert_eq!(
            EditorPreferences::read(&file.0).schematic_options(),
            changed
        );
    }
    std::fs::write(
        &file.0,
        r#"{"autosave_minutes":-1,"autosave_history":0,"auto_wire":false}"#,
    )
    .map_err(|why| why.to_string())?;
    let repaired = EditorSettings::read(&file.0);
    assert_eq!(
        (repaired.autosave_minutes, repaired.autosave_history),
        (5, 5)
    );
    assert!(!repaired.auto_wire);
    Ok(())
}

#[test]
fn schematic_options_transport_names_save_picture_as_gif_in_camel_case() -> Result<(), String> {
    let options = SchematicEditorOptions {
        ac_base_function: AcBaseFunction::Sine,
        renumber_on_paste: false,
        autosave_minutes: 15,
        autosave_history: 7,
        save_picture_as_gif: true,
        mouse_wheel_zooming: Some(false),
        measurement_unit: Some(MeasurementUnit::Inch),
        resume_workspace: Some(true),
        compress_tsc: Some(false),
        bom_headings: None,
        color_schemes: None,
    };
    let value = serde_json::to_value(&options).map_err(|why| why.to_string())?;
    assert_eq!(
        value,
        serde_json::json!({
            "acBaseFunction": "sine",
            "renumberOnPaste": false,
            "autosaveMinutes": 15,
            "autosaveHistory": 7,
            "savePictureAsGif": true,
            "mouseWheelZooming": false,
            "measurementUnit": "inch",
            "resumeWorkspace": true,
            "compressTsc": false,
        })
    );
    assert_eq!(
        serde_json::from_value::<SchematicEditorOptions>(value).map_err(|why| why.to_string())?,
        options
    );
    for rejected in [
        serde_json::json!({"acBaseFunction": "sine", "renumberOnPaste": false}),
        serde_json::json!({
            "acBaseFunction": "sine",
            "renumberOnPaste": false,
            "save_picture_as_gif": true,
        }),
        serde_json::json!({
            "acBaseFunction": "sine",
            "renumberOnPaste": false,
            "savePictureAsGif": "yes",
        }),
    ] {
        assert!(serde_json::from_value::<SchematicEditorOptions>(rejected).is_err());
    }
    Ok(())
}

#[test]
fn netlist_warning_visibility_defaults_visible_and_round_trips_without_other_changes() {
    let file = SettingsFile::new().unwrap();
    // Older settings files have no Netlist Editor display field.
    std::fs::write(&file.0, r#"{"language":"German","auto_wire":false}"#).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    assert!(preferences.netlist_warnings_visible());
    let initial = preferences.settings.clone();
    for visible in [false, true, false] {
        preferences.set_netlist_warnings_visible(visible);
        let mut expected = initial.clone();
        expected.netlist_warnings_visible = visible;
        assert_eq!(preferences.settings, expected);
        assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    }
}

#[test]
fn netlist_warning_visibility_retains_the_live_value_if_storage_is_unavailable() {
    let file = SettingsFile::new().unwrap();
    std::fs::write(&file.0, "not a directory").unwrap();
    let mut preferences = EditorPreferences::read(&file.0.join("settings.json"));
    let mut expected = preferences.settings.clone();
    preferences.set_netlist_warnings_visible(false);
    expected.netlist_warnings_visible = false;
    assert!(!preferences.netlist_warnings_visible());
    assert_eq!(preferences.settings, expected);
    assert_eq!(std::fs::read_to_string(&file.0).unwrap(), "not a directory");
}

#[test]
fn pcb_library_choices_select_explicitly_and_preserve_all_other_settings() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        language: "French".into(),
        page_layout: true,
        auto_wire: false,
        ..EditorSettings::default()
    };
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    assert_eq!(preferences.pcb_library(), "ALTIUM");
    for (command, library) in tiara_core::editor_settings::PCB_LIBRARIES {
        for _ in 0..2 {
            assert_eq!(preferences.select_pcb_library(command).unwrap(), library);
            let mut expected = initial.clone();
            expected.pcb_library = library.into();
            assert_eq!(preferences.settings, expected);
            assert_eq!(EditorPreferences::read(&file.0).settings, expected);
        }
    }
}

#[test]
fn faults_switch_defaults_off_and_round_trips_without_changing_other_preferences() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        language: "German".into(),
        auto_wire: false,
        stress_analysis: true,
        power_dissipation: true,
        mcu_debugger: true,
        hdl_debugger: true,
        fast_analytic: true,
        ..EditorSettings::default()
    };
    assert!(!EditorPreferences::read(&file.0).analysis_switch(AnalysisSwitch::Faults));
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    for enabled in [true, false, true] {
        assert_eq!(
            preferences.toggle_analysis_switch(AnalysisSwitch::Faults),
            enabled
        );
        let mut expected = initial.clone();
        expected.faults_enabled = enabled;
        assert_eq!(preferences.settings, expected);
        assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    }
    assert_eq!(AnalysisSwitch::Faults.command(), "ErrorInsertion1");
    assert_eq!(
        preferences.settings.is_checked("ErrorInsertion1"),
        Some(true)
    );
}

#[test]
fn faults_switch_keeps_the_live_choice_when_storage_fails() {
    let file = SettingsFile::new().unwrap();
    std::fs::write(&file.0, "blocking file").unwrap();
    let mut preferences = EditorPreferences::read(&file.0.join("settings.json"));
    assert!(preferences.toggle_analysis_switch(AnalysisSwitch::Faults));
    assert!(preferences.analysis_switch(AnalysisSwitch::Faults));
    assert!(!preferences.toggle_analysis_switch(AnalysisSwitch::Faults));
    assert_eq!(std::fs::read_to_string(&file.0).unwrap(), "blocking file");
}

#[test]
fn analysis_switch_transport_accepts_only_migrated_preferences() {
    assert!(matches!(
        serde_json::from_value::<AnalysisSwitch>(serde_json::json!("fastAnalytic")).unwrap(),
        AnalysisSwitch::FastAnalytic
    ));
    assert!(matches!(
        serde_json::from_value::<AnalysisSwitch>(serde_json::json!("hdlDebugger")).unwrap(),
        AnalysisSwitch::HdlDebugger
    ));
    assert!(matches!(
        serde_json::from_value::<AnalysisSwitch>(serde_json::json!("mcuDebugger")).unwrap(),
        AnalysisSwitch::McuDebugger
    ));
    assert!(matches!(
        serde_json::from_value::<AnalysisSwitch>(serde_json::json!("powerDissipation")).unwrap(),
        AnalysisSwitch::PowerDissipation
    ));
    assert!(matches!(
        serde_json::from_value::<AnalysisSwitch>(serde_json::json!("faults")).unwrap(),
        AnalysisSwitch::Faults
    ));
    assert!(matches!(
        serde_json::from_value::<AnalysisSwitch>(serde_json::json!("stress")).unwrap(),
        AnalysisSwitch::Stress
    ));
    for value in [
        "mnGrid",
        "ErrorInsertion1",
        "StressReportEnabled",
        "unknown",
        "",
        "power",
    ] {
        assert!(serde_json::from_value::<AnalysisSwitch>(serde_json::json!(value)).is_err());
    }
    assert!(
        serde_json::from_value::<AnalysisSwitch>(serde_json::json!({"command":"faults"})).is_err()
    );
}

#[test]
fn stress_switch_defaults_off_and_preserves_the_other_settings_on_success_or_write_failure() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        faults_enabled: true,
        power_dissipation: true,
        language: "French".into(),
        page_layout: true,
        ..EditorSettings::default()
    };
    assert!(!EditorPreferences::read(&file.0).analysis_switch(AnalysisSwitch::Stress));
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    for enabled in [true, false, true] {
        assert_eq!(
            preferences.toggle_analysis_switch(AnalysisSwitch::Stress),
            enabled
        );
        let mut expected = initial.clone();
        expected.stress_analysis = enabled;
        assert_eq!(preferences.settings, expected);
        assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    }
    assert_eq!(AnalysisSwitch::Stress.command(), "StressReportEnabled");
    assert_eq!(
        preferences.settings.is_checked("StressReportEnabled"),
        Some(true)
    );
    let bytes = std::fs::read(&file.0).unwrap();
    let mut blocked = EditorPreferences::read(&file.0.join("blocked.json"));
    assert!(blocked.toggle_analysis_switch(AnalysisSwitch::Stress));
    assert!(blocked.analysis_switch(AnalysisSwitch::Stress));
    assert!(!blocked.toggle_analysis_switch(AnalysisSwitch::Stress));
    assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
}

#[test]
fn power_dissipation_switch_preserves_other_preferences_and_keeps_live_state_on_write_failure() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        faults_enabled: true,
        stress_analysis: true,
        mcu_debugger: true,
        hdl_debugger: true,
        language: "German".into(),
        ..EditorSettings::default()
    };
    assert!(!EditorPreferences::read(&file.0).analysis_switch(AnalysisSwitch::PowerDissipation));
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    for enabled in [true, false, true] {
        assert_eq!(
            preferences.toggle_analysis_switch(AnalysisSwitch::PowerDissipation),
            enabled
        );
        let mut expected = initial.clone();
        expected.power_dissipation = enabled;
        assert_eq!(preferences.settings, expected);
        assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    }
    assert_eq!(
        AnalysisSwitch::PowerDissipation.command(),
        "PowerDissipationCalculation"
    );
    assert_eq!(
        preferences
            .settings
            .is_checked("PowerDissipationCalculation"),
        Some(true)
    );
    let bytes = std::fs::read(&file.0).unwrap();
    let mut blocked = EditorPreferences::read(&file.0.join("blocked.json"));
    assert!(blocked.toggle_analysis_switch(AnalysisSwitch::PowerDissipation));
    assert!(blocked.analysis_switch(AnalysisSwitch::PowerDissipation));
    assert!(!blocked.toggle_analysis_switch(AnalysisSwitch::PowerDissipation));
    assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
}

#[test]
fn mcu_debugger_switch_is_independent_and_retains_live_changes_if_storage_fails() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        faults_enabled: true,
        stress_analysis: true,
        power_dissipation: true,
        hdl_debugger: true,
        fast_analytic: true,
        language: "German".into(),
        ..EditorSettings::default()
    };
    assert!(!EditorPreferences::read(&file.0).analysis_switch(AnalysisSwitch::McuDebugger));
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    for enabled in [true, false, true] {
        assert_eq!(
            preferences.toggle_analysis_switch(AnalysisSwitch::McuDebugger),
            enabled
        );
        let mut expected = initial.clone();
        expected.mcu_debugger = enabled;
        assert_eq!(preferences.settings, expected);
        assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    }
    assert_eq!(
        AnalysisSwitch::McuDebugger.command(),
        "EnableMCUCodedebugger"
    );
    assert_eq!(
        preferences.settings.is_checked("EnableMCUCodedebugger"),
        Some(true)
    );
    let bytes = std::fs::read(&file.0).unwrap();
    let mut blocked = EditorPreferences::read(&file.0.join("blocked.json"));
    assert!(blocked.toggle_analysis_switch(AnalysisSwitch::McuDebugger));
    assert!(blocked.analysis_switch(AnalysisSwitch::McuDebugger));
    assert!(!blocked.toggle_analysis_switch(AnalysisSwitch::McuDebugger));
    assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
}

#[test]
fn hdl_debugger_switch_is_independent_and_retains_live_changes_if_storage_fails() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        faults_enabled: true,
        stress_analysis: true,
        power_dissipation: true,
        mcu_debugger: true,
        fast_analytic: true,
        language: "French".into(),
        ..EditorSettings::default()
    };
    assert!(!EditorPreferences::read(&file.0).analysis_switch(AnalysisSwitch::HdlDebugger));
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    for enabled in [true, false, true] {
        assert_eq!(
            preferences.toggle_analysis_switch(AnalysisSwitch::HdlDebugger),
            enabled
        );
        let mut expected = initial.clone();
        expected.hdl_debugger = enabled;
        assert_eq!(preferences.settings, expected);
        assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    }
    assert_eq!(AnalysisSwitch::HdlDebugger.command(), "EnableHDLDebugger");
    assert_eq!(
        preferences.settings.is_checked("EnableHDLDebugger"),
        Some(true)
    );
    let bytes = std::fs::read(&file.0).unwrap();
    let mut blocked = EditorPreferences::read(&file.0.join("blocked.json"));
    assert!(blocked.toggle_analysis_switch(AnalysisSwitch::HdlDebugger));
    assert!(blocked.analysis_switch(AnalysisSwitch::HdlDebugger));
    assert!(!blocked.toggle_analysis_switch(AnalysisSwitch::HdlDebugger));
    assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
}

#[test]
fn fast_analytic_switch_is_independent_and_retains_live_changes_if_storage_fails() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        faults_enabled: true,
        stress_analysis: true,
        power_dissipation: true,
        mcu_debugger: true,
        hdl_debugger: true,
        language: "French".into(),
        ..EditorSettings::default()
    };
    assert!(!EditorPreferences::read(&file.0).analysis_switch(AnalysisSwitch::FastAnalytic));
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    for enabled in [true, false, true] {
        assert_eq!(
            preferences.toggle_analysis_switch(AnalysisSwitch::FastAnalytic),
            enabled
        );
        let mut expected = initial.clone();
        expected.fast_analytic = enabled;
        assert_eq!(preferences.settings, expected);
        assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    }
    assert_eq!(
        AnalysisSwitch::FastAnalytic.command(),
        "mnFastAnalyticSimulation"
    );
    assert_eq!(
        preferences.settings.is_checked("mnFastAnalyticSimulation"),
        Some(true)
    );
    let bytes = std::fs::read(&file.0).unwrap();
    let mut blocked = EditorPreferences::read(&file.0.join("blocked.json"));
    assert!(blocked.toggle_analysis_switch(AnalysisSwitch::FastAnalytic));
    assert!(blocked.analysis_switch(AnalysisSwitch::FastAnalytic));
    assert!(!blocked.toggle_analysis_switch(AnalysisSwitch::FastAnalytic));
    assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
}

#[test]
fn invalid_pcb_library_commands_preserve_unknown_stored_values_and_disk_bytes() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        pcb_library: "legacy library".into(),
        ..EditorSettings::default()
    };
    initial.write(&file.0).unwrap();
    let bytes = std::fs::read(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    assert_eq!(preferences.pcb_library(), "legacy library");
    for command in ["mnGrid", "mnNative", "TINA", "unknown", ""] {
        assert!(preferences.select_pcb_library(command).is_err());
        assert_eq!(preferences.settings, initial);
        assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
    }
    assert_eq!(preferences.select_pcb_library("TINAPCB1").unwrap(), "TINA");
}

#[test]
fn failed_pcb_library_storage_keeps_live_selection_without_modifying_parent_file() {
    let file = SettingsFile::new().unwrap();
    std::fs::write(&file.0, "owned blocking file").unwrap();
    let mut preferences = EditorPreferences::read(&file.0.join("blocked.json"));
    assert_eq!(preferences.pcb_library(), "ALTIUM");
    assert_eq!(preferences.select_pcb_library("TINAPCB1").unwrap(), "TINA");
    assert_eq!(preferences.pcb_library(), "TINA");
    assert_eq!(
        std::fs::read_to_string(&file.0).unwrap(),
        "owned blocking file"
    );
}

#[test]
fn wire_ids_toggle_persists_and_preserves_all_other_settings() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        language: "French".into(),
        page_layout: true,
        auto_wire: false,
        ..EditorSettings::default()
    };
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    assert!(!preferences.wire_ids());
    assert!(preferences.toggle_wire_ids());
    let mut expected = initial.clone();
    expected.wire_ids = true;
    assert_eq!(preferences.settings, expected);
    assert_eq!(EditorPreferences::read(&file.0).settings, expected);
    assert!(!preferences.toggle_wire_ids());
    assert_eq!(EditorPreferences::read(&file.0).settings, initial);
    let mut blocked = EditorPreferences::read(&file.0.join("blocked.json"));
    assert!(blocked.toggle_wire_ids());
    assert!(blocked.wire_ids());
    assert_eq!(EditorPreferences::read(&file.0).settings, initial);
}

#[test]
fn all_language_commands_select_explicitly_and_preserve_other_settings() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        page_layout: true,
        extended_spice_export: true,
        auto_wire: false,
        grid: false,
        ..EditorSettings::default()
    };
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    for (command, language) in tiara_core::editor_settings::LANGUAGES {
        for _ in 0..2 {
            assert_eq!(preferences.select_language(command).unwrap(), language);
            let reopened = EditorPreferences::read(&file.0);
            let mut expected = initial.clone();
            expected.language = language.into();
            assert_eq!(preferences.settings, expected);
            assert_eq!(reopened.settings, expected);
        }
    }
}

#[test]
fn invalid_language_commands_keep_live_and_persisted_settings_unchanged() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        language: "legacy language".into(),
        ..EditorSettings::default()
    };
    initial.write(&file.0).unwrap();
    let bytes = std::fs::read(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    for command in ["mnGrid", "English", "mnLanguage.unknown", ""] {
        assert!(preferences.select_language(command).is_err());
        assert_eq!(preferences.settings, initial);
        assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
    }
    assert_eq!(preferences.select_language("mnNative").unwrap(), "English");
}

#[test]
fn schematic_view_is_effectively_2d_and_only_persists_the_selected_projection()
-> Result<(), Box<dyn std::error::Error>> {
    let file = SettingsFile::new()?;
    for key in ["Enable3DShapes", "enable_3d_shapes"] {
        let initial = serde_json::json!({key: true, "page_layout": true, "other": 37});
        std::fs::write(&file.0, initial.to_string())?;
        let mut preferences = EditorPreferences::read(&file.0);
        assert_eq!(preferences.settings.is_checked("mn2DView"), Some(true));
        assert_eq!(preferences.settings.is_checked("mn3DView"), Some(false));
        assert!(preferences.select_schematic_view("mnGrid").is_err());
        assert_eq!(std::fs::read_to_string(&file.0)?, initial.to_string());
        preferences.select_schematic_view("mn2DView")?;
        preferences.select_schematic_view("mn2DView")?;
        let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&file.0)?)?;
        assert_eq!(
            saved,
            serde_json::json!({"enable_3d_shapes": false, "page_layout": true, "other": 37})
        );
        assert_eq!(preferences.settings, EditorSettings::read(&file.0));
    }
    Ok(())
}

#[test]
fn schematic_view_never_clobbers_unreadable_or_malformed_settings() -> std::io::Result<()> {
    let file = SettingsFile::new()?;
    let mut preferences = EditorPreferences::read(&file.0);
    for text in ["{", r#"{"Enable3DShapes":"yes"}"#, r#"{"page_layout":3}"#] {
        std::fs::write(&file.0, text)?;
        assert!(preferences.select_schematic_view("mn2DView").is_err());
        assert_eq!(std::fs::read_to_string(&file.0)?, text);
    }
    let mut blocked = EditorPreferences::read(&file.0.join("editor.json"));
    assert!(blocked.select_schematic_view("mn2DView").is_err());
    Ok(())
}

#[test]
fn normal_view_selects_false_explicitly_and_round_trips_without_replacing_other_preferences() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        page_layout: true,
        language: "French".into(),
        extended_spice_export: true,
        grid: false,
        ..EditorSettings::default()
    };
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    assert!(preferences.page_layout());
    assert!(!preferences.select_normal_view());
    assert!(!preferences.select_normal_view());
    let reopened = EditorPreferences::read(&file.0);
    let mut expected = initial;
    assert!(expected.apply("mnNormalView"));
    assert_eq!(expected.is_checked("mnNormalView"), Some(true));
    assert_eq!(expected.is_checked("mnPageLayoutView"), Some(false));
    assert_eq!(reopened.settings, expected);
    assert!(!EditorPreferences::read(&file.0.with_extension("missing")).page_layout());
}

#[test]
fn layout_radio_choices_are_explicit_complementary_and_preserve_page_and_other_preferences() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        language: "German".into(),
        auto_wire: false,
        extended_spice_export: true,
        ..EditorSettings::default()
    };
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    preferences
        .change_page(PageChange::Paper { value: Paper::A3 })
        .unwrap();
    for layout in [true, true, false, false, true] {
        let selected = if layout {
            preferences.select_page_layout_view()
        } else {
            preferences.select_normal_view()
        };
        assert_eq!(selected, layout);
        assert_eq!(
            preferences.settings.is_checked("mnPageLayoutView"),
            Some(layout)
        );
        assert_eq!(
            preferences.settings.is_checked("mnNormalView"),
            Some(!layout)
        );
        let reopened = EditorPreferences::read(&file.0);
        assert_eq!(reopened.page_layout(), layout);
        assert_eq!(reopened.settings.language, initial.language);
        assert_eq!(reopened.auto_wire(), initial.auto_wire);
        assert_eq!(
            reopened.extended_spice_export(),
            initial.extended_spice_export
        );
        assert_eq!(reopened.page().setup.paper, Paper::A3);
    }
}

#[test]
fn selecting_page_layout_keeps_live_true_state_if_the_settings_write_fails() {
    let file = SettingsFile::new().unwrap();
    EditorSettings::default().write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    preferences.path = file.0.join("blocked.json");
    assert!(preferences.select_page_layout_view());
    assert!(preferences.select_page_layout_view());
    assert!(preferences.page_layout());
    assert!(!EditorPreferences::read(&file.0).page_layout());
}

#[test]
fn page_layout_survives_page_and_auto_wire_changes_and_live_selection_survives_a_write_error() {
    let file = SettingsFile::new().unwrap();
    let initial = EditorSettings {
        page_layout: true,
        ..EditorSettings::default()
    };
    initial.write(&file.0).unwrap();
    let mut preferences = EditorPreferences::read(&file.0);
    preferences.toggle_auto_wire();
    preferences
        .change_page(PageChange::Paper { value: Paper::A3 })
        .unwrap();
    assert!(EditorPreferences::read(&file.0).page_layout());
    let retained = preferences.settings.clone();
    preferences.path = file.0.join("blocked.json");
    assert!(!preferences.select_normal_view());
    assert!(!preferences.page_layout());
    assert_eq!(EditorPreferences::read(&file.0).settings, retained);
    assert_eq!(preferences.page().setup.paper, Paper::A3);
    assert!(!preferences.auto_wire());
}

#[test]
fn extended_export_setting_survives_auto_wire_and_page_changes() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|error| error.to_string())?;
    let mut preferences = EditorPreferences::read(&file.0);
    assert!(!preferences.extended_spice_export());
    std::fs::write(&file.0, r#"{"ExtendedSpiceExport":true}"#)
        .map_err(|error| error.to_string())?;
    preferences = EditorPreferences::read(&file.0);
    assert!(preferences.extended_spice_export());
    preferences.toggle_auto_wire();
    preferences.change_page(PageChange::Paper { value: Paper::A3 })?;
    let reopened = EditorPreferences::read(&file.0);
    assert!(reopened.extended_spice_export());
    assert!(!reopened.auto_wire());
    assert_eq!(reopened.page().setup.paper, Paper::A3);
    Ok(())
}

#[test]
fn schematic_lock_persists_independently_and_rejects_failed_writes() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|error| error.to_string())?;
    let mut preferences = EditorPreferences::read(&file.0);
    assert!(preferences.schematic_locked());
    assert!(!preferences.toggle_auto_wire());
    assert!(!preferences.toggle_schematic_lock()?);
    let mut reopened = EditorPreferences::read(&file.0);
    assert!(!reopened.schematic_locked());
    assert!(!reopened.auto_wire());
    assert!(reopened.toggle_schematic_lock()?);
    assert!(EditorPreferences::read(&file.0).schematic_locked());
    let mut blocked = EditorPreferences::read(&file.0.join("blocked.json"));
    assert!(
        blocked
            .toggle_schematic_lock()
            .is_err_and(|why| why.contains("schematic editor lock"))
    );
    assert!(blocked.schematic_locked());
    Ok(())
}

#[test]
fn auto_wire_starts_on_and_toggling_persists_without_changing_other_preferences()
-> Result<(), String> {
    let file = SettingsFile::new().map_err(|error| error.to_string())?;
    let mut initial = EditorSettings::default();
    initial.apply("mnGrid");
    initial.page.paper = Paper::A3;
    initial.write(&file.0).map_err(|error| error.to_string())?;
    let mut preferences = EditorPreferences::read(&file.0);
    assert!(preferences.auto_wire());
    assert!(!preferences.toggle_auto_wire());
    let reopened = EditorPreferences::read(&file.0);
    assert!(!reopened.auto_wire());
    assert!(!reopened.settings.grid);
    assert_eq!(reopened.page().setup.paper, Paper::A3);
    assert!(preferences.toggle_auto_wire());
    assert!(EditorPreferences::read(&file.0).auto_wire());
    // Best-effort persistence must keep the live switch if storage fails.
    let mut blocked = EditorPreferences::read(&file.0.join("blocked.json"));
    assert!(!blocked.toggle_auto_wire());
    assert!(!blocked.auto_wire());
    Ok(())
}

#[test]
fn every_paper_and_orientation_uses_physical_dimensions_and_point_units() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|error| error.to_string())?;
    let mut preferences = EditorPreferences::read(&file.0);
    assert_eq!(preferences.page().papers.len(), 6);
    assert_eq!(
        preferences.page().orientations,
        [Orientation::Portrait, Orientation::Landscape]
    );
    for (paper, short, long) in [
        (Paper::A4, 210.0, 297.0),
        (Paper::A3, 297.0, 420.0),
        (Paper::A5, 148.0, 210.0),
        (Paper::Letter, 215.9, 279.4),
        (Paper::Legal, 215.9, 355.6),
        (Paper::Tabloid, 279.4, 431.8),
    ] {
        preferences.change_page(PageChange::Paper { value: paper })?;
        for (orientation, width, height) in [
            (Orientation::Portrait, short, long),
            (Orientation::Landscape, long, short),
        ] {
            let page = preferences.change_page(PageChange::Orientation { value: orientation })?;
            assert_eq!((page.width_mm, page.height_mm), (width, height));
            assert!((page.width_units - width * 72.0 / 25.4).abs() < 0.0002);
            assert!((page.height_units - height * 72.0 / 25.4).abs() < 0.0002);
            assert_eq!(
                (page.printable_width_mm, page.printable_height_mm),
                (width - 20.0, height - 20.0)
            );
        }
    }
    Ok(())
}

#[test]
fn live_changes_round_trip_without_replacing_other_editor_preferences() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|error| error.to_string())?;
    let mut initial = EditorSettings::default();
    initial.apply("mnGrid");
    initial.apply("mnLanguage.fr");
    initial.write(&file.0).map_err(|error| error.to_string())?;
    let mut preferences = EditorPreferences::read(&file.0);
    preferences.change_page(PageChange::Paper { value: Paper::A3 })?;
    preferences.change_page(PageChange::Orientation {
        value: Orientation::Landscape,
    })?;
    for (edge, value) in [
        (MarginEdge::Left, "12.5"),
        (MarginEdge::Top, " 8.25 "),
        (MarginEdge::Right, "17"),
        (MarginEdge::Bottom, "-4"),
    ] {
        preferences.change_page(PageChange::Margin {
            unit: MeasurementUnit::Millimetre,
            edge,
            value: value.into(),
        })?;
    }
    let loaded = EditorPreferences::read(&file.0);
    let page = loaded.page();
    assert_eq!(page.setup, preferences.page().setup);
    assert_eq!(
        (page.printable_width_mm, page.printable_height_mm),
        (420.0 - 12.5 - 17.0, 297.0 - 8.25)
    );
    assert!(!loaded.settings.grid);
    assert_eq!(loaded.settings.language, "French");
    assert_eq!(loaded.settings.labels, initial.labels);
    assert_eq!(loaded.settings.auto_wire, initial.auto_wire);
    Ok(())
}

#[test]
fn schematic_options_convert_margins_once_and_keep_paper_geometry() -> Result<(), String> {
    let file = SettingsFile::new().map_err(|why| why.to_string())?;
    let mut prefs = EditorPreferences::read(&file.0);
    let margin = |value: &str, unit| PageChange::Margin {
        edge: MarginEdge::Left,
        value: value.to_owned(),
        unit,
    };
    let metric = prefs.change_page(margin("12.7", MeasurementUnit::Millimetre))?;
    prefs.set_schematic_options(SchematicEditorOptions {
        measurement_unit: Some(MeasurementUnit::Inch),
        ..prefs.schematic_options()
    })?;
    let mut prefs = EditorPreferences::read(&file.0);
    assert_eq!(
        prefs.schematic_options().measurement_unit,
        Some(MeasurementUnit::Inch)
    );
    assert_eq!(prefs.page().setup, metric.setup);
    assert_eq!(
        prefs
            .change_page(margin("0.5", MeasurementUnit::Inch))?
            .setup,
        metric.setup
    );
    assert!(
        prefs
            .change_page(margin("2e38", MeasurementUnit::Inch))
            .is_err()
    );
    assert_eq!(prefs.page().setup, metric.setup);
    let legacy: PageChange = serde_json::from_value(serde_json::json!({
        "type":"margin", "edge":"left", "value":"12.7"
    }))
    .map_err(|why| why.to_string())?;
    assert_eq!(prefs.change_page(legacy)?.setup, metric.setup);
    prefs.set_schematic_options(SchematicEditorOptions {
        measurement_unit: None,
        renumber_on_paste: false,
        ..prefs.schematic_options()
    })?;
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file.0).map_err(|why| why.to_string())?)
            .map_err(|why| why.to_string())?;
    assert_eq!(saved["DefUnit"], "inch");
    let mut invalid =
        serde_json::to_value(prefs.schematic_options()).map_err(|why| why.to_string())?;
    invalid["measurementUnit"] = "yards".into();
    assert!(serde_json::from_value::<SchematicEditorOptions>(invalid).is_err());
    let damaged: EditorSettings =
        serde_json::from_str(r#"{"DefUnit":"yards","language":"French"}"#)
            .map_err(|why| why.to_string())?;
    assert_eq!(damaged.measurement_unit, MeasurementUnit::Millimetre);
    assert_eq!(damaged.language, "French");
    Ok(())
}

#[test]
fn invalid_margins_leave_previous_settings_and_disk_unchanged_and_oversized_margins_allow_zero_area()
-> Result<(), String> {
    let file = SettingsFile::new().map_err(|error| error.to_string())?;
    let mut preferences = EditorPreferences::read(&file.0);
    preferences.change_page(PageChange::Margin {
        unit: MeasurementUnit::Millimetre,
        edge: MarginEdge::Left,
        value: "11.5".into(),
    })?;
    let previous = preferences.settings.clone();
    let bytes = std::fs::read(&file.0).map_err(|error| error.to_string())?;
    for value in ["", " ", "not a margin", "NaN", "inf", "-inf", "1e1000"] {
        assert!(
            preferences
                .change_page(PageChange::Margin {
                    unit: MeasurementUnit::Millimetre,
                    edge: MarginEdge::Left,
                    value: value.into()
                })
                .is_err()
        );
        assert_eq!(preferences.settings, previous);
        assert_eq!(
            std::fs::read(&file.0).map_err(|error| error.to_string())?,
            bytes
        );
    }
    let page = preferences.change_page(PageChange::Margin {
        unit: MeasurementUnit::Millimetre,
        edge: MarginEdge::Right,
        value: "300".into(),
    })?;
    assert!(page.printable_width_mm.abs() < 1e-6);
    assert!((page.setup.margins.right - 300.0).abs() < 1e-6);
    assert!(
        serde_json::from_value::<PageChange>(serde_json::json!({"type":"paper", "value":"A0"}))
            .is_err()
    );
    assert!(
        serde_json::from_value::<PageChange>(
            serde_json::json!({"type":"margin", "edge":"unknown", "value":"5"})
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn absent_or_corrupt_storage_uses_defaults_and_failed_writes_keep_live_settings()
-> Result<(), String> {
    let file = SettingsFile::new().map_err(|error| error.to_string())?;
    assert_eq!(
        EditorPreferences::read(&file.0).page().setup,
        PageSetup::default()
    );
    std::fs::write(&file.0, "not settings").map_err(|error| error.to_string())?;
    assert_eq!(
        EditorPreferences::read(&file.0).page().setup,
        PageSetup::default()
    );
    let mut preferences = EditorPreferences::read(&file.0.join("settings.json"));
    let page = preferences.change_page(PageChange::Paper {
        value: Paper::Legal,
    })?;
    assert_eq!(page.setup.paper, Paper::Legal);
    assert_eq!(preferences.page().setup.paper, Paper::Legal);
    assert_eq!(
        std::fs::read_to_string(&file.0).map_err(|error| error.to_string())?,
        "not settings"
    );
    std::fs::write(
        &file.0,
        r#"{"page":{"margins":{"left":-1,"right":5,"top":0,"bottom":10}}}"#,
    )
    .map_err(|error| error.to_string())?;
    let page = EditorPreferences::read(&file.0).page();
    assert!(page.setup.margins.left.abs() < 1e-6);
    assert!((page.printable_width_mm - 205.0).abs() < 1e-6);
    Ok(())
}
