use super::*;

struct LoadHost {
    colors: [u32; SCHEME_COLOR_COUNT],
    mappings: [ColorMapping; SCHEME_MAPPING_COUNT],
    schemes: Vec<OwnedEditorColorScheme>,
    scheme_reads: Vec<usize>,
}

impl EditorSchemesLoadHost for LoadHost {
    fn live_colors(&self) -> [u32; SCHEME_COLOR_COUNT] {
        self.colors
    }

    fn live_mappings(&self) -> [ColorMapping; SCHEME_MAPPING_COUNT] {
        self.mappings
    }

    fn load_scheme(&mut self, index: usize) -> Option<OwnedEditorColorScheme> {
        self.scheme_reads.push(index);
        self.schemes.get(index).cloned()
    }

    fn named_color_label(&mut self, index: usize) -> String {
        format!("Color {index}")
    }

    fn mapping_label(&mut self, index: usize) -> String {
        format!("Mapping {index}")
    }
}

#[derive(Default)]
struct SelectionHost {
    invalidations: usize,
    previewed: Vec<String>,
}

impl EditorSchemeSelectionHost for SelectionHost {
    fn is_system_scheme(&self, identifier: &str) -> bool {
        matches!(identifier, "system-light" | "system-dark")
    }

    fn invalidate_color_grid(&mut self) {
        self.invalidations += 1;
    }

    fn preview_scheme(&mut self, scheme: &OwnedEditorColorScheme) {
        self.previewed.push(scheme.name.clone());
    }
}

struct PromptHost {
    responses: std::collections::VecDeque<Option<String>>,
    current_values: Vec<String>,
    messages: Vec<String>,
}

impl EditorSchemeNamePromptHost for PromptHost {
    fn prompt_scheme_name(&mut self, title: &str, prompt: &str, current: &str) -> Option<String> {
        assert_eq!(title, SCHEME_NAME_TITLE);
        assert_eq!(prompt, SCHEME_NAME_PROMPT);
        self.current_values.push(current.to_owned());
        self.responses.pop_front().flatten()
    }

    fn show_invalid_scheme_name(&mut self, message: &str) {
        self.messages.push(message.to_owned());
    }
}

struct AddHost {
    response: Option<String>,
    invalidations: usize,
    previews: usize,
}

impl EditorSchemeNamePromptHost for AddHost {
    fn prompt_scheme_name(&mut self, title: &str, prompt: &str, current: &str) -> Option<String> {
        assert_eq!(title, SCHEME_NAME_TITLE);
        assert_eq!(prompt, SCHEME_NAME_PROMPT);
        assert_eq!(current, NEW_SCHEME_NAME);
        self.response.take()
    }

    fn show_invalid_scheme_name(&mut self, _message: &str) {}
}

impl EditorSchemeSelectionHost for AddHost {
    fn is_system_scheme(&self, _identifier: &str) -> bool {
        false
    }

    fn invalidate_color_grid(&mut self) {
        self.invalidations += 1;
    }

    fn preview_scheme(&mut self, _scheme: &OwnedEditorColorScheme) {
        self.previews += 1;
    }
}

impl EditorSchemeCreateHost for AddHost {
    fn create_scheme_uuid(&mut self) -> String {
        "new-id".to_owned()
    }

    fn default_scheme_colors(&self) -> [u32; SCHEME_COLOR_COUNT] {
        [5; SCHEME_COLOR_COUNT]
    }

    fn default_scheme_mappings(&self) -> [ColorMapping; SCHEME_MAPPING_COUNT] {
        [ColorMapping {
            source: 6,
            target: 7,
        }; SCHEME_MAPPING_COUNT]
    }
}

struct CopyHost {
    response: Option<String>,
    prompt_values: Vec<String>,
    invalidations: usize,
    previews: usize,
}

impl EditorSchemeNamePromptHost for CopyHost {
    fn prompt_scheme_name(&mut self, title: &str, prompt: &str, current: &str) -> Option<String> {
        assert_eq!(title, SCHEME_NAME_TITLE);
        assert_eq!(prompt, SCHEME_NAME_PROMPT);
        self.prompt_values.push(current.to_owned());
        self.response.take()
    }

    fn show_invalid_scheme_name(&mut self, _message: &str) {}
}

impl EditorSchemeSelectionHost for CopyHost {
    fn is_system_scheme(&self, _identifier: &str) -> bool {
        false
    }

    fn invalidate_color_grid(&mut self) {
        self.invalidations += 1;
    }

    fn preview_scheme(&mut self, _scheme: &OwnedEditorColorScheme) {
        self.previews += 1;
    }
}

impl EditorSchemeCopyHost for CopyHost {
    fn create_scheme_uuid(&mut self) -> String {
        "copy-id".to_owned()
    }
}

struct DeleteHost {
    protected_uuid: String,
    confirmed: bool,
    protected_messages: Vec<String>,
    confirmations: Vec<String>,
    invalidations: usize,
    previews: Vec<String>,
}

impl EditorSchemeSelectionHost for DeleteHost {
    fn is_system_scheme(&self, identifier: &str) -> bool {
        identifier == self.protected_uuid
    }

    fn invalidate_color_grid(&mut self) {
        self.invalidations += 1;
    }

    fn preview_scheme(&mut self, scheme: &OwnedEditorColorScheme) {
        self.previews.push(scheme.name.clone());
    }
}

impl EditorSchemeDeleteHost for DeleteHost {
    fn show_system_scheme_delete_error(&mut self, message: &str) {
        self.protected_messages.push(message.to_owned());
    }

    fn confirm_scheme_delete(&mut self, message: &str) -> bool {
        self.confirmations.push(message.to_owned());
        self.confirmed
    }
}

struct CustomColorHost {
    result: Option<u32>,
    initial_colors: Vec<u32>,
    invalidations: usize,
    previews: usize,
}

impl EditorSchemeSelectionHost for CustomColorHost {
    fn is_system_scheme(&self, _identifier: &str) -> bool {
        false
    }

    fn invalidate_color_grid(&mut self) {
        self.invalidations += 1;
    }

    fn preview_scheme(&mut self, _scheme: &OwnedEditorColorScheme) {
        self.previews += 1;
    }
}

impl EditorSchemeCustomColorHost for CustomColorHost {
    fn choose_custom_color(&mut self, initial_color: u32) -> Option<u32> {
        self.initial_colors.push(initial_color);
        self.result
    }
}

#[derive(Default)]
struct PreviewHost {
    colors: Option<[u32; SCHEME_COLOR_COUNT]>,
    mappings: Option<[ColorMapping; SCHEME_MAPPING_COUNT]>,
    active_color: Option<u32>,
    refreshes: usize,
}

impl EditorSchemePreviewHost for PreviewHost {
    fn replace_live_colors(&mut self, colors: [u32; SCHEME_COLOR_COUNT]) {
        self.colors = Some(colors);
    }

    fn replace_live_mappings(&mut self, mappings: [ColorMapping; SCHEME_MAPPING_COUNT]) {
        self.mappings = Some(mappings);
    }

    fn apply_active_editor_color(&mut self, color: u32) {
        self.active_color = Some(color);
    }

    fn refresh_active_editor(&mut self) {
        self.refreshes += 1;
    }
}

#[derive(Default)]
struct CloseHost {
    colors: Option<[u32; SCHEME_COLOR_COUNT]>,
    mappings: Option<[ColorMapping; SCHEME_MAPPING_COUNT]>,
    active_color: Option<u32>,
    settings_releases: usize,
}

impl EditorSchemesCloseHost for CloseHost {
    fn replace_live_colors(&mut self, colors: [u32; SCHEME_COLOR_COUNT]) {
        self.colors = Some(colors);
    }

    fn replace_live_mappings(&mut self, mappings: [ColorMapping; SCHEME_MAPPING_COUNT]) {
        self.mappings = Some(mappings);
    }

    fn apply_active_editor_color(&mut self, color: u32) {
        self.active_color = Some(color);
    }

    fn release_settings(&mut self) {
        self.settings_releases += 1;
    }
}

#[derive(Debug)]
struct SettingsHost {
    uuids: Vec<String>,
    reads: Vec<usize>,
    cleared_sections: Vec<String>,
    writes: Vec<(String, String, ColorSchemeSettingKey, String)>,
}

impl ColorSchemeSettings for SettingsHost {
    fn read_scheme_uuid(&mut self, index: usize) -> String {
        self.reads.push(index);
        self.uuids.get(index).cloned().unwrap_or_default()
    }

    fn record_prefix(&self, index: usize, existing: bool) -> String {
        format!("{existing}:{index}/")
    }
}

impl ColorSchemeWriteHost for SettingsHost {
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
        self.writes
            .push((section.to_owned(), prefix.to_owned(), key, value));
    }
}

impl EditorSchemesSaveHost for SettingsHost {
    fn clear_section(&mut self, section: &str) {
        self.cleared_sections.push(section.to_owned());
    }
}

#[test]
fn existing_uuid_returns_its_normalized_record_prefix() {
    let mut settings = SettingsHost {
        uuids: vec!["first".to_owned(), "wanted".to_owned()],
        reads: Vec::new(),
        cleared_sections: Vec::new(),
        writes: Vec::new(),
    };

    assert_eq!(
        resolve_color_scheme_prefix(&mut settings, "wanted"),
        "true:1/"
    );
    assert_eq!(settings.reads, [0, 1]);
}

#[test]
fn absent_uuid_returns_the_first_unused_record_prefix() {
    let mut settings = SettingsHost {
        uuids: vec!["first".to_owned(), "second".to_owned()],
        reads: Vec::new(),
        cleared_sections: Vec::new(),
        writes: Vec::new(),
    };

    assert_eq!(
        resolve_color_scheme_prefix(&mut settings, "missing"),
        "false:2/"
    );
    assert_eq!(settings.reads, [0, 1, 2]);
}

#[test]
fn serializer_writes_metadata_colors_and_mappings_in_order() {
    let colors = std::array::from_fn(|index| u32::try_from(index).unwrap_or_default());
    let mappings = std::array::from_fn(|index| {
        let index = u32::try_from(index).unwrap_or_default();
        ColorMapping {
            source: 100 + index,
            target: 200 + index,
        }
    });
    let mut settings = SettingsHost {
        uuids: vec!["scheme-id".to_owned()],
        reads: Vec::new(),
        cleared_sections: Vec::new(),
        writes: Vec::new(),
    };

    serialize_color_scheme(
        &mut settings,
        EditorColorScheme {
            name: "New scheme",
            uuid: "scheme-id",
            mode: 1,
            colors: &colors,
            mappings: &mappings,
        },
    );

    assert_eq!(settings.writes.len(), 46);
    assert_eq!(
        settings.writes[0],
        (
            COLOR_SCHEME_SECTION.to_owned(),
            "true:0/".to_owned(),
            ColorSchemeSettingKey::Name,
            "New scheme".to_owned(),
        )
    );
    assert_eq!(settings.writes[2].2, ColorSchemeSettingKey::Mode);
    assert_eq!(settings.writes[2].3, "1");
    assert_eq!(
        settings.writes[30],
        (
            COLOR_SCHEME_SECTION.to_owned(),
            "true:0/".to_owned(),
            ColorSchemeSettingKey::Mapping("#00000064".to_owned()),
            "#000000C8".to_owned(),
        )
    );
    assert_eq!(
        settings.writes[45].2,
        ColorSchemeSettingKey::Mapping("#00000073".to_owned())
    );
}

#[test]
fn form_create_backs_up_live_state_and_builds_all_grid_rows() {
    let colors = std::array::from_fn(|index| u32::try_from(index).unwrap_or_default());
    let mappings = std::array::from_fn(|index| {
        let index = u32::try_from(index).unwrap_or_default();
        ColorMapping {
            source: 100 + index,
            target: 200 + index,
        }
    });
    let scheme = OwnedEditorColorScheme {
        name: "Default".to_owned(),
        uuid: "default-id".to_owned(),
        mode: 0,
        colors,
        mappings,
    };
    let mut host = LoadHost {
        colors,
        mappings,
        schemes: vec![scheme.clone()],
        scheme_reads: Vec::new(),
    };

    let state = create_editor_schemes(&mut host);

    assert_eq!(state.original_colors, colors);
    assert_eq!(state.original_mappings, mappings);
    assert_eq!(state.schemes, [scheme]);
    assert_eq!(host.scheme_reads, [0, 1]);
    assert_eq!(state.grid_rows.len(), SCHEME_GRID_ROW_COUNT);
    assert_eq!(state.grid_rows[0].primary_value_id, 1_000);
    assert_eq!(state.grid_rows[26].primary_value_id, 1_026);
    assert_eq!(state.grid_rows[27].primary_value_id, 2_000);
    assert_eq!(state.grid_rows[27].secondary_value_id, Some(3_000));
    assert_eq!(state.grid_rows[42].primary_value_id, 2_015);
    assert_eq!(state.grid_rows[42].secondary_value_id, Some(3_015));
    assert_eq!(state.selected_scheme, None);
    assert!(state.selection_refresh_pending);
    assert_eq!(state.help_context, EDITOR_SCHEMES_HELP_CONTEXT);
}

#[test]
fn scheme_selection_updates_controls_previews_and_retains_current_on_none() {
    let colors = [0; SCHEME_COLOR_COUNT];
    let mappings = [ColorMapping {
        source: 0,
        target: 0,
    }; SCHEME_MAPPING_COUNT];
    let mut state = EditorSchemesCreationState {
        original_colors: colors,
        original_mappings: mappings,
        schemes: vec![OwnedEditorColorScheme {
            name: "System Light".to_owned(),
            uuid: "system-light".to_owned(),
            mode: 0,
            colors,
            mappings,
        }],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: true,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut host = SelectionHost::default();

    let selected = select_editor_scheme(&mut state, Some(0), true, &mut host);
    assert_eq!(
        selected,
        EditorSchemeSelectionOutcome {
            current_scheme: Some(0),
            scheme_type_enabled: Some(false),
            mode: Some(0),
            preview_applied: true,
        }
    );
    assert_eq!(host.previewed, ["System Light"]);

    let retained = select_editor_scheme(&mut state, None, false, &mut host);
    assert_eq!(retained.current_scheme, Some(0));
    assert_eq!(retained.scheme_type_enabled, Some(false));
    assert!(!retained.preview_applied);
    assert_eq!(host.invalidations, 2);
    assert!(!state.selection_refresh_pending);
}

#[test]
fn cell_draw_plan_resolves_all_color_groups_and_selection_overlay() {
    let colors = std::array::from_fn(|index| 10 + u32::try_from(index).unwrap_or_default());
    let mappings = std::array::from_fn(|index| {
        let index = u32::try_from(index).unwrap_or_default();
        ColorMapping {
            source: 100 + index,
            target: 200 + index,
        }
    });
    let scheme = OwnedEditorColorScheme {
        name: "Custom".to_owned(),
        uuid: "custom".to_owned(),
        mode: 1,
        colors,
        mappings,
    };

    for (value_id, expected) in [(0, 7), (1_003, 13), (2_004, 104), (3_005, 205)] {
        let plan = draw_editor_scheme_cell(Some(&scheme), value_id, 7, "Label", 9, true);
        assert_eq!(plan.as_ref().map(|plan| plan.background), Some(expected));
        assert_eq!(
            plan.as_ref().and_then(|plan| plan.text.as_deref()),
            Some("Label")
        );
        assert_eq!(plan.as_ref().map(|plan| plan.text_color), Some(9));
        assert_eq!(plan.as_ref().map(|plan| plan.text_inset), Some((2, 2)));
        assert_eq!(
            plan.and_then(|plan| plan.selection_border),
            Some(SELECTED_CELL_BORDER_COLOR)
        );
    }

    assert_eq!(draw_editor_scheme_cell(None, 1_000, 7, "", 9, false), None);
    assert_eq!(
        draw_editor_scheme_cell(Some(&scheme), 1_000, 7, "", 9, false).and_then(|plan| plan.text),
        None
    );
}

#[test]
fn palette_color_updates_named_and_mapping_target_cells_only() {
    let colors = [0; SCHEME_COLOR_COUNT];
    let mappings = [ColorMapping {
        source: 1,
        target: 2,
    }; SCHEME_MAPPING_COUNT];
    let mut state = EditorSchemesCreationState {
        original_colors: colors,
        original_mappings: mappings,
        schemes: vec![OwnedEditorColorScheme {
            name: "Custom".to_owned(),
            uuid: "custom".to_owned(),
            mode: 1,
            colors,
            mappings,
        }],
        grid_rows: Vec::new(),
        selected_scheme: Some(0),
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut host = SelectionHost::default();

    let named = apply_editor_scheme_palette_color(&mut state, Some(1_002), 10, true, &mut host);
    assert!(named.palette_selection_cleared);
    assert!(named.scheme_updated);
    assert!(named.preview_applied);
    assert_eq!(state.schemes[0].colors[2], 10);

    let target = apply_editor_scheme_palette_color(&mut state, Some(3_003), 20, false, &mut host);
    assert!(target.scheme_updated);
    assert!(!target.preview_applied);
    assert_eq!(state.schemes[0].mappings[3].target, 20);

    let source = apply_editor_scheme_palette_color(&mut state, Some(2_003), 30, false, &mut host);
    assert!(!source.scheme_updated);
    assert_eq!(state.schemes[0].mappings[3].source, 1);
    assert_eq!(host.invalidations, 3);
    assert_eq!(host.previewed, ["Custom"]);

    state.selected_scheme = None;
    let unavailable =
        apply_editor_scheme_palette_color(&mut state, Some(1_000), 40, true, &mut host);
    assert_eq!(
        unavailable,
        EditorSchemePaletteOutcome {
            palette_selection_cleared: false,
            scheme_updated: false,
            preview_applied: false,
        }
    );
    assert_eq!(host.invalidations, 3);
}

#[test]
fn idle_enables_all_current_scheme_controls_together() {
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: Vec::new(),
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };

    assert_eq!(
        editor_scheme_idle_controls(&state),
        EditorSchemeDependentControls::Disabled
    );

    state.selected_scheme = Some(0);
    assert_eq!(
        editor_scheme_idle_controls(&state),
        EditorSchemeDependentControls::Enabled
    );
}

#[test]
fn ok_rewrites_every_scheme_and_accepts() {
    let colors = [42; SCHEME_COLOR_COUNT];
    let mappings = [ColorMapping {
        source: 1,
        target: 2,
    }; SCHEME_MAPPING_COUNT];
    let state = EditorSchemesCreationState {
        original_colors: colors,
        original_mappings: mappings,
        schemes: vec![OwnedEditorColorScheme {
            name: "Saved".to_owned(),
            uuid: "saved-id".to_owned(),
            mode: 1,
            colors,
            mappings,
        }],
        grid_rows: Vec::new(),
        selected_scheme: Some(0),
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut settings = SettingsHost {
        uuids: Vec::new(),
        reads: Vec::new(),
        cleared_sections: Vec::new(),
        writes: Vec::new(),
    };

    let result = save_editor_schemes_and_accept(&state, &mut settings);

    assert_eq!(result, EditorSchemesModalResult::Accept);
    assert_eq!(settings.cleared_sections, [COLOR_SCHEME_SECTION]);
    assert_eq!(settings.writes.len(), 46);
    assert_eq!(settings.writes[0].2, ColorSchemeSettingKey::Name);
    assert_eq!(settings.writes[0].3, "Saved");
    assert_eq!(settings.writes[1].2, ColorSchemeSettingKey::Identifier);
    assert_eq!(settings.writes[1].3, "saved-id");
}

#[test]
fn name_prompt_retries_invalid_changes_and_preserves_special_exit_paths() {
    let colors = [0; SCHEME_COLOR_COUNT];
    let mappings = [ColorMapping {
        source: 0,
        target: 0,
    }; SCHEME_MAPPING_COUNT];
    let state = EditorSchemesCreationState {
        original_colors: colors,
        original_mappings: mappings,
        schemes: vec![OwnedEditorColorScheme {
            name: "Taken".to_owned(),
            uuid: "taken-id".to_owned(),
            mode: 0,
            colors,
            mappings,
        }],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut proposal = "Initial".to_owned();
    let mut host = PromptHost {
        responses: [
            Some(String::new()),
            Some("Taken".to_owned()),
            Some("New".to_owned()),
        ]
        .into(),
        current_values: Vec::new(),
        messages: Vec::new(),
    };

    assert!(prompt_for_editor_scheme_name(
        &state,
        &mut proposal,
        &mut host
    ));
    assert_eq!(proposal, "New");
    assert_eq!(host.current_values, ["Initial", "", "Taken"]);
    assert_eq!(
        host.messages,
        [INVALID_SCHEME_NAME_MESSAGE, INVALID_SCHEME_NAME_MESSAGE]
    );

    let mut unchanged = "Taken".to_owned();
    let mut unchanged_host = PromptHost {
        responses: [Some("Taken".to_owned())].into(),
        current_values: Vec::new(),
        messages: Vec::new(),
    };
    assert!(prompt_for_editor_scheme_name(
        &state,
        &mut unchanged,
        &mut unchanged_host
    ));
    assert!(unchanged_host.messages.is_empty());

    let mut cancelled = "Initial".to_owned();
    let mut cancel_host = PromptHost {
        responses: [None].into(),
        current_values: Vec::new(),
        messages: Vec::new(),
    };
    assert!(!prompt_for_editor_scheme_name(
        &state,
        &mut cancelled,
        &mut cancel_host
    ));
    assert_eq!(cancelled, "Initial");
}

#[test]
fn add_creates_and_selects_a_default_light_scheme_after_acceptance() {
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: Vec::new(),
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut cancel_host = AddHost {
        response: None,
        invalidations: 0,
        previews: 0,
    };
    assert_eq!(add_editor_scheme(&mut state, true, &mut cancel_host), None);
    assert!(state.schemes.is_empty());

    let mut add_host = AddHost {
        response: Some("Custom".to_owned()),
        invalidations: 0,
        previews: 0,
    };
    let outcome = add_editor_scheme(&mut state, true, &mut add_host);

    assert_eq!(outcome.and_then(|value| value.current_scheme), Some(0));
    assert_eq!(state.selected_scheme, Some(0));
    assert_eq!(state.schemes[0].name, "Custom");
    assert_eq!(state.schemes[0].uuid, "new-id");
    assert_eq!(state.schemes[0].mode, 0);
    assert_eq!(state.schemes[0].colors, [5; SCHEME_COLOR_COUNT]);
    assert_eq!(state.schemes[0].mappings[0].source, 6);
    assert_eq!(state.schemes[0].mappings[0].target, 7);
    assert_eq!(add_host.invalidations, 1);
    assert_eq!(add_host.previews, 1);
}

#[test]
fn copy_duplicates_only_the_selected_palettes_into_a_new_light_scheme() {
    let source = OwnedEditorColorScheme {
        name: "Dark Blue".to_owned(),
        uuid: "source-id".to_owned(),
        mode: 1,
        colors: [12; SCHEME_COLOR_COUNT],
        mappings: [ColorMapping {
            source: 34,
            target: 56,
        }; SCHEME_MAPPING_COUNT],
    };
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: vec![source.clone()],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut no_selection_host = CopyHost {
        response: Some("Unused".to_owned()),
        prompt_values: Vec::new(),
        invalidations: 0,
        previews: 0,
    };
    assert_eq!(
        copy_editor_scheme(&mut state, true, &mut no_selection_host),
        None
    );
    assert!(no_selection_host.prompt_values.is_empty());

    state.selected_scheme = Some(0);
    let mut cancel_host = CopyHost {
        response: None,
        prompt_values: Vec::new(),
        invalidations: 0,
        previews: 0,
    };
    assert_eq!(copy_editor_scheme(&mut state, true, &mut cancel_host), None);
    assert_eq!(state.schemes, vec![source.clone()]);

    let mut copy_host = CopyHost {
        response: Some("Custom copy".to_owned()),
        prompt_values: Vec::new(),
        invalidations: 0,
        previews: 0,
    };
    let outcome = copy_editor_scheme(&mut state, true, &mut copy_host);

    assert_eq!(outcome.and_then(|value| value.current_scheme), Some(1));
    assert_eq!(copy_host.prompt_values, ["Dark Blue (copy)"]);
    assert_eq!(state.selected_scheme, Some(1));
    assert_eq!(state.schemes[1].name, "Custom copy");
    assert_eq!(state.schemes[1].uuid, "copy-id");
    assert_eq!(state.schemes[1].mode, 0);
    assert_eq!(state.schemes[1].colors, source.colors);
    assert_eq!(state.schemes[1].mappings, source.mappings);
    assert_eq!(copy_host.invalidations, 1);
    assert_eq!(copy_host.previews, 1);
}

#[test]
fn rename_changes_only_the_selected_name_after_acceptance() {
    let original = OwnedEditorColorScheme {
        name: "Original".to_owned(),
        uuid: "fixed-id".to_owned(),
        mode: 1,
        colors: [12; SCHEME_COLOR_COUNT],
        mappings: [ColorMapping {
            source: 34,
            target: 56,
        }; SCHEME_MAPPING_COUNT],
    };
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: vec![original.clone()],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut no_selection_host = PromptHost {
        responses: [Some("Unused".to_owned())].into(),
        current_values: Vec::new(),
        messages: Vec::new(),
    };
    assert!(!rename_editor_scheme(&mut state, &mut no_selection_host));
    assert!(no_selection_host.current_values.is_empty());

    state.selected_scheme = Some(0);
    let mut cancel_host = PromptHost {
        responses: [None].into(),
        current_values: Vec::new(),
        messages: Vec::new(),
    };
    assert!(!rename_editor_scheme(&mut state, &mut cancel_host));
    assert_eq!(state.schemes.as_slice(), std::slice::from_ref(&original));

    let mut rename_host = PromptHost {
        responses: [Some("Renamed".to_owned())].into(),
        current_values: Vec::new(),
        messages: Vec::new(),
    };
    assert!(rename_editor_scheme(&mut state, &mut rename_host));
    assert_eq!(rename_host.current_values, ["Original"]);
    assert_eq!(state.schemes[0].name, "Renamed");
    assert_eq!(state.schemes[0].uuid, original.uuid);
    assert_eq!(state.schemes[0].mode, original.mode);
    assert_eq!(state.schemes[0].colors, original.colors);
    assert_eq!(state.schemes[0].mappings, original.mappings);
    assert_eq!(state.selected_scheme, Some(0));
}

#[test]
fn delete_protects_system_schemes_and_refreshes_index_one_after_confirmation() {
    let scheme = |name: &str, uuid: &str| OwnedEditorColorScheme {
        name: name.to_owned(),
        uuid: uuid.to_owned(),
        mode: 0,
        colors: [0; SCHEME_COLOR_COUNT],
        mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
    };
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: vec![
            scheme("Protected", "system-id"),
            scheme("Remove", "user-id"),
            scheme("Next", "next-id"),
        ],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut host = DeleteHost {
        protected_uuid: "system-id".to_owned(),
        confirmed: false,
        protected_messages: Vec::new(),
        confirmations: Vec::new(),
        invalidations: 0,
        previews: Vec::new(),
    };

    assert_eq!(
        delete_editor_scheme(&mut state, true, &mut host),
        EditorSchemeDeleteOutcome::NoCurrentScheme
    );
    state.selected_scheme = Some(0);
    assert_eq!(
        delete_editor_scheme(&mut state, true, &mut host),
        EditorSchemeDeleteOutcome::SystemSchemeProtected
    );
    assert_eq!(host.protected_messages, [SYSTEM_SCHEME_DELETE_MESSAGE]);
    assert!(host.confirmations.is_empty());

    state.selected_scheme = Some(1);
    assert_eq!(
        delete_editor_scheme(&mut state, true, &mut host),
        EditorSchemeDeleteOutcome::Rejected
    );
    assert_eq!(state.schemes.len(), 3);
    assert_eq!(
        host.confirmations,
        ["Do you want to delete the \"Remove\" color scheme?"]
    );

    host.confirmed = true;
    let outcome = delete_editor_scheme(&mut state, true, &mut host);
    assert_eq!(
        outcome,
        EditorSchemeDeleteOutcome::Deleted(EditorSchemeSelectionOutcome {
            current_scheme: Some(1),
            scheme_type_enabled: Some(true),
            mode: Some(0),
            preview_applied: true,
        })
    );
    assert_eq!(state.schemes.len(), 2);
    assert_eq!(state.schemes[1].name, "Next");
    assert_eq!(state.selected_scheme, Some(1));
    assert_eq!(host.invalidations, 1);
    assert_eq!(host.previews, ["Next"]);
}

#[test]
fn selected_name_returns_the_current_name_or_an_empty_string() {
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: vec![OwnedEditorColorScheme {
            name: "Current".to_owned(),
            uuid: "id".to_owned(),
            mode: 0,
            colors: [0; SCHEME_COLOR_COUNT],
            mappings: [ColorMapping {
                source: 0,
                target: 0,
            }; SCHEME_MAPPING_COUNT],
        }],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };

    assert_eq!(selected_editor_scheme_name(&state), "");
    state.selected_scheme = Some(1);
    assert_eq!(selected_editor_scheme_name(&state), "");
    state.selected_scheme = Some(0);
    assert_eq!(selected_editor_scheme_name(&state), "Current");
}

#[test]
fn name_seed_selects_an_exact_match_and_ignores_an_unknown_name() {
    let scheme = |name: &str| OwnedEditorColorScheme {
        name: name.to_owned(),
        uuid: format!("{name}-id"),
        mode: 0,
        colors: [0; SCHEME_COLOR_COUNT],
        mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
    };
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: vec![scheme("First"), scheme("Second")],
        grid_rows: Vec::new(),
        selected_scheme: Some(0),
        selection_refresh_pending: true,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut host = SelectionHost::default();

    assert_eq!(
        select_editor_scheme_by_name(&mut state, "Missing", true, &mut host),
        None
    );
    assert_eq!(state.selected_scheme, Some(0));
    assert!(state.selection_refresh_pending);
    assert_eq!(host.invalidations, 0);
    assert!(host.previewed.is_empty());

    let outcome = select_editor_scheme_by_name(&mut state, "Second", true, &mut host);
    assert_eq!(outcome.and_then(|value| value.current_scheme), Some(1));
    assert_eq!(state.selected_scheme, Some(1));
    assert!(!state.selection_refresh_pending);
    assert_eq!(host.invalidations, 1);
    assert_eq!(host.previewed, ["Second"]);
}

#[test]
fn custom_color_uses_field_or_white_seed_and_refreshes_only_after_acceptance() {
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: vec![OwnedEditorColorScheme {
            name: "Current".to_owned(),
            uuid: "id".to_owned(),
            mode: 0,
            colors: [11; SCHEME_COLOR_COUNT],
            mappings: [ColorMapping {
                source: 22,
                target: 33,
            }; SCHEME_MAPPING_COUNT],
        }],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut host = CustomColorHost {
        result: Some(44),
        initial_colors: Vec::new(),
        invalidations: 0,
        previews: 0,
    };
    assert_eq!(
        choose_editor_scheme_custom_color(&mut state, Some(1_000), true, &mut host),
        None
    );
    assert!(host.initial_colors.is_empty());

    state.selected_scheme = Some(0);
    host.result = None;
    assert_eq!(
        choose_editor_scheme_custom_color(&mut state, Some(3_000), true, &mut host),
        None
    );
    assert_eq!(host.initial_colors, [33]);
    assert_eq!(host.invalidations, 0);

    host.result = Some(55);
    let outcome = choose_editor_scheme_custom_color(&mut state, Some(3_000), true, &mut host);
    assert_eq!(
        outcome,
        Some(EditorSchemePaletteOutcome {
            palette_selection_cleared: true,
            scheme_updated: true,
            preview_applied: true,
        })
    );
    assert_eq!(host.initial_colors, [33, 33]);
    assert_eq!(state.schemes[0].mappings[0].target, 55);
    assert_eq!(host.invalidations, 1);
    assert_eq!(host.previews, 1);

    host.result = Some(66);
    let unknown = choose_editor_scheme_custom_color(&mut state, Some(2_000), true, &mut host);
    assert_eq!(unknown.map(|value| value.scheme_updated), Some(false));
    assert_eq!(host.initial_colors[2], CUSTOM_COLOR_FALLBACK);
    assert_eq!(host.invalidations, 2);
    assert_eq!(host.previews, 2);
}

#[test]
fn preview_replaces_live_palettes_and_refreshes_only_when_enabled_and_selected() {
    let colors = std::array::from_fn(|index| u32::try_from(index + 10).unwrap_or_default());
    let mappings = std::array::from_fn(|index| ColorMapping {
        source: u32::try_from(index + 20).unwrap_or_default(),
        target: u32::try_from(index + 30).unwrap_or_default(),
    });
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: vec![OwnedEditorColorScheme {
            name: "Preview".to_owned(),
            uuid: "id".to_owned(),
            mode: 0,
            colors,
            mappings,
        }],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut host = PreviewHost::default();

    assert!(!apply_editor_scheme_preview(&state, true, &mut host));
    state.selected_scheme = Some(0);
    assert!(!apply_editor_scheme_preview(&state, false, &mut host));
    assert_eq!(host.refreshes, 0);

    assert!(apply_editor_scheme_preview(&state, true, &mut host));
    assert_eq!(host.colors, Some(colors));
    assert_eq!(host.mappings, Some(mappings));
    assert_eq!(host.active_color, Some(colors[0]));
    assert_eq!(host.refreshes, 1);
}

#[test]
fn mode_stage_requires_a_current_scheme_and_copies_only_the_low_byte() {
    let mut state = EditorSchemesCreationState {
        original_colors: [0; SCHEME_COLOR_COUNT],
        original_mappings: [ColorMapping {
            source: 0,
            target: 0,
        }; SCHEME_MAPPING_COUNT],
        schemes: vec![OwnedEditorColorScheme {
            name: "Mode".to_owned(),
            uuid: "id".to_owned(),
            mode: 0,
            colors: [0; SCHEME_COLOR_COUNT],
            mappings: [ColorMapping {
                source: 0,
                target: 0,
            }; SCHEME_MAPPING_COUNT],
        }],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };

    assert!(!stage_editor_scheme_mode(&mut state, 1));
    assert_eq!(state.schemes[0].mode, 0);
    state.selected_scheme = Some(0);
    assert!(stage_editor_scheme_mode(&mut state, 257));
    assert_eq!(state.schemes[0].mode, 1);
    assert!(stage_editor_scheme_mode(&mut state, -1));
    assert_eq!(state.schemes[0].mode, -1);
}

#[test]
fn close_releases_schemes_and_restores_both_pre_dialog_palettes() {
    let original_colors =
        std::array::from_fn(|index| u32::try_from(index + 100).unwrap_or_default());
    let original_mappings = std::array::from_fn(|index| ColorMapping {
        source: u32::try_from(index + 200).unwrap_or_default(),
        target: u32::try_from(index + 300).unwrap_or_default(),
    });
    let mut state = EditorSchemesCreationState {
        original_colors,
        original_mappings,
        schemes: vec![OwnedEditorColorScheme {
            name: "Owned".to_owned(),
            uuid: "id".to_owned(),
            mode: 0,
            colors: [0; SCHEME_COLOR_COUNT],
            mappings: [ColorMapping {
                source: 0,
                target: 0,
            }; SCHEME_MAPPING_COUNT],
        }],
        grid_rows: Vec::new(),
        selected_scheme: Some(0),
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut host = CloseHost::default();

    close_editor_schemes(&mut state, &mut host);

    assert!(state.schemes.is_empty());
    assert_eq!(state.selected_scheme, None);
    assert_eq!(host.colors, Some(original_colors));
    assert_eq!(host.mappings, Some(original_mappings));
    assert_eq!(host.active_color, Some(original_colors[0]));
    assert_eq!(host.settings_releases, 1);
}

#[test]
fn preview_toggle_restores_when_clear_and_applies_current_when_selected() {
    let original_colors = [10; SCHEME_COLOR_COUNT];
    let original_mappings = [ColorMapping {
        source: 20,
        target: 30,
    }; SCHEME_MAPPING_COUNT];
    let scheme_colors = [40; SCHEME_COLOR_COUNT];
    let scheme_mappings = [ColorMapping {
        source: 50,
        target: 60,
    }; SCHEME_MAPPING_COUNT];
    let mut state = EditorSchemesCreationState {
        original_colors,
        original_mappings,
        schemes: vec![OwnedEditorColorScheme {
            name: "Preview".to_owned(),
            uuid: "id".to_owned(),
            mode: 0,
            colors: scheme_colors,
            mappings: scheme_mappings,
        }],
        grid_rows: Vec::new(),
        selected_scheme: None,
        selection_refresh_pending: false,
        help_context: EDITOR_SCHEMES_HELP_CONTEXT,
    };
    let mut host = PreviewHost::default();

    assert!(!toggle_editor_scheme_preview(&state, true, &mut host));
    assert_eq!(host.refreshes, 0);
    assert!(toggle_editor_scheme_preview(&state, false, &mut host));
    assert_eq!(host.colors, Some(original_colors));
    assert_eq!(host.mappings, Some(original_mappings));
    assert_eq!(host.active_color, Some(original_colors[0]));
    assert_eq!(host.refreshes, 1);

    state.selected_scheme = Some(0);
    assert!(toggle_editor_scheme_preview(&state, true, &mut host));
    assert_eq!(host.colors, Some(scheme_colors));
    assert_eq!(host.mappings, Some(scheme_mappings));
    assert_eq!(host.active_color, Some(scheme_colors[0]));
    assert_eq!(host.refreshes, 2);
}
