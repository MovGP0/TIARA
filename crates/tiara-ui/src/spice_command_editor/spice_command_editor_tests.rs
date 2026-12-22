use super::*;

fn reject_bad(commands: &[String]) -> Result<(), String> {
    if commands.iter().any(|command| command.contains("bad")) {
        Err("parser rejected command".to_owned())
    } else {
        Ok(())
    }
}

#[test]
fn add_preserves_pending_selection_and_always_appends_blank_row() {
    let mut window = Window {
        selected_command: Some(".TRAN".to_owned()),
        ..Window::default()
    };
    window.add_row();
    assert_eq!(window.rows[0].command, ".TRAN");
    assert_eq!(window.rows.len(), 2);
    assert_eq!(window.rows[1], CommandRow::default());
    assert!(window.selector_bounds.is_none());
}

#[test]
fn delete_targets_the_end_and_keeps_one_data_row() {
    let mut window = Window::default();
    window.rows[0] = CommandRow {
        command: ".OP".to_owned(),
        value: "run".to_owned(),
    };
    window.add_row();
    assert!(window.remove_final_row());
    assert_eq!(window.rows.len(), 1);
    assert!(window.remove_final_row());
    assert_eq!(window.rows, [CommandRow::default()]);
}

#[test]
fn extraction_skips_empty_and_incomplete_rows() {
    let window = Window {
        rows: vec![
            CommandRow {
                command: ".TRAN".to_owned(),
                value: "1n 1u".to_owned(),
            },
            CommandRow {
                command: ".TEMP".to_owned(),
                value: String::new(),
            },
            CommandRow::default(),
        ],
        ..Window::default()
    };
    assert_eq!(window.complete_commands(), [".TRAN 1n 1u"]);
}

#[test]
fn syntax_check_does_not_apply_commands() {
    let mut window = Window::default();
    window.rows[0] = CommandRow {
        command: ".OP".to_owned(),
        value: "run".to_owned(),
    };
    assert!(window.syntax_check());
    assert!(window.destination.is_empty());
    assert!(window.schematic.text_objects.is_empty());
}

#[test]
fn execute_applies_valid_rows_to_the_destination_list() {
    let mut window = Window::default();
    window.rows[0] = CommandRow {
        command: ".TRAN".to_owned(),
        value: "1n 1u".to_owned(),
    };
    assert!(window.execute());
    assert_eq!(window.destination, [".TRAN 1n 1u"]);
    assert!(window.close_query());
}

#[test]
fn execute_failure_blocks_one_close_and_does_not_apply() {
    let mut window = Window::with_parser(ParserAdapter::new(reject_bad));
    window.rows[0] = CommandRow {
        command: ".TEST".to_owned(),
        value: "bad".to_owned(),
    };
    assert!(!window.execute());
    assert!(window.destination.is_empty());
    assert!(!window.close_query());
    assert!(window.close_query_for(DialogResult::Other));
    assert!(!window.close_query());
}

#[test]
fn place_inserts_subtype_four_and_empty_rows_are_a_no_op() {
    let mut window = Window::default();
    assert_eq!(window.place_or_update_schematic(), PlaceOutcome::NoCommands);
    window.rows[0] = CommandRow {
        command: ".DC".to_owned(),
        value: "V1 0 5 1".to_owned(),
    };
    assert_eq!(
        window.place_or_update_schematic(),
        PlaceOutcome::Inserted(0)
    );
    assert_eq!(window.schematic.text_objects[0].subtype, 4);
}

#[test]
fn placement_rebuilds_the_destination_list_before_inserting_text() {
    let mut window = Window::from_destination(vec![".dc V1 0 5 1".into()]);
    window.rows[0] = CommandRow {
        command: ".TRAN".into(),
        value: "1n 1u".into(),
    };
    assert_eq!(
        window.place_or_update_schematic(),
        PlaceOutcome::Inserted(0)
    );
    assert_eq!(window.destination, [".TRAN 1n 1u"]);
    assert_eq!(window.schematic.text_objects[0].lines, window.destination);
}

#[test]
fn empty_placement_clears_the_destination_but_keeps_existing_text() {
    let mut window = Window::from_destination(vec![".tran 1n 1u".into()]);
    window.place_or_update_schematic();
    window.existing_object_index = Some(0);
    let original = window.schematic.text_objects[0].clone();
    window.rows[0] = CommandRow::default();
    assert_eq!(window.place_or_update_schematic(), PlaceOutcome::NoCommands);
    assert!(window.destination.is_empty());
    assert_eq!(window.schematic.text_objects[0], original);
}

#[test]
fn existing_object_mode_updates_and_refreshes_bounds() {
    let mut window = Window::default();
    let bounds = Bounds {
        left: 1,
        top: 2,
        right: 3,
        bottom: 4,
    };
    window.schematic.text_objects.push(SchematicTextObject {
        subtype: 4,
        lines: vec!["old".to_owned()],
        font_name: "Default".to_owned(),
        position: Point::default(),
        bounds,
    });
    window.existing_object_index = Some(0);
    window.rows[0] = CommandRow {
        command: ".TEMP".to_owned(),
        value: "25".to_owned(),
    };
    assert_eq!(window.place_or_update_schematic(), PlaceOutcome::Updated(0));
    assert_eq!(window.schematic.text_objects[0].lines, [".TEMP 25"]);
    assert!(window.schematic.changed);
    assert_eq!(window.schematic.refreshed_bounds, [bounds]);
}

#[test]
fn form_creation_loads_destination_and_help_catalogue() {
    let window = Window::from_destination(vec![
        ".tran 1n 1u".to_owned(),
        ".noise V(out) source".to_owned(),
    ]);
    assert_eq!(
        window.rows,
        [
            CommandRow {
                command: ".tran".to_owned(),
                value: "1n 1u".to_owned(),
            },
            CommandRow {
                command: ".noise".to_owned(),
                value: "V(out) source".to_owned(),
            },
        ]
    );
    assert_eq!(window.lifecycle, Lifecycle::Active);
    assert_eq!(window.syntax_hints.len(), 4);
    assert!(window.selector_bounds.is_none());
}

#[test]
fn selecting_command_cell_offers_unused_commands_and_current_value() {
    let mut window = Window::from_destination(vec![
        ".ac dec 10 1 1k".to_owned(),
        ".dc V1 0 5 1".to_owned(),
    ]);
    let bounds = Bounds {
        left: 10,
        top: 20,
        right: 110,
        bottom: 40,
    };
    window.select_cell(0, 0, bounds);
    assert_eq!(window.selector_choices, [".noise", ".tran", ".ac"]);
    assert_eq!(window.selected_command.as_deref(), Some(".ac"));
    assert_eq!(
        window.selector_bounds,
        Some(Bounds {
            left: 11,
            top: 21,
            right: 109,
            bottom: 39,
        })
    );
}

#[test]
fn selector_change_commits_only_while_a_command_cell_is_active() {
    let mut window = Window::default();
    assert!(!window.command_selection_changed(".dc".to_owned()));
    assert!(window.rows[0].command.is_empty());
    window.select_cell(0, 0, Bounds::default());
    assert!(window.command_selection_changed(".dc".to_owned()));
    assert_eq!(window.rows[0].command, ".dc");
    window.select_cell(1, 0, Bounds::default());
    assert!(window.selector_bounds.is_none());
}

#[test]
fn value_key_press_shows_matching_syntax_until_timer_elapsed() {
    let mut window = Window::from_destination(vec![".TRAN 1n 1u".to_owned()]);
    let bounds = Bounds {
        left: 1,
        top: 2,
        right: 3,
        bottom: 4,
    };
    assert!(window.show_syntax_hint(1, 0, bounds));
    assert_eq!(
        window.hint_popup.as_ref().map(|hint| hint.anchor),
        Some(bounds)
    );
    window.hint_timer_elapsed();
    assert!(window.hint_popup.is_none());
}

#[test]
fn unsupported_hint_and_scroll_paths_are_safe_no_ops() {
    let mut window = Window::from_destination(vec![".op run".to_owned()]);
    assert!(!window.show_syntax_hint(1, 0, Bounds::default()));
    window.select_cell(0, 0, Bounds::default());
    assert!(window.selector_bounds.is_some());
    window.top_left_changed();
    assert!(window.selector_bounds.is_none());
}

#[test]
fn destroy_releases_transient_owned_state_once() {
    let mut window = Window::default();
    assert!(!window.show_syntax_hint(1, 0, Bounds::default()));
    window.destroy();
    window.destroy();
    assert_eq!(window.lifecycle, Lifecycle::Destroyed);
    assert!(window.syntax_hints.is_empty());
    assert!(window.selector_choices.is_empty());
}

#[test]
fn update_routes_editor_messages_and_ignores_invalid_rows() {
    let mut window = Window::default();

    window.update(Message::CommandChanged(9, ".dc".to_owned()));
    window.update(Message::ValueChanged(9, "V1 0 5 1".to_owned()));
    assert_eq!(window.rows, [CommandRow::default()]);

    window.update(Message::CommandChanged(0, ".tran".to_owned()));
    window.update(Message::ValueChanged(0, "1n 1u".to_owned()));
    window.update(Message::CellSelected {
        column: 0,
        row: 0,
        bounds: Bounds::default(),
    });
    window.update(Message::CommandSelected(".dc".to_owned()));

    assert_eq!(
        window.rows[0],
        CommandRow {
            command: ".dc".to_owned(),
            value: "1n 1u".to_owned(),
        }
    );
}

#[test]
fn update_routes_grid_selection_and_hint_messages() {
    let mut window = Window::from_destination(vec![".tran 1n 1u".to_owned()]);
    let bounds = Bounds {
        left: 1,
        top: 2,
        right: 30,
        bottom: 40,
    };

    window.update(Message::RowRemembered(0));
    assert!(window.selector_bounds.is_some());

    window.update(Message::GridKeyPressed {
        column: 1,
        row: 0,
        bounds,
    });
    assert_eq!(
        window.hint_popup.as_ref().map(|popup| popup.anchor),
        Some(bounds)
    );

    window.update(Message::HintElapsed);
    assert!(window.hint_popup.is_none());

    window.update(Message::CellSelected {
        column: 1,
        row: 0,
        bounds,
    });
    assert!(window.selector_bounds.is_none());

    window.update(Message::RowRemembered(0));
    window.update(Message::TopLeftChanged);
    assert!(window.selector_bounds.is_none());
}

#[test]
fn update_routes_lifecycle_and_close_messages() {
    let mut window = Window::with_parser(ParserAdapter::new(reject_bad));
    window.rows[0] = CommandRow {
        command: ".test".to_owned(),
        value: "bad".to_owned(),
    };

    window.update(Message::Execute);
    window.update(Message::CloseRequested);
    assert_eq!(window.last_close_allowed, Some(false));

    window.update(Message::Destroyed);
    window.update(Message::Destroyed);
    assert_eq!(window.lifecycle, Lifecycle::Destroyed);
    assert!(window.syntax_hints.is_empty());
}

#[test]
fn update_routes_add_delete_and_syntax_check_commands() {
    let mut window = Window::default();

    window.update(Message::Add);
    assert_eq!(window.rows.len(), 2);
    window.update(Message::Delete);
    assert_eq!(window.rows.len(), 1);

    window.rows[0] = CommandRow {
        command: ".op".to_owned(),
        value: "run".to_owned(),
    };
    window.update(Message::SyntaxCheck);
    assert_eq!(
        window.status.as_deref(),
        Some("SPICE command syntax is valid")
    );
}

#[test]
fn update_routes_execute_accept_and_place_commands() {
    let row = CommandRow {
        command: ".tran".to_owned(),
        value: "1n 1u".to_owned(),
    };
    let mut execute_window = Window::default();
    execute_window.rows[0] = row.clone();
    execute_window.update(Message::Execute);
    assert_eq!(execute_window.destination, [".tran 1n 1u"]);

    execute_window.destination.clear();
    execute_window.update(Message::Accept);
    assert_eq!(execute_window.destination, [".tran 1n 1u"]);

    let mut place_window = Window::default();
    place_window.rows[0] = row;
    place_window.update(Message::Place);
    assert_eq!(place_window.schematic.text_objects.len(), 1);
    assert_eq!(
        place_window.schematic.text_objects[0].lines,
        [".tran 1n 1u"]
    );
}

#[test]
fn view_builds_with_hidden_and_visible_command_selector() {
    let mut window = Window::default();
    drop(window.view());

    window.update(Message::RowRemembered(0));
    drop(window.view());
}
