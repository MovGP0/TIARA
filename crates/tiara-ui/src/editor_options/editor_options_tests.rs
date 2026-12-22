use super::*;
use crate::editor_color_scheme::{COLOR_SCHEME_SECTION, ColorSchemeSettingKey};

const SETTINGS_FOLDER: &str = r"C:\ProgramData\TINA";

fn values() -> UnrecoveredSettingValues {
    UnrecoveredSettingValues {
        usa_symbol_set: "usa".to_owned(),
        european_symbol_set: "european".to_owned(),
        millimeter_unit: "mm".to_owned(),
    }
}

fn names(prefix: &str) -> [String; PARAMETER_NAME_COUNT] {
    [
        format!("{prefix}1"),
        format!("{prefix}2"),
        format!("{prefix}3"),
        format!("{prefix}4"),
    ]
}

fn settings() -> EditorSettings {
    EditorSettings {
        european_symbol_set: true,
        enable_3d_shapes: true,
        measurement_unit_code: MILLIMETER_UNIT_CODE,
        ac_base_function: 1,
        parameter_names: names("old"),
        color_scheme: "{OLD}".to_owned(),
        autoshape_color_set: 2,
        mouse_wheel_zooming: 1,
        compressed_tsc: true,
        save_picture_as_gif: true,
        append_value_to_label: true,
        append_unit_to_label: false,
        hide_labels: true,
        autosave_interval_milliseconds: 5 * AUTOSAVE_MILLISECONDS_PER_MINUTE,
        autosave_history_depth: 7,
        start_as_new: true,
        renumber_on_paste: true,
        save_reference_only: false,
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct ObjectHost {
    released: usize,
    created: Vec<PathBuf>,
    help_contexts: Vec<u32>,
    editor_reloads: Vec<String>,
    autoshape_reloads: usize,
}

impl EditorSettingsObjectHost for ObjectHost {
    fn release_settings_object(&mut self) {
        self.released += 1;
    }

    fn create_settings_object(&mut self, path: &Path) {
        self.created.push(path.to_path_buf());
    }

    fn set_help_context(&mut self, context: u32) {
        self.help_contexts.push(context);
    }

    fn reload_editor_color_schemes(&mut self, selected: &str) {
        self.editor_reloads.push(selected.to_owned());
    }

    fn reload_autoshape_color_schemes(&mut self) {
        self.autoshape_reloads += 1;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Write {
    Release,
    Create(PathBuf),
    Text(String, String),
    Flag(String, bool),
    Number(String, i32),
    ReloadColors(String),
}

#[derive(Debug, Default)]
struct WriteHost {
    writes: Vec<Write>,
}

impl WriteHost {
    fn keys(&self) -> Vec<String> {
        self.writes
            .iter()
            .filter_map(|write| match write {
                Write::Text(key, _) | Write::Flag(key, _) | Write::Number(key, _) => {
                    Some(key.clone())
                }
                _ => None,
            })
            .collect()
    }
}

impl EditorSettingsWriteHost for WriteHost {
    fn release_settings_object(&mut self) {
        self.writes.push(Write::Release);
    }

    fn create_settings_object(&mut self, path: &Path) {
        self.writes.push(Write::Create(path.to_path_buf()));
    }

    fn write_string(&mut self, section: &str, key: &str, value: &str) {
        assert_eq!(section, SETTINGS_SECTION);
        self.writes
            .push(Write::Text(key.to_owned(), value.to_owned()));
    }

    fn write_bool(&mut self, section: &str, key: &str, value: bool) {
        assert_eq!(section, SETTINGS_SECTION);
        self.writes.push(Write::Flag(key.to_owned(), value));
    }

    fn write_integer(&mut self, section: &str, key: &str, value: i32) {
        assert_eq!(section, SETTINGS_SECTION);
        self.writes.push(Write::Number(key.to_owned(), value));
    }

    fn reload_active_color_tables(&mut self, scheme: &str) {
        self.writes.push(Write::ReloadColors(scheme.to_owned()));
    }
}

#[test]
fn the_constructor_only_retains_the_calling_schematic_editor() {
    let dialog = create_editor_options(SchematicEditorHandle(9));

    assert_eq!(dialog.editor(), SchematicEditorHandle(9));
    assert!(dialog.controls().is_none());
}

#[test]
fn create_seeds_every_control_and_inverts_the_three_recovered_flags() {
    let mut dialog = create_editor_options(SchematicEditorHandle(1));
    let mut host = ObjectHost::default();
    let settings = settings();

    let controls = dialog
        .create_controls(&settings, Path::new(SETTINGS_FOLDER), &mut host)
        .clone();

    assert!(!controls.usa_symbol_set_checked);
    assert_eq!(controls.measurement_unit_index, 1);
    assert_eq!(controls.ac_base_function_index, 1);
    assert_eq!(controls.parameter_names, names("old"));
    assert_eq!(controls.autosave_minutes, 5);
    assert!(!controls.show_labels);
    assert!(!controls.continue_where_left_off);
    assert_eq!(
        host.created,
        [Path::new(SETTINGS_FOLDER).join(SETTINGS_FILE)]
    );
    assert_eq!(host.editor_reloads, ["{OLD}".to_owned()]);
    assert_eq!(host.autoshape_reloads, 1);
    assert_eq!(host.help_contexts, [HELP_CONTEXT]);
}

#[test]
fn create_selects_the_inch_radio_entry_only_for_the_inch_unit_code() {
    let mut dialog = create_editor_options(SchematicEditorHandle(1));
    let mut host = ObjectHost::default();
    let mut settings = settings();
    settings.measurement_unit_code = INCH_UNIT_CODE;

    let controls = dialog.create_controls(&settings, Path::new(SETTINGS_FOLDER), &mut host);

    assert_eq!(controls.measurement_unit_index, 0);
}

#[test]
fn destroy_releases_the_settings_object_and_stages_nothing() {
    let mut dialog = create_editor_options(SchematicEditorHandle(1));
    let mut host = ObjectHost::default();
    let _ = dialog.create_controls(&settings(), Path::new(SETTINGS_FOLDER), &mut host);

    dialog.destroy(&mut host);

    assert_eq!(host.released, 1);
    assert!(dialog.controls().is_none());
}

#[test]
fn commit_writes_the_changed_only_keys_and_inverts_the_recovered_flags() {
    let mut settings = settings();
    let mut host = WriteHost::default();
    let controls = EditorOptionsControls {
        usa_symbol_set_checked: true,
        enable_3d_shapes: false,
        measurement_unit_index: 0,
        ac_base_function_index: 0,
        parameter_names: names("new"),
        editor_color_scheme_text: "Dark".to_owned(),
        editor_color_scheme_identifier: "{NEW}".to_owned(),
        autoshape_color_set_index: 4,
        mouse_wheel_mode_index: 0,
        compressed_tsc: false,
        save_picture_as_gif: false,
        append_value_to_label: false,
        append_unit_to_label: true,
        show_labels: true,
        autosave_minutes: 3,
        autosave_history_depth: 11,
        continue_where_left_off: true,
        renumber_on_paste: false,
        save_reference_only: true,
    };

    let outcome = commit_editor_options(
        &controls,
        &mut settings,
        Path::new(SETTINGS_FOLDER),
        &values(),
        "<",
        &mut host,
    );

    assert_eq!(
        outcome,
        CommitOutcome {
            wrote_symbol_set: true,
            wrote_ac_base_function: true,
            committed_color_scheme: true,
        }
    );
    assert!(!settings.european_symbol_set);
    assert_eq!(settings.measurement_unit_code, INCH_UNIT_CODE);
    assert_eq!(settings.ac_base_function, 0);
    assert_eq!(settings.parameter_names, names("new"));
    assert_eq!(settings.color_scheme, "{NEW}");
    assert!(!settings.hide_labels);
    assert!(!settings.start_as_new);
    assert!(settings.save_reference_only);
    assert_eq!(
        settings.autosave_interval_milliseconds,
        3 * AUTOSAVE_MILLISECONDS_PER_MINUTE
    );
    assert_eq!(settings.autosave_history_depth, 11);

    assert_eq!(host.writes[0], Write::Release);
    assert_eq!(
        host.writes[1],
        Write::Create(Path::new(SETTINGS_FOLDER).join(SETTINGS_FILE))
    );
    assert_eq!(
        host.keys(),
        [
            SYMBOL_SET_KEY,
            ENABLE_3D_SHAPES_KEY,
            MEASUREMENT_UNIT_KEY,
            AC_BASE_FUNCTION_KEY,
            COLOR_SCHEME_KEY,
            AUTOSHAPE_COLOR_SET_KEY,
            MOUSE_WHEEL_ZOOMING_KEY,
            COMPRESSED_TSC_KEY,
            SAVE_PICTURE_AS_GIF_KEY,
        ]
    );
    assert!(
        host.writes
            .contains(&Write::Text(SYMBOL_SET_KEY.to_owned(), "usa".to_owned()))
    );
    assert!(host.writes.contains(&Write::Text(
        MEASUREMENT_UNIT_KEY.to_owned(),
        INCH_UNIT_VALUE.to_owned()
    )));
    assert!(host.writes.contains(&Write::Text(
        AC_BASE_FUNCTION_KEY.to_owned(),
        SINE_AC_BASE_VALUE.to_owned()
    )));
    assert!(
        host.writes
            .contains(&Write::ReloadColors("{NEW}".to_owned()))
    );
}

#[test]
fn commit_skips_the_unchanged_symbol_set_and_ac_base_keys() {
    let mut settings = settings();
    let mut host = WriteHost::default();
    let controls = EditorOptionsControls {
        usa_symbol_set_checked: false,
        ac_base_function_index: 1,
        measurement_unit_index: 1,
        editor_color_scheme_text: "Dark".to_owned(),
        editor_color_scheme_identifier: "{NEW}".to_owned(),
        ..EditorOptionsControls::default()
    };

    let outcome = commit_editor_options(
        &controls,
        &mut settings,
        Path::new(SETTINGS_FOLDER),
        &values(),
        "<",
        &mut host,
    );

    assert!(!outcome.wrote_symbol_set);
    assert!(!outcome.wrote_ac_base_function);
    assert!(!host.keys().contains(&SYMBOL_SET_KEY.to_owned()));
    assert!(!host.keys().contains(&AC_BASE_FUNCTION_KEY.to_owned()));
    assert!(host.writes.contains(&Write::Text(
        MEASUREMENT_UNIT_KEY.to_owned(),
        "mm".to_owned()
    )));
}

#[test]
fn commit_leaves_the_active_scheme_alone_for_a_placeholder_entry() {
    let mut settings = settings();
    let mut host = WriteHost::default();
    let controls = EditorOptionsControls {
        editor_color_scheme_text: "<none>".to_owned(),
        editor_color_scheme_identifier: "{IGNORED}".to_owned(),
        ..EditorOptionsControls::default()
    };

    let outcome = commit_editor_options(
        &controls,
        &mut settings,
        Path::new(SETTINGS_FOLDER),
        &values(),
        "<",
        &mut host,
    );

    assert!(!outcome.committed_color_scheme);
    assert_eq!(settings.color_scheme, "{OLD}");
    assert!(!host.keys().contains(&COLOR_SCHEME_KEY.to_owned()));
    assert!(
        !host
            .writes
            .iter()
            .any(|write| matches!(write, Write::ReloadColors(_)))
    );
}

#[derive(Debug, Default)]
struct SchemeHost {
    uuids: Vec<String>,
    values: Vec<(String, ColorSchemeSettingKey, String)>,
}

impl SchemeHost {
    fn value(&self, key: &ColorSchemeSettingKey) -> Option<&str> {
        self.values
            .iter()
            .find(|(_, stored, _)| stored == key)
            .map(|(_, _, value)| value.as_str())
    }
}

impl crate::editor_color_scheme::ColorSchemeSettings for SchemeHost {
    fn read_scheme_uuid(&mut self, _index: usize) -> String {
        String::new()
    }

    fn record_prefix(&self, index: usize, existing: bool) -> String {
        format!("Set{index}_{existing}")
    }
}

impl ColorSchemeWriteHost for SchemeHost {
    fn format_color(&self, color: u32) -> String {
        format!("#{color:08X}")
    }

    fn write_value(
        &mut self,
        section: &str,
        prefix: &str,
        key: ColorSchemeSettingKey,
        value: String,
    ) {
        assert_eq!(section, COLOR_SCHEME_SECTION);
        self.values.push((prefix.to_owned(), key, value));
    }
}

impl NewSchemeHost for SchemeHost {
    fn create_scheme_uuid(&mut self) -> String {
        let uuid = format!("{{UUID-{}}}", self.uuids.len());
        self.uuids.push(uuid.clone());
        uuid
    }
}

#[test]
fn write_scheme_stores_the_live_palette_under_a_fresh_identifier() {
    let mut host = SchemeHost::default();
    let colors = [0x00FF_0000_u32; SCHEME_COLOR_COUNT];
    let mappings = [ColorMapping {
        source: 0x0000_0001,
        target: 0x0000_0002,
    }; SCHEME_MAPPING_COUNT];

    let uuid = write_live_colors_as_new_scheme(&colors, &mappings, &mut host);

    assert_eq!(uuid, "{UUID-0}");
    assert_eq!(
        host.value(&ColorSchemeSettingKey::Name),
        Some(NEW_SCHEME_NAME)
    );
    assert_eq!(
        host.value(&ColorSchemeSettingKey::Identifier),
        Some(uuid.as_str())
    );
    assert_eq!(
        host.value(&ColorSchemeSettingKey::Mode),
        Some(NEW_SCHEME_MODE.to_string().as_str())
    );
    assert!(
        host.values
            .iter()
            .all(|(prefix, _, _)| prefix == "Set0_false")
    );
    assert_eq!(
        host.values.len(),
        3 + SCHEME_COLOR_COUNT + SCHEME_MAPPING_COUNT
    );
}

#[derive(Debug, Default)]
struct ComboHost {
    records: Vec<(String, String)>,
    writes: Vec<String>,
    created: usize,
    list_lookup: Option<usize>,
}

impl EditorSchemeComboHost for ComboHost {
    fn read_scheme_name(&mut self, index: usize) -> Option<String> {
        self.records.get(index).map(|(name, _)| name.clone())
    }

    fn read_scheme_identifier(&mut self, index: usize) -> String {
        self.records
            .get(index)
            .map_or_else(String::new, |(_, identifier)| identifier.clone())
    }

    fn write_scheme_name(&mut self, index: usize, name: &str) {
        self.writes.push(format!("name[{index}]={name}"));
    }

    fn write_scheme_identifier(&mut self, index: usize, identifier: &str) {
        self.writes.push(format!("id[{index}]={identifier}"));
    }

    fn localize(&mut self, caption_id: u16) -> String {
        format!("caption:{caption_id:#06x}")
    }

    fn create_scheme_identifier(&mut self) -> String {
        self.created += 1;
        format!("{{MADE-{}}}", self.created)
    }

    fn list_index_of(&mut self, _entries: &[EditorSchemeComboEntry], _name: &str) -> Option<usize> {
        self.list_lookup
    }
}

fn record(name: &str, identifier: &str) -> (String, String) {
    (name.to_owned(), identifier.to_owned())
}

#[test]
fn the_loader_repairs_both_legacy_system_records_by_name_or_identifier() {
    let mut host = ComboHost {
        records: vec![
            record(LEGACY_BLACK_BACKGROUND_NAME, ""),
            record("Anything", WHITE_BACKGROUND_IDENTIFIER),
        ],
        ..ComboHost::default()
    };

    let combo = load_editor_scheme_combo("missing", &mut host);

    assert_eq!(
        combo.entries[0],
        EditorSchemeComboEntry {
            name: format!("caption:{BLACK_BACKGROUND_NAME_ID:#06x}"),
            identifier: BLACK_BACKGROUND_IDENTIFIER.to_owned(),
        }
    );
    assert_eq!(
        combo.entries[1],
        EditorSchemeComboEntry {
            name: format!("caption:{WHITE_BACKGROUND_NAME_ID:#06x}"),
            identifier: WHITE_BACKGROUND_IDENTIFIER.to_owned(),
        }
    );
    assert_eq!(
        host.writes,
        [
            format!("name[0]=caption:{BLACK_BACKGROUND_NAME_ID:#06x}"),
            format!("id[0]={BLACK_BACKGROUND_IDENTIFIER}"),
            format!("name[1]=caption:{WHITE_BACKGROUND_NAME_ID:#06x}"),
            format!("id[1]={WHITE_BACKGROUND_IDENTIFIER}"),
        ]
    );
    assert_eq!(host.created, 0);
}

#[test]
fn the_loader_creates_and_stores_a_missing_identifier() {
    let mut host = ComboHost {
        records: vec![record("Custom", "")],
        ..ComboHost::default()
    };

    let combo = load_editor_scheme_combo("Custom", &mut host);

    assert_eq!(combo.entries[0].identifier, "{MADE-1}");
    assert_eq!(host.writes, ["id[0]={MADE-1}".to_owned()]);
    assert_eq!(combo.selected, Some(0));
    assert!(!combo.appended_fallback);
    assert!(combo.enabled);
}

#[test]
fn an_empty_record_set_selects_the_fallback_entry_and_disables_the_combo() {
    let mut host = ComboHost::default();

    let combo = load_editor_scheme_combo("Dark", &mut host);

    assert_eq!(
        combo.entries,
        [EditorSchemeComboEntry {
            name: format!("caption:{FALLBACK_SCHEME_NAME_ID:#06x}"),
            identifier: String::new(),
        }]
    );
    assert_eq!(combo.selected, Some(0));
    assert!(combo.appended_fallback);
    assert!(!combo.enabled);
}

#[test]
fn the_list_lookup_runs_only_after_the_ordered_scan_finds_nothing() {
    let mut scanned = ComboHost {
        records: vec![record("Light", "{A}"), record("Dark", "{B}")],
        list_lookup: Some(0),
        ..ComboHost::default()
    };
    assert_eq!(
        load_editor_scheme_combo("Dark", &mut scanned).selected,
        Some(1)
    );

    let mut listed = ComboHost {
        records: vec![record("Light", "{A}"), record("Dark", "{B}")],
        list_lookup: Some(0),
        ..ComboHost::default()
    };
    let combo = load_editor_scheme_combo("dark", &mut listed);
    assert_eq!(combo.selected, Some(0));
    assert!(!combo.appended_fallback);
}

#[test]
fn a_missing_requested_scheme_appends_the_fallback_without_disabling_the_combo() {
    let mut host = ComboHost {
        records: vec![record("Light", "{A}")],
        ..ComboHost::default()
    };

    let combo = load_editor_scheme_combo("Removed", &mut host);

    assert_eq!(combo.entries.len(), 2);
    assert_eq!(combo.selected, Some(1));
    assert!(combo.appended_fallback);
    assert!(combo.enabled);
}

#[derive(Debug, Default)]
struct AutoshapeHost {
    names: Vec<String>,
}

impl AutoshapeSchemeComboHost for AutoshapeHost {
    fn read_autoshape_name(&mut self, index: usize) -> Option<String> {
        self.names.get(index).cloned()
    }
}

#[test]
fn the_autoshape_loader_stops_at_the_first_missing_record_and_keeps_the_stored_index() {
    let mut host = AutoshapeHost {
        names: vec!["Default".to_owned(), "Mono".to_owned()],
    };

    let (names, active) = load_autoshape_scheme_combo(5, &mut host);

    assert_eq!(names, ["Default".to_owned(), "Mono".to_owned()]);
    assert_eq!(active, 5);
}

#[derive(Debug, Default)]
struct AdvancedHost {
    accepted: Option<String>,
    known: Vec<String>,
    reloads: Vec<String>,
    selected_index: Option<usize>,
}

impl AdvancedSchemesHost for AdvancedHost {
    fn show_editor_schemes(&mut self, initial_selection: &str) -> Option<String> {
        self.reloads.push(format!("seed:{initial_selection}"));
        self.accepted.clone()
    }

    fn reload_editor_color_schemes(&mut self, selected: &str) {
        self.reloads.push(format!("reload:{selected}"));
    }

    fn scheme_index(&self, name: &str) -> Option<usize> {
        self.known.iter().position(|known| known == name)
    }

    fn set_scheme_index(&mut self, index: usize) {
        self.selected_index = Some(index);
    }
}

#[test]
fn the_advanced_launcher_rebuilds_and_selects_only_on_acceptance() {
    let mut host = AdvancedHost {
        accepted: Some("Dark".to_owned()),
        known: vec!["Light".to_owned(), "Dark".to_owned()],
        ..AdvancedHost::default()
    };

    assert_eq!(
        open_advanced_editor_schemes("Light", &mut host),
        Some("Dark".to_owned())
    );
    assert_eq!(host.reloads, ["seed:Light", "reload:Dark"]);
    assert_eq!(host.selected_index, Some(1));
}

#[test]
fn the_advanced_launcher_changes_nothing_on_cancel_or_a_missing_entry() {
    let mut cancelled = AdvancedHost::default();
    assert_eq!(open_advanced_editor_schemes("Light", &mut cancelled), None);
    assert_eq!(cancelled.reloads, ["seed:Light"]);
    assert_eq!(cancelled.selected_index, None);

    let mut missing = AdvancedHost {
        accepted: Some("Removed".to_owned()),
        known: vec!["Light".to_owned()],
        ..AdvancedHost::default()
    };
    assert_eq!(
        open_advanced_editor_schemes("Light", &mut missing),
        Some("Removed".to_owned())
    );
    assert_eq!(missing.selected_index, None);
}
