use super::*;

fn submitted(info: &AnalysisParametersInfo) -> Vec<String> {
    info.rows.iter().map(|row| row.value.clone()).collect()
}

#[test]
fn invalid_fields_are_atomic_and_accept_is_bound_to_the_current_circuit() {
    let mut first = crate::Editor::default();
    let mut second = crate::Editor::default();
    let first_dialog = first.open_analysis_parameters().unwrap();
    let second_dialog = second.open_analysis_parameters().unwrap();
    let mut values = submitted(&first_dialog);
    values[22] = "10n".into();
    values[30] = "2500.5".into();
    values[44] = "1".into();
    let update = |values: Vec<String>| AnalysisParameterAction::Accept {
        values,
        description: "Fast passive check".into(),
        restore_defaults: false,
    };
    assert!(
        second
            .change_analysis_parameters(&first_dialog.session, update(values.clone()))
            .is_err()
    );
    let error = first
        .change_analysis_parameters(&first_dialog.session, update(values.clone()))
        .unwrap_err();
    assert!(error.contains("Max. no. of saved TR points"));
    assert!(!first.snapshot().modified);
    values[30] = "2500".into();
    values[8] = "1".into();
    first
        .change_analysis_parameters(&first_dialog.session, update(values))
        .unwrap();
    assert!(first.snapshot().modified);
    assert!(
        first
            .change_analysis_parameters(&first_dialog.session, AnalysisParameterAction::Cancel)
            .is_err()
    );
    assert_eq!(
        second.open_analysis_parameters().unwrap().rows[22].value,
        second_dialog.rows[22].default_value
    );
    let reopened = first.open_analysis_parameters().unwrap();
    assert_eq!(reopened.description, "Fast passive check");
    assert_eq!(reopened.rows[22].value, "10n");
    assert_eq!(reopened.rows[30].value, "2500");
    assert_eq!(reopened.rows[8].value, "1");
    assert_eq!(reopened.rows[44].value, "1");
}

#[test]
fn ordinary_edits_preserve_reserved_slots_and_confirmed_defaults_reset_them() {
    let mut state = AnalysisParametersState::default();
    let mut saved = default_record();
    saved.configuration[360..368].copy_from_slice(&19.0_f64.to_le_bytes());
    saved.configuration[176..184].copy_from_slice(&5e-9_f64.to_le_bytes());
    saved.comment = "Owned native preset".into();
    let dialog = state.open(Vec::new(), |_| Ok(saved.clone())).unwrap();
    assert_eq!(dialog.rows[22].value, "5n");
    state
        .change(
            &dialog.session,
            AnalysisParameterAction::Cancel,
            &[],
            |_, _| panic!("Cancel must not commit"),
        )
        .unwrap();
    let dialog = state.open(Vec::new(), |_| Ok(saved.clone())).unwrap();
    let mut values = submitted(&dialog);
    values[22] = "10n".into();
    let reserved = saved.configuration[360..].to_vec();
    state
        .change(
            &dialog.session,
            AnalysisParameterAction::Accept {
                values,
                description: dialog.description,
                restore_defaults: false,
            },
            &[],
            |_, candidate| {
                saved = candidate;
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(saved.configuration[360..], reserved);
    let dialog = state.open(Vec::new(), |_| Ok(saved.clone())).unwrap();
    let values = dialog
        .rows
        .iter()
        .map(|row| row.default_value.clone())
        .collect();
    state
        .change(
            &dialog.session,
            AnalysisParameterAction::Accept {
                values,
                description: dialog.default_description,
                restore_defaults: true,
            },
            &[],
            |_, candidate| {
                saved = candidate;
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(saved, default_record());
}

#[test]
fn the_editor_reads_native_parameters_and_rejects_sessions_after_loading_another_circuit() {
    let example = |name| {
        std::path::Path::new(env!("TIARA_EXAMPLES"))
            .to_path_buf()
            .join(name)
    };
    let mut editor = crate::Editor::default();
    editor.open(&example("MEAS/RLC_1.TSC")).unwrap();
    let native = editor.open_analysis_parameters().unwrap();
    assert_eq!(native.rows.len(), 45);
    assert_eq!(
        parse_engineering_number(&native.rows[22].value)
            .unwrap()
            .to_bits(),
        (100.0_f64 * 1e-9).to_bits()
    );
    editor.open(&example("Interpreter/TIMEDIAG.TSC")).unwrap();
    assert!(
        editor
            .change_analysis_parameters(&native.session, AnalysisParameterAction::Cancel)
            .is_err()
    );
    let next = editor.open_analysis_parameters().unwrap();
    assert_eq!(next.rows[22].value, next.rows[22].default_value);
}
