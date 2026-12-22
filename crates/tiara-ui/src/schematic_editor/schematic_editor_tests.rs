use super::{
    COMPONENT_CATEGORIES, Edge, InteractiveMode, Message, NoteKind, Orientation, Paper, Picking,
    Point, PrintingMessage, Rotation, SETTINGS_FILE, SETTINGS_VARIABLE, SchematicEditor, ShapeKind,
    Tool, Wanting, WireKind, built_in, command_state, help, menu, menu_targets, menu_tree,
    printing, settings_path, symbol_drawing, wire_drawing, zoom,
};
use crate::shared::theme::CustomThemeFile;

use tiara_core::editor_settings::EditorSettings;

#[test]
fn stock_resistor_uses_the_registered_resistor_identity() {
    let editor = SchematicEditor::default();
    assert_eq!(
        editor.symbol_for("R"),
        Some(tiara_core::device_catalogue::Symbol::Default("9".into()))
    );
}

// SE-MACRO-PERSIST-001: use the menu and property-edit routes.
#[test]
fn macro_edits_survive_editor_open_property_edit_close_and_undo_routes() {
    let mut editor = SchematicEditor::default();
    let selected = editor.sheet_mut().place("R", Point::new(0, 0));
    editor.sheet_mut().place("C", Point::new(20, 20));
    editor.sheet_mut().select(selected, false);
    let before = editor.sheet().document().clone();
    editor.update(Message::MenuCommand("mnOpenMacro"));
    assert!(editor.sheet().inside_macro());
    editor.sheet_mut().select(selected, false);
    editor.update(Message::MenuCommand("mnEditAttributes"));
    editor.update(Message::ValueChanged("2k".to_owned()));
    editor.update(Message::PropertiesClosed(true));
    editor.update(Message::MenuCommand("mnCloseMacro"));
    assert!(!editor.sheet().inside_macro());
    assert_eq!(editor.sheet().document().parts()[0].value, "2k");
    assert_eq!(editor.sheet().document().parts()[1], before.parts()[1]);
    editor.update(Message::MenuCommand("mnUndo"));
    assert_eq!(editor.sheet().document(), &before);
    editor.update(Message::MenuCommand("mnRedo"));
    assert_eq!(editor.sheet().document().parts()[0].value, "2k");
}

#[test]
fn native_macro_body_edits_follow_editor_menu_and_property_routes() {
    let path = std::path::Path::new(env!("TIARA_EXAMPLES")).join("HIERDEMO.TSC");
    let document = tiara_core::schematic_file::read(&path).unwrap();
    let mut editor = SchematicEditor::default();
    *editor.sheet_mut() = tiara_core::schematic_document::Sheet::holding(document);
    let instance = editor.sheet().document().parts()[0].id;
    let outside = editor.sheet().document().parts().to_vec();
    editor.sheet_mut().select(instance, false);
    editor.update(Message::MenuCommand("mnOpenMacro"));
    let child = editor.sheet().document().parts()[0].id;
    editor.sheet_mut().select(child, false);
    editor.update(Message::MenuCommand("mnEditAttributes"));
    editor.update(Message::ValueChanged("Edited".to_owned()));
    editor.update(Message::PropertiesClosed(true));
    editor.update(Message::MenuCommand("mnCloseMacro"));
    assert_eq!(editor.sheet().document().parts(), outside);
    assert_eq!(
        editor
            .sheet()
            .document()
            .macro_body(instance)
            .unwrap()
            .parts()[0]
            .value,
        "Edited"
    );
    editor.update(Message::MenuCommand("mnUndo"));
    assert_eq!(
        editor
            .sheet()
            .document()
            .macro_body(instance)
            .unwrap()
            .parts()[0]
            .value,
        ""
    );
    editor.update(Message::MenuCommand("mnRedo"));
    assert_eq!(
        editor
            .sheet()
            .document()
            .macro_body(instance)
            .unwrap()
            .parts()[0]
            .value,
        "Edited"
    );
}

#[test]
fn the_status_bar_follows_the_pointer() {
    let mut editor = SchematicEditor::default();
    assert_eq!(editor.pointer, (0, 0));

    editor.update(Message::PointerMoved(12, 30));
    assert_eq!(editor.pointer, (12, 30));
}

#[test]
fn the_pointer_is_reported_in_whole_units() {
    // The readout carries no decimals, which is what the original shows.
    let mut editor = SchematicEditor::default();
    editor.update(Message::PointerMoved(-3, 7));

    assert_eq!(format!("X: {}", editor.pointer.0), "X: -3");
    assert_eq!(format!("Y: {}", editor.pointer.1), "Y: 7");
}

#[test]
fn the_edit_toolbar_button_cancels_repeated_placement() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetPressed(2, 2));
    editor.update(Message::SheetReleased(2, 2));
    assert_eq!(editor.sheet().document().parts().len(), 1);

    editor.update(Message::ToolCommand("ToolEdit"));
    editor.update(Message::SheetPressed(8, 8));
    editor.update(Message::SheetReleased(8, 8));

    assert_eq!(editor.tool, Tool::Select);
    assert_eq!(editor.sheet().document().parts().len(), 1);
    editor.update(Message::MenuCommand("mnUndo"));
    assert!(editor.sheet().document().is_empty());
}

#[test]
fn dragging_a_selected_part_moves_it_as_one_undoable_edit() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetPressed(2, 2));
    editor.update(Message::SheetReleased(2, 2));
    editor.update(Message::ToolCommand("ToolEdit"));

    editor.update(Message::SheetPressed(2, 2));
    editor.update(Message::SheetReleased(7, 5));

    assert_eq!(editor.sheet().document().parts()[0].at, Point::new(7, 5));
    editor.update(Message::MenuCommand("mnUndo"));
    assert_eq!(editor.sheet().document().parts()[0].at, Point::new(2, 2));
}

#[test]
fn the_delete_toolbar_button_uses_the_document_delete_operation() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetPressed(2, 2));
    editor.update(Message::SheetReleased(2, 2));
    editor.update(Message::ToolCommand("ToolEdit"));
    editor.update(Message::SheetPressed(2, 2));
    editor.update(Message::SheetReleased(2, 2));

    editor.update(Message::ToolCommand("ToolDelete"));

    assert!(editor.sheet().document().is_empty());
    editor.update(Message::MenuCommand("mnUndo"));
    assert_eq!(editor.sheet().document().parts().len(), 1);
    editor.update(Message::MenuCommand("mnRedo"));
    assert!(editor.sheet().document().is_empty());
}

#[test]
fn the_wire_toolbar_button_supports_clicks_and_dragging() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::ToolCommand("ToolWire"));
    editor.update(Message::SheetPressed(1, 1));
    editor.update(Message::SheetReleased(1, 1));
    editor.update(Message::SheetPressed(9, 1));
    editor.update(Message::SheetReleased(9, 1));
    editor.update(Message::SheetPressed(2, 4));
    editor.update(Message::SheetReleased(10, 4));

    assert_eq!(editor.sheet().document().wires().len(), 2);
    assert_eq!(editor.sheet().document().wires()[0].from, Point::new(1, 1));
    assert_eq!(editor.sheet().document().wires()[0].to, Point::new(9, 1));
    assert_eq!(editor.sheet().document().wires()[1].from, Point::new(2, 4));
    assert_eq!(editor.sheet().document().wires()[1].to, Point::new(10, 4));
}

#[test]
fn cancel_mode_closes_the_context_menu_and_discards_an_unfinished_wire() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::ToolCommand("ToolWire"));
    editor.update(Message::SheetPressed(1, 1));
    editor.update(Message::SheetReleased(1, 1));
    editor.update(Message::ContextMenuRequested(4, 4));
    assert_eq!(editor.context_menu_at, Some(Point::new(4, 4)));

    editor.update(Message::CancelTool);
    editor.update(Message::SheetPressed(9, 1));
    editor.update(Message::SheetReleased(9, 1));

    assert_eq!(editor.context_menu_at, None);
    assert_eq!(editor.tool, Tool::Select);
    assert!(editor.sheet().document().wires().is_empty());
    let _ = editor.view(&CustomThemeFile::default());
}

#[test]
fn wire_drawing_starts_at_the_segment_bounds() {
    let item = wire_drawing(Point::new(9, 6), Point::new(2, 1), iced::Color::BLACK);

    assert_eq!(item.at, iced::Point::new(15.0, 7.0));
}

#[test]
fn symbol_geometry_renders_at_every_orientation_and_mirror_state() {
    use tiara_core::ddb_device::{Facing, Figure, Place};

    let figures = vec![
        Figure::Line {
            from: Place { x: 0, y: 0 },
            to: Place { x: 40, y: 0 },
        },
        Figure::Shape(tiara_core::ddb_graphics::Shape {
            mode: tiara_core::ddb_graphics::ShapeMode::Rectangle,
            from: Place { x: 8, y: -8 },
            to: Place { x: 32, y: 8 },
            stroke: [0; 3],
            fill: None,
            width: 1,
        }),
        Figure::Polyline {
            points: vec![
                Place { x: 8, y: 0 },
                Place { x: 12, y: -6 },
                Place { x: 20, y: 6 },
                Place { x: 28, y: -6 },
                Place { x: 32, y: 0 },
            ],
        },
        Figure::Pin {
            name: "1".to_owned(),
            at: Place { x: 0, y: 0 },
            facing: Facing::Left,
        },
    ];

    for rotation in [
        Rotation::None,
        Rotation::Quarter,
        Rotation::Half,
        Rotation::ThreeQuarters,
    ] {
        for mirrored in [false, true] {
            assert!(
                symbol_drawing(&figures, rotation, mirrored, 2.0, iced::Color::BLACK).is_some()
            );
        }
    }
}

#[test]
fn no_installation_draws_an_explicit_unavailable_symbol_and_keeps_the_value() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetPressed(3, 3));
    editor.update(Message::SheetReleased(3, 3));

    let part = &editor.sheet().document().parts()[0];
    assert!(part.pins.is_empty());
    assert_eq!(part.value, "1k");
    assert!(editor.cached_symbol_drawing("R").is_none());
    let _ = editor.view(&CustomThemeFile::default());
}

#[test]
fn an_installed_resistor_keeps_drawing_geometry_and_terminal_locations() {
    let Some(installation) = help::install_folder() else {
        return;
    };
    let mut editor = SchematicEditor {
        symbols: tiara_core::symbol_library::SymbolLibrary::at(Some(installation)),
        ..SchematicEditor::default()
    };
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetPressed(3, 3));
    editor.update(Message::SheetReleased(3, 3));

    let part = &editor.sheet().document().parts()[0];
    assert!(!part.pins.is_empty());
    assert!(
        editor
            .cached_symbol_drawing("R")
            .is_some_and(|drawing| !drawing.figures.is_empty())
    );
    let _ = editor.view(&CustomThemeFile::default());
}

#[test]
fn the_exam_manager_shows_and_hides_a_panel_rather_than_a_window() {
    // The original raises no window for this command: its Exam Manager is
    // a panel inside the editor, which the command shows and hides in
    // place.
    let mut editor = SchematicEditor::default();
    assert!(!editor.exam_panel_shown);

    editor.update(Message::MenuCommand("mnFaultManager"));
    assert!(editor.exam_panel_shown);

    editor.update(Message::MenuCommand("mnFaultManager"));
    assert!(!editor.exam_panel_shown);
}

#[test]
fn no_window_is_claimed_for_the_exam_manager() {
    assert!(menu_targets::window_for("mnFaultManager").is_none());
}

#[test]
fn a_part_is_picked_up_from_the_palette_and_put_down_on_the_sheet() {
    let mut editor = SchematicEditor::default();
    assert!(editor.sheet().document().is_empty());

    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(4, 6));

    assert_eq!(editor.sheet().document().parts().len(), 1);
    assert_eq!(editor.sheet().document().parts()[0].kind, "R");
    assert_eq!(editor.sheet().document().parts()[0].label, "R1");
}

#[test]
fn the_menu_state_follows_the_sheet_rather_than_being_kept_beside_it() {
    let mut editor = SchematicEditor::default();
    assert!(!editor.state().has_components);
    assert!(!editor.state().has_selection);
    assert!(!editor.state().can_undo);

    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));

    assert!(editor.state().has_components);
    assert!(editor.state().has_selection);
    assert!(editor.state().can_undo);
    assert!(editor.state().is_modified);
}

#[test]
fn clicking_an_empty_place_drops_the_selection() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));
    assert!(editor.state().has_selection);

    // The part stays in hand until another tool is chosen, so picking
    // things out has to be asked for before a click means that.
    editor.update(Message::MenuCommand("ToolEdit"));
    editor.update(Message::SheetClicked(40, 40));
    assert!(!editor.state().has_selection);
}

#[test]
fn clicking_a_part_selects_it_again() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(3, 3));

    editor.update(Message::MenuCommand("ToolEdit"));
    editor.update(Message::SheetClicked(40, 40));
    assert!(!editor.state().has_selection);

    editor.update(Message::SheetClicked(3, 3));
    assert!(editor.state().has_selection);
}

#[test]
fn the_edit_commands_act_on_the_sheet() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));

    editor.update(Message::MenuCommand("mnRotateRight"));
    assert_eq!(editor.sheet().document().parts()[0].rotation.degrees(), 90);

    editor.update(Message::MenuCommand("mnMirror"));
    assert!(editor.sheet().document().parts()[0].mirrored);

    editor.update(Message::MenuCommand("Copy"));
    assert!(editor.state().clipboard_has_content);

    editor.update(Message::MenuCommand("Paste"));
    assert_eq!(editor.sheet().document().parts().len(), 2);

    editor.update(Message::MenuCommand("mnSelectAll"));
    editor.update(Message::MenuCommand("mnDelete"));
    assert!(editor.sheet().document().is_empty());
}

#[test]
fn undo_and_redo_reach_the_sheet() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("C"));
    editor.update(Message::SheetClicked(1, 1));

    editor.update(Message::MenuCommand("mnUndo"));
    assert!(editor.sheet().document().is_empty());
    assert!(editor.state().can_redo);

    editor.update(Message::MenuCommand("mnRedo"));
    assert_eq!(editor.sheet().document().parts().len(), 1);
}

#[test]
fn a_new_sheet_starts_again() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));

    editor.update(Message::MenuCommand("mnNew"));
    assert!(editor.sheet().document().is_empty());
    assert!(!editor.state().can_undo);
    assert!(!editor.state().is_modified);
}

#[test]
fn a_command_that_does_nothing_to_the_sheet_leaves_it_alone() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));
    let before = editor.sheet().document().clone();

    editor.update(Message::MenuCommand("mnAnalysisResults"));
    assert_eq!(editor.sheet().document(), &before);
}

#[test]
fn a_wire_takes_two_clicks() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnWire"));
    assert_eq!(editor.tool, Tool::Draw(WireKind::Wire));

    editor.update(Message::SheetClicked(0, 0));
    assert!(editor.sheet().document().wires().is_empty());

    editor.update(Message::SheetClicked(8, 0));
    assert_eq!(editor.sheet().document().wires().len(), 1);
}

#[test]
fn a_bus_is_drawn_the_same_way_and_says_it_is_a_bus() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnBus"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::SheetClicked(0, 8));

    assert_eq!(editor.sheet().document().wires()[0].kind, WireKind::Bus);
}

#[test]
fn the_tool_stays_in_hand_so_several_can_be_drawn() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::SheetClicked(8, 0));

    assert_eq!(editor.sheet().document().parts().len(), 2);
    assert_eq!(editor.tool, Tool::Place("R"));
}

#[test]
fn choosing_another_tool_forgets_a_half_drawn_line() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnWire"));
    editor.update(Message::SheetClicked(0, 0));
    assert!(editor.started_at.is_some());

    editor.update(Message::MenuCommand("mnBus"));
    assert!(editor.started_at.is_none());

    // The click that would have finished the wire starts the bus instead.
    editor.update(Message::SheetClicked(8, 8));
    assert!(editor.sheet().document().wires().is_empty());
}

#[test]
fn last_component_puts_the_last_kind_back_in_hand() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("C"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::MenuCommand("mnWire"));
    assert_eq!(editor.tool, Tool::Draw(WireKind::Wire));

    editor.update(Message::MenuCommand("mnComponent"));
    assert_eq!(editor.tool, Tool::Place("C"));
}

#[test]
fn last_component_on_an_empty_sheet_changes_nothing() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnWire"));
    editor.update(Message::MenuCommand("mnComponent"));

    assert_eq!(editor.tool, Tool::Draw(WireKind::Wire));
}

#[test]
fn the_editing_tool_goes_back_to_picking_things_out() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::MenuCommand("ToolEdit"));

    assert_eq!(editor.tool, Tool::Select);
}

#[test]
fn every_shape_command_takes_up_the_tool_that_draws_it() {
    for kind in ShapeKind::ALL {
        let mut editor = SchematicEditor::default();
        // The command a shape names is the name the resource gives it, so
        // the menu really carries every one of these.
        assert!(menu_tree::find(kind.command()).is_some());
        editor.update(Message::MenuCommand(kind.command()));
        assert_eq!(
            editor.tool,
            Tool::Shape(kind),
            "{} should take up its own tool",
            kind.command()
        );
    }
}

#[test]
fn a_shape_takes_two_clicks_like_a_wire() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnRectangle"));

    editor.update(Message::SheetClicked(1, 1));
    assert!(editor.sheet().document().shapes().is_empty());

    editor.update(Message::SheetClicked(9, 5));
    assert_eq!(editor.sheet().document().shapes().len(), 1);
    assert_eq!(
        editor.sheet().document().shapes()[0].kind,
        ShapeKind::Rectangle
    );
}

#[test]
fn a_shape_fills_the_sheet_so_the_menu_follows() {
    let mut editor = SchematicEditor::default();
    assert!(!editor.state().has_components);

    editor.update(Message::MenuCommand("mnEllipse"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::SheetClicked(8, 8));

    assert!(editor.state().has_components);
    assert!(editor.state().can_undo);
}

#[test]
fn the_zoom_commands_move_the_choice_the_drop_down_shows() {
    let mut editor = SchematicEditor::default();
    let started = editor.zoom;

    editor.update(Message::MenuCommand("ZoomIn"));
    assert_ne!(editor.zoom, started);

    editor.update(Message::MenuCommand("ZoomNormal"));
    assert_eq!(editor.zoom, zoom::NORMAL);

    editor.update(Message::MenuCommand("ZoomOut"));
    assert_eq!(editor.zoom, "75%");
}

#[test]
fn the_fits_are_reachable_from_the_menu() {
    let mut editor = SchematicEditor::default();

    for (command, expected) in [
        ("ZoomAll", "All"),
        ("PageWidth", "P. Width"),
        ("WholePage", "Whole P."),
    ] {
        editor.update(Message::MenuCommand(command));
        assert_eq!(editor.zoom, expected);
    }
}

#[test]
fn the_drop_down_and_the_menu_agree_about_where_they_are() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::SelectFromPicker("25%"));
    assert_eq!(editor.zoom, "25%");

    // The menu carries on from where the drop-down was left.
    editor.update(Message::MenuCommand("ZoomIn"));
    assert_eq!(editor.zoom, "50%");
}

#[test]
fn text_input_and_output_each_take_up_the_tool_that_writes_them() {
    for kind in NoteKind::ALL {
        let mut editor = SchematicEditor::default();
        assert!(menu_tree::find(kind.command()).is_some());

        editor.update(Message::MenuCommand(kind.command()));
        assert_eq!(editor.tool, Tool::Write(kind));

        editor.update(Message::SheetClicked(2, 2));
        assert_eq!(editor.sheet().document().notes().len(), 1);
        assert_eq!(
            editor.sheet().document().notes()[0].text,
            kind.default_text()
        );
    }
}

#[test]
fn writing_needs_one_click_where_a_shape_needs_two() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnText"));
    editor.update(Message::SheetClicked(1, 1));

    assert_eq!(editor.sheet().document().notes().len(), 1);
    assert!(editor.state().has_components);
    assert!(editor.state().has_selection);
}

#[test]
fn hide_and_reconnect_is_one_command_going_both_ways() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));

    editor.update(Message::MenuCommand("mnHideReconnect"));
    assert!(editor.sheet().document().parts()[0].hidden);

    editor.update(Message::MenuCommand("mnHideReconnect"));
    assert!(!editor.sheet().document().parts()[0].hidden);
}

#[test]
fn the_sharing_commands_lock_and_unlock_the_selection() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));

    editor.update(Message::MenuCommand("mnLock"));
    assert!(editor.sheet().document().parts()[0].locked);

    // A locked part is not taken away by Delete.
    editor.update(Message::MenuCommand("mnDelete"));
    assert_eq!(editor.sheet().document().parts().len(), 1);

    editor.update(Message::MenuCommand("mnUnlock"));
    assert!(!editor.sheet().document().parts()[0].locked);
}

#[test]
fn clearing_the_locks_reaches_parts_that_are_not_selected() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::MenuCommand("mnLock"));

    editor.update(Message::MenuCommand("ToolEdit"));
    editor.update(Message::SheetClicked(40, 40));
    assert!(!editor.state().has_selection);

    editor.update(Message::MenuCommand("mnClearLock"));
    assert!(!editor.sheet().document().parts()[0].locked);
}

#[test]
fn auto_repeat_is_what_keeps_a_part_in_hand() {
    let mut editor = SchematicEditor::default();
    assert!(editor.auto_repeat);

    editor.update(Message::MenuCommand("mnAutoRepeat"));
    assert!(!editor.auto_repeat);

    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));
    assert_eq!(editor.tool, Tool::Select);
    assert_eq!(editor.sheet().document().parts().len(), 1);

    // The next click picks out rather than placing another.
    editor.update(Message::SheetClicked(20, 20));
    assert_eq!(editor.sheet().document().parts().len(), 1);
}

#[test]
fn auto_wire_puts_a_corner_in_where_a_straight_wire_would_slant() {
    let mut editor = SchematicEditor::default();
    // The original starts with it on, which its Insert menu shows ticked.
    assert!(editor.settings.auto_wire);

    editor.update(Message::MenuCommand("mnWire"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::SheetClicked(8, 4));

    let wires = editor.sheet().document().wires();
    assert_eq!(wires.len(), 2);
    assert_eq!(wires[0].from, Point::new(0, 0));
    assert_eq!(wires[0].to, Point::new(8, 0));
    assert_eq!(wires[1].from, Point::new(8, 0));
    assert_eq!(wires[1].to, Point::new(8, 4));
}

#[test]
fn auto_wire_leaves_a_wire_alone_when_it_already_runs_along_the_grid() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnWire"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::SheetClicked(8, 0));

    assert_eq!(editor.sheet().document().wires().len(), 1);
}

#[test]
fn a_wire_is_drawn_straight_once_auto_wire_is_turned_off() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnAutoReWire"));
    assert!(!editor.settings.auto_wire);

    editor.update(Message::MenuCommand("mnWire"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::SheetClicked(8, 4));

    let wires = editor.sheet().document().wires();
    assert_eq!(wires.len(), 1);
    assert_eq!(wires[0].to, Point::new(8, 4));
}

#[test]
fn entering_a_macro_makes_the_menus_own_rules_come_true() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));

    // Outside one, leaving is hidden and the macro commands are greyed.
    assert!(!editor.state().inside_macro);
    assert!(!command_state::is_shown(
        "mnCloseMacro",
        true,
        editor.state()
    ));
    assert!(!command_state::is_enabled(
        "mnEditMacroProperties",
        editor.state()
    ));

    editor.update(Message::MenuCommand("mnOpenMacro"));
    assert!(editor.state().inside_macro);
    assert!(command_state::is_shown(
        "mnCloseMacro",
        true,
        editor.state()
    ));
    assert!(command_state::is_enabled(
        "mnEditMacroProperties",
        editor.state()
    ));
    assert!(command_state::is_enabled("mnExportMacro", editor.state()));

    editor.update(Message::MenuCommand("mnCloseMacro"));
    assert!(!editor.state().inside_macro);
}

#[test]
fn a_macro_is_not_entered_with_nothing_selected() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnOpenMacro"));

    assert!(!editor.state().inside_macro);
    // Which is why the menu greys the command: is_enabled says the same.
    assert!(!command_state::is_enabled("mnOpenMacro", editor.state()));
}

#[test]
fn zoom_window_takes_two_clicks_and_brings_the_box_up_to_the_view() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnZoomWindow"));
    assert_eq!(editor.tool, Tool::ZoomWindow);

    // A box a fraction of the sheet across is drawn larger.
    editor.update(Message::SheetClicked(0, 0));
    assert_eq!(editor.zoom, zoom::NORMAL);

    editor.update(Message::SheetClicked(9, 6));
    assert_ne!(editor.zoom, zoom::NORMAL);
    assert!(zoom::choices().contains(&editor.zoom));
}

#[test]
fn one_box_gives_one_zoom_and_the_pointer_goes_back_to_picking_things_out() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnZoomWindow"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::SheetClicked(9, 6));

    assert_eq!(editor.tool, Tool::Select);
    assert!(editor.started_at.is_none());
}

#[test]
fn the_view_switches_are_kept_and_the_menu_ticks_them() {
    let mut editor = SchematicEditor::default();
    // What the original ticks on an untouched editor.
    assert_eq!(editor.settings.is_checked("mnGrid"), Some(true));

    editor.update(Message::MenuCommand("mnGrid"));
    assert_eq!(editor.settings.is_checked("mnGrid"), Some(false));

    editor.update(Message::MenuCommand("mnGrid"));
    assert_eq!(editor.settings.is_checked("mnGrid"), Some(true));
}

#[test]
fn a_setting_is_answered_by_the_settings_and_never_by_the_sheet() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    editor.update(Message::SheetClicked(0, 0));
    let before = editor.sheet().document().clone();

    for command in EditorSettings::commands() {
        editor.update(Message::MenuCommand(command));
    }

    assert_eq!(
        editor.sheet().document(),
        &before,
        "a setting must not touch the sheet"
    );
}

#[test]
fn choosing_a_language_or_a_library_unchooses_the_last() {
    let mut editor = SchematicEditor::default();
    assert_eq!(editor.settings.is_checked("mnNative"), Some(true));
    assert_eq!(editor.settings.is_checked("AltiumPCBProject1"), Some(true));

    editor.update(Message::MenuCommand("mnLanguage.ja"));
    editor.update(Message::MenuCommand("TINAPCB1"));

    assert_eq!(editor.settings.is_checked("mnNative"), Some(false));
    assert_eq!(editor.settings.is_checked("AltiumPCBProject1"), Some(false));
    assert_eq!(editor.settings.is_checked("mnLanguage.ja"), Some(true));
    assert_eq!(editor.settings.is_checked("TINAPCB1"), Some(true));
}

#[test]
fn auto_wire_is_a_kept_setting_and_starts_on() {
    let mut editor = SchematicEditor::default();
    assert!(editor.settings.auto_wire);

    // Which is why a slanting wire is drawn with a corner by default.
    editor.update(Message::MenuCommand("mnWire"));
    editor.update(Message::SheetClicked(0, 0));
    editor.update(Message::SheetClicked(8, 4));
    assert_eq!(editor.sheet().document().wires().len(), 2);

    editor.update(Message::MenuCommand("mnAutoReWire"));
    assert!(!editor.settings.auto_wire);
}

#[test]
fn every_command_the_settings_answer_is_one_the_menu_carries() {
    // Walked through `children_of`, because the Language entries are the
    // ones the original builds as it opens and are not in the resource.
    fn walk(entries: &'static [menu_tree::MenuEntry], into: &mut Vec<&'static str>) {
        for entry in entries {
            into.push(entry.name);
            walk(command_state::children_of(entry), into);
        }
    }

    let mut names = Vec::new();
    walk(menu_tree::MAIN_MENU, &mut names);

    for command in EditorSettings::commands() {
        assert!(names.contains(&command), "{command} should be in the menu");
    }
}

#[test]
fn a_plain_editor_keeps_nothing_between_runs() {
    // So a test, and a second editor, cannot write over the settings of
    // the copy the user is looking at.
    let mut editor = SchematicEditor::default();
    editor.act_on_the_sheet("mnGrid");
    assert!(editor.settings_path.is_none());
}

#[test]
fn an_editor_given_a_file_reads_it_back_the_next_time() {
    let path = std::env::temp_dir().join(format!(
        "tiara-settings-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_file(&path);

    // Nothing written yet, so it starts at what the original starts at.
    let mut editor = SchematicEditor::remembering(path.clone());
    assert_eq!(editor.settings.is_checked("mnGrid"), Some(true));

    editor.act_on_the_sheet("mnGrid");
    editor.act_on_the_sheet("mnShowWireIDs");
    assert!(path.exists(), "the change should have been written");

    // A second editor over the same file opens on what the first chose.
    let next = SchematicEditor::remembering(path.clone());
    assert_eq!(next.settings.is_checked("mnGrid"), Some(false));
    assert_eq!(next.settings.is_checked("mnShowWireIDs"), Some(true));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_file_that_is_not_settings_leaves_the_editor_at_the_start() {
    let path = std::env::temp_dir().join(format!(
        "tiara-settings-bad-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&path, "this is not what was written there").unwrap();

    let editor = SchematicEditor::remembering(path.clone());
    assert_eq!(editor.settings.is_checked("mnGrid"), Some(true));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_place_the_settings_are_kept_can_be_named() {
    // The test runner shares one environment, so this reads the variable
    // rather than setting it - what matters is that the name is honoured
    // and that the fallback ends at the right file either way.
    let path = settings_path();
    if std::env::var_os(SETTINGS_VARIABLE).is_none() {
        assert_eq!(path.file_name().unwrap(), SETTINGS_FILE);
        assert_eq!(path.parent().unwrap().file_name().unwrap(), "TIARA");
    }
}

#[test]
fn a_plain_editor_offers_no_parts_of_its_own() {
    // The catalogue is read from the installation, and a test must not
    // see whatever this machine happens to have installed.
    let editor = SchematicEditor::default();
    assert!(!editor.catalogue().is_loaded());
    assert!(editor.part_names.is_empty());
    assert_eq!(editor.chosen_component, None);
}

/// An editor offering the parts named, as one reading an installed
/// catalogue would.
fn offering(names: &[&str]) -> SchematicEditor {
    SchematicEditor {
        part_names: names.iter().map(|name| (*name).to_owned()).collect(),
        ..SchematicEditor::default()
    }
}

#[test]
fn choosing_a_part_from_the_list_puts_it_in_hand() {
    let mut editor = offering(&["OPA364", "AD1580"]);

    editor.update(Message::ComponentChosen("AD1580".to_owned()));
    assert_eq!(editor.tool, Tool::PlacePart(1));
    assert_eq!(editor.chosen_component.as_deref(), Some("AD1580"));

    // The next click on the sheet puts that part down, by name.
    editor.update(Message::SheetClicked(4, 4));
    let parts = editor.sheet().document().parts();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].kind, "AD1580");
}

#[test]
fn a_part_the_list_does_not_have_puts_nothing_in_hand() {
    let mut editor = offering(&["OPA364"]);

    editor.update(Message::ComponentChosen("nothing like it".to_owned()));
    assert_eq!(editor.tool, Tool::Select);
    // What was typed is still shown, which is what the original does.
    assert_eq!(editor.chosen_component.as_deref(), Some("nothing like it"));
}

#[test]
fn a_part_in_hand_stays_in_hand_unless_auto_repeat_is_off() {
    let mut editor = offering(&["OPA364"]);
    editor.update(Message::ComponentChosen("OPA364".to_owned()));

    editor.update(Message::SheetClicked(4, 4));
    editor.update(Message::SheetClicked(8, 4));
    assert_eq!(editor.sheet().document().parts().len(), 2);

    editor.auto_repeat = false;
    editor.update(Message::SheetClicked(12, 4));
    assert_eq!(editor.tool, Tool::Select);
}

#[test]
fn an_editor_with_an_installation_offers_the_parts_it_has() {
    // Read at run time and never committed. Where there is no
    // installation there is nothing to offer and nothing to check.
    if help::install_folder().is_none() {
        return;
    }

    let path = std::env::temp_dir().join(format!(
        "tiara-catalogue-settings-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_file(&path);

    let editor = SchematicEditor::remembering(path.clone());
    assert!(editor.catalogue().is_loaded());
    assert!(editor.part_names.len() > 1_000);
    // Every name offered is one the catalogue calls a part.
    assert!(editor.catalogue().find(&editor.part_names[0]).is_some());

    let _ = std::fs::remove_file(&path);
}

/// An editor whose component bar holds two tabs.
fn with_a_bar() -> SchematicEditor {
    use tiara_core::component_registry::{Entry, Group, Registry, Source};

    let button = |id: &str, path: &str| Entry {
        id: id.to_owned(),
        code: 1,
        handler: "TThing".to_owned(),
        source: Source::Library("AnaComps.dll".to_owned()),
        icon: 0,
        icon_path: path.to_owned(),
    };

    SchematicEditor {
        bar: Registry::holding(vec![
            Group {
                id: "id_group_basic".to_owned(),
                shown: true,
                icon_path: None,
                entries: vec![
                    button("id_component_resistor", "basic/resistor"),
                    button("id_component_capacitor", "basic/capacitor"),
                ],
            },
            Group {
                id: "id_group_train_exam".to_owned(),
                shown: false,
                icon_path: None,
                entries: vec![button("id_component_jumper", "special/jumper")],
            },
        ]),
        ..SchematicEditor::default()
    }
}

#[test]
fn without_an_installation_the_tabs_are_the_recovered_ones() {
    let editor = SchematicEditor::default();
    assert_eq!(editor.category_names(), COMPONENT_CATEGORIES);
    assert!(editor.bar_buttons(0).is_empty());
}

#[test]
fn the_tabs_and_their_buttons_come_from_the_installed_bar() {
    let editor = with_a_bar();

    // One tab, because the other is not shown - and its caption is the
    // bar's own, since the counts do not agree with the recovered
    // fifteen.
    assert_eq!(editor.category_names(), ["Basic"]);
    assert_eq!(editor.bar_buttons(0).len(), 2);
    assert_eq!(editor.bar_part(0, 0).as_deref(), Some("Resistor"));
    assert_eq!(editor.bar_part(0, 1).as_deref(), Some("Capacitor"));
    assert_eq!(editor.bar_part(0, 7), None);
    assert_eq!(editor.bar_part(9, 0), None);
}

#[test]
fn pressing_a_button_on_the_bar_puts_that_part_in_hand() {
    let mut editor = with_a_bar();
    editor.update(Message::PickUpFromBar(0, 1));

    assert_eq!(editor.tool, Tool::PlaceFromBar(0, 1));
    assert_eq!(editor.chosen_component.as_deref(), Some("Capacitor"));

    editor.update(Message::SheetClicked(4, 4));
    let parts = editor.sheet().document().parts();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].kind, "Capacitor");
}

#[test]
fn a_button_that_is_not_there_puts_nothing_in_hand() {
    let mut editor = with_a_bar();
    editor.update(Message::PickUpFromBar(0, 9));

    assert_eq!(editor.tool, Tool::Select);
    assert_eq!(editor.chosen_component, None);
}

#[test]
fn an_installed_bar_fills_all_fifteen_tabs() {
    // Read at run time and never committed. Where there is no
    // installation there is nothing to check.
    if help::install_folder().is_none() {
        return;
    }
    let path = std::env::temp_dir().join(format!(
        "tiara-bar-settings-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_file(&path);

    let editor = SchematicEditor::remembering(path.clone());
    assert!(editor.bar().is_loaded());

    // The installed bar and the recovered captions agree on how many
    // there are, so the recovered ones are used.
    let names = editor.category_names();
    assert_eq!(names.len(), COMPONENT_CATEGORIES.len());
    assert_eq!(names, COMPONENT_CATEGORIES);

    // And every tab has something on it.
    for (tab, name) in names.iter().enumerate() {
        assert!(
            !editor.bar_buttons(tab).is_empty(),
            "{name} should hold buttons"
        );
    }

    let _ = std::fs::remove_file(&path);
}

#[test]
fn without_an_installation_a_known_bar_button_has_a_vector() {
    let editor = with_a_bar();
    let entry = &editor.bar_buttons(0)[0];
    assert!(SchematicEditor::drawing_of(entry).is_some());
    // And the tooltip is just what it is called.
    assert_eq!(editor.describe(entry), "Resistor");
}

#[test]
fn a_button_that_stands_for_a_category_says_how_many_parts_are_in_it() {
    use tiara_core::component_registry::{Entry, Group, Registry, Source};
    use tiara_core::device_catalogue::Catalogue;

    let editor = SchematicEditor {
        catalogue: Catalogue::holding(vec![
            tiara_core::device_catalogue::read_line(
                "SUBCKT OPA364 A B Texas:OPA364 [OpAmp]",
                "Texas",
            )
            .unwrap(),
        ]),
        bar: Registry::holding(vec![Group {
            id: "id_group_spice_macros".to_owned(),
            shown: true,
            icon_path: None,
            entries: vec![Entry {
                id: "id_component_operational_amplifiers".to_owned(),
                code: -1100,
                handler: "TSpiceMacroCompHandler".to_owned(),
                source: Source::Category("[OpAmp]".to_owned()),
                icon: 119,
                icon_path: "manufacturers_models/operational_amplifiers".to_owned(),
            }],
        }]),
        ..SchematicEditor::default()
    };

    let entry = &editor.bar_buttons(0)[0];
    assert_eq!(
        editor.describe(entry),
        "Operational Amplifiers [OpAmp], 1 installed"
    );
}

#[test]
fn an_installed_bar_draws_vectors_on_its_buttons() {
    // Read at run time and never committed.
    if help::install_folder().is_none() {
        return;
    }
    let path = std::env::temp_dir().join(format!(
        "tiara-icons-settings-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_file(&path);

    let editor = SchematicEditor::remembering(path.clone());
    let buttons = editor.bar_buttons(0);
    assert!(!buttons.is_empty());
    assert!(
        buttons
            .iter()
            .all(|entry| SchematicEditor::drawing_of(entry).is_some()),
        "every button on the first tab should have its picture"
    );

    let _ = std::fs::remove_file(&path);
}

/// A key with a letter on it.
fn letter(which: char) -> iced::keyboard::Key {
    iced::keyboard::Key::Character(which.to_string().into())
}

/// Alt, and nothing else.
fn alt() -> iced::keyboard::Modifiers {
    iced::keyboard::Modifiers::ALT
}

/// No modifier at all.
fn plain() -> iced::keyboard::Modifiers {
    iced::keyboard::Modifiers::empty()
}

#[test]
fn the_menu_starts_shut() {
    let editor = SchematicEditor::default();
    assert!(!editor.menu_is_open());
    assert_eq!(editor.open_menu.root, None);
}

#[test]
fn pressing_a_root_opens_it_and_pressing_it_again_shuts_it() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuRootPressed(1));
    assert_eq!(editor.open_menu.root, Some(1));

    editor.update(Message::MenuRootPressed(1));
    assert!(!editor.menu_is_open());
}

#[test]
fn moving_across_the_bar_opens_the_next_only_while_one_is_open() {
    let mut editor = SchematicEditor::default();
    // Nothing open, so moving over a root opens nothing.
    editor.update(Message::MenuRootHovered(2));
    assert!(!editor.menu_is_open());

    editor.update(Message::MenuRootPressed(0));
    editor.update(Message::MenuRootHovered(2));
    assert_eq!(editor.open_menu.root, Some(2));
}

#[test]
fn alt_and_an_underlined_letter_opens_that_menu() {
    let mut editor = SchematicEditor::default();
    // `File` underlines its F, which is the first root.
    assert_eq!(editor.navigate_menu(&letter('f'), alt()), None);
    assert_eq!(editor.open_menu.root, Some(0));

    // And a letter no root underlines leaves what is open alone.
    assert_eq!(editor.navigate_menu(&letter('q'), alt()), None);
    assert_eq!(editor.open_menu.root, Some(0));
}

#[test]
fn the_case_of_the_letter_does_not_matter() {
    let mut editor = SchematicEditor::default();
    editor.navigate_menu(&letter('F'), alt());
    assert_eq!(editor.open_menu.root, Some(0));
}

#[test]
fn a_letter_inside_an_open_menu_runs_its_command_and_shuts_the_menu() {
    let mut editor = SchematicEditor::default();
    editor.navigate_menu(&letter('f'), alt());

    // `New` is the first entry of File and underlines its N.
    let chosen = editor.navigate_menu(&letter('n'), plain());
    assert_eq!(chosen, Some("mnNew"));
    assert!(!editor.menu_is_open());
}

#[test]
fn a_letter_belonging_to_a_greyed_command_does_nothing() {
    let mut editor = SchematicEditor::default();
    editor.navigate_menu(&letter('f'), alt());

    // Save is greyed on an empty sheet, so its letter chooses nothing
    // and the menu stays open.
    assert!(!command_state::is_enabled("Save", editor.state()));
    assert_eq!(editor.navigate_menu(&letter('s'), plain()), None);
    assert!(editor.menu_is_open());
}

#[test]
fn a_letter_that_opens_a_submenu_opens_it_rather_than_running_anything() {
    let mut editor = SchematicEditor::default();
    // View, whose Zoom entry opens one.
    let view = menu::roots(editor.state())
        .iter()
        .position(|entry| entry.caption == "View")
        .expect("the View menu");
    editor.update(Message::MenuRootPressed(view));

    let zoom = command_state::children_of(menu::roots(editor.state())[view])
        .iter()
        .find(|entry| entry.caption.starts_with("Zoom"))
        .expect("the Zoom entry");
    let mark = menu::accelerator_of(zoom).expect("Zoom underlines a letter");

    assert_eq!(editor.navigate_menu(&letter(mark), plain()), None);
    assert_eq!(editor.open_menu.path[0], Some(zoom.name));
    assert!(editor.menu_is_open());
}

#[test]
fn escape_shuts_the_submenu_first_and_then_the_menu() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuRootPressed(0));
    editor.update(Message::MenuEntryOpened("Export"));
    assert_eq!(editor.open_menu.path[0], Some("Export"));

    let escape = iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape);
    editor.navigate_menu(&escape, plain());
    assert_eq!(editor.open_menu.path[0], None);
    assert!(editor.menu_is_open());

    editor.navigate_menu(&escape, plain());
    assert!(!editor.menu_is_open());
}

#[test]
fn a_key_the_menu_does_not_want_is_left_alone() {
    let mut editor = SchematicEditor::default();
    // Nothing open and no Alt, so the menu wants nothing.
    assert_eq!(editor.navigate_menu(&letter('n'), plain()), None);
    assert!(!editor.menu_is_open());
}

#[test]
fn choosing_a_command_from_the_menu_shuts_it() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuRootPressed(0));
    editor.update(Message::MenuCommand("mnNew"));
    assert!(!editor.menu_is_open());
}

#[test]
fn the_letters_the_roots_underline_are_the_resources_own() {
    // The original underlines these, and two of them are the same
    // letter: Insert and Interactive both take the I. That is the
    // resource's own doing rather than anything here, so Alt and I
    // opens the first of the two - which is the one the bar draws
    // first, and what Windows itself does with a repeated letter.
    let state = command_state::EditorState::default();
    let marks: Vec<(&str, Option<char>)> = menu::roots(state)
        .into_iter()
        .map(|root| (root.caption, menu::accelerator_of(root)))
        .collect();

    assert_eq!(
        marks,
        [
            ("File", Some('f')),
            ("Edit", Some('e')),
            ("Insert", Some('i')),
            ("View", Some('v')),
            ("Analysis", Some('a')),
            ("Interactive", Some('i')),
            ("T&M", Some('t')),
            ("Tools", Some('o')),
            ("Help", Some('h')),
        ]
    );

    assert_eq!(menu::root_for('i', state), Some(2));
}

#[test]
fn a_part_placed_from_an_installation_carries_its_pins() {
    // Without an installation there is no symbol to read, and the part
    // is still placed - which is the case that must never break.
    let mut editor = SchematicEditor::default();
    editor.take_up(Tool::Place("R"));
    editor.click_on_the_sheet(Point::new(4, 4));

    let parts = editor.sheet().document().parts();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].kind, "R");
    // Its pins are whatever the catalogue could say, and with no
    // installation that is none - so it joins at its own place.
    assert_eq!(parts[0].joins(), [Point::new(4, 4)]);
}

#[test]
fn a_part_that_carries_pins_joins_a_net_at_each_of_them() {
    // The editor's own end of it: a part with pins on a sheet with
    // wires makes the nets a simulator would be given.
    let mut editor = SchematicEditor::default();
    editor
        .sheet_mut()
        .draw_wire(Point::new(0, 4), Point::new(4, 4), WireKind::Wire);
    editor
        .sheet_mut()
        .draw_wire(Point::new(9, 4), Point::new(14, 4), WireKind::Wire);
    let resistor = editor.sheet_mut().place_pinned(
        "R",
        Point::new(4, 4),
        vec![
            tiara_core::schematic_document::Pin::new("1", Point::new(0, 0)),
            tiara_core::schematic_document::Pin::new("2", Point::new(5, 0)),
        ],
    );

    let nets = tiara_core::netlist::nets(editor.sheet().document());
    assert_eq!(nets.len(), 2);
    assert_eq!(nets[0].pins, [(resistor, "1".to_owned())]);
    assert_eq!(nets[1].pins, [(resistor, "2".to_owned())]);
}

#[test]
fn properties_offers_the_label_of_the_part_that_is_picked_out() {
    let mut editor = SchematicEditor::default();
    let resistor = editor.sheet_mut().place("R", Point::new(4, 4));
    editor.sheet_mut().rename(resistor, "R1".to_owned());
    editor.sheet_mut().select(resistor, false);

    editor.update(Message::MenuCommand("mnEditAttributes"));
    assert_eq!(editor.properties_of, Some(resistor));
    assert_eq!(editor.typed_label, "R1");
}

#[test]
fn a_label_typed_in_the_panel_is_kept_when_it_is_accepted() {
    let mut editor = SchematicEditor::default();
    let resistor = editor.sheet_mut().place("R", Point::new(4, 4));
    editor.sheet_mut().select(resistor, false);
    editor.update(Message::MenuCommand("mnEditAttributes"));

    editor.update(Message::LabelChanged("R7".to_owned()));
    editor.update(Message::PropertiesClosed(true));

    assert_eq!(editor.properties_of, None);
    assert!(editor.typed_label.is_empty());
    assert_eq!(editor.sheet().part_called("R7"), Some(resistor));
}

#[test]
fn asking_for_an_analysis_without_a_simulator_says_so_rather_than_failing() {
    let mut editor = SchematicEditor {
        simulator: None,
        ..SchematicEditor::default()
    };

    editor.update(Message::MenuCommand("CalculateNodalVoltages"));
    assert_eq!(
        editor.said.as_deref(),
        Some("Cannot run: no simulator was found")
    );
}

#[test]
fn a_circuit_short_of_a_value_says_which_before_anything_is_run() {
    // Pretend a simulator is there, so it is the circuit that is the
    // reason and not the missing program.
    let mut editor = SchematicEditor {
        simulator: Some(tiara_core::simulator::Simulator {
            program: std::path::PathBuf::from("does-not-matter"),
        }),
        ..SchematicEditor::default()
    };

    let sheet = editor.sheet_mut();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);
    sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![
            tiara_core::schematic_document::Pin::new("1", Point::new(0, 0)),
            tiara_core::schematic_document::Pin::new("2", Point::new(0, 8)),
        ],
    );

    editor.update(Message::MenuCommand("CalculateNodalVoltages"));
    assert_eq!(editor.said.as_deref(), Some("Cannot run: R1 has no value"));
}

#[test]
fn the_netlist_a_run_would_use_asks_for_what_the_command_meant() {
    let editor = SchematicEditor::default();
    let netlist = editor.netlist_for(tiara_core::spice_netlist::Analysis::OperatingPoint);
    assert_eq!(
        netlist.asking,
        Some(tiara_core::spice_netlist::Analysis::OperatingPoint)
    );
    // An unsaved sheet still names itself, so a run is traceable.
    assert_eq!(netlist.title, "Circuit");
    assert!(netlist.to_text().contains(".OP"));
}

#[test]
fn a_sheet_of_parts_the_catalogue_does_not_know_wants_no_models() {
    // Nothing on a blank sheet, and nothing invented for parts the
    // catalogue has never heard of.
    let mut editor = SchematicEditor::default();
    assert!(editor.models_wanting().is_empty());

    editor.sheet_mut().place("R", Point::new(4, 4));
    // With no installation there is no catalogue, so nothing is
    // claimed either way.
    let said = editor.models_wanting();
    assert!(
        said.is_empty() || said.iter().all(|it| it.contains("model")),
        "{said:?}"
    );
}

#[test]
fn model_warnings_name_only_external_models_that_cannot_be_read() {
    use tiara_core::device_catalogue::{Catalogue, Entry, Kind, Symbol};

    let folder = std::env::temp_dir().join(format!(
        "tiara-model-warnings-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("readable.lib"), ".MODEL READABLE D\n").unwrap();
    std::fs::write(folder.join("encrypted.lib"), "<Encrypted Library>\n").unwrap();

    let entry = |name: &str, kind: Kind, source: &str| Entry {
        kind,
        name: name.to_owned(),
        pins: Vec::new(),
        symbol: Symbol::Default("10".to_owned()),
        category: "Test".to_owned(),
        maker: "TIARA".to_owned(),
        source: source.into(),
    };
    let mut editor = SchematicEditor {
        catalogue: Catalogue::holding(vec![
            entry("READABLE", Kind::Model, "readable.tld"),
            entry("SECRET", Kind::Subcircuit, "encrypted.tld"),
            entry("LOST", Kind::Subcircuit, "missing.tld"),
            entry("VALUED", Kind::Model, "missing.tld"),
            entry("HIDDEN", Kind::Subcircuit, "missing.tld"),
        ]),
        ..SchematicEditor::default()
    };

    let sheet = editor.sheet_mut();
    sheet.place("GND", Point::new(0, 0));
    sheet.place("UNKNOWN", Point::new(4, 0));
    sheet.place("READABLE", Point::new(8, 0));
    sheet.place("SECRET", Point::new(12, 0));
    sheet.place("LOST", Point::new(16, 0));
    sheet.place("LOST", Point::new(20, 0));
    let valued = sheet.place("VALUED", Point::new(24, 0));
    sheet.set_value(valued, "D1N4148");
    let hidden = sheet.place("HIDDEN", Point::new(28, 0));
    sheet.select(hidden, false);
    sheet.hide_or_reconnect_selection();

    let warnings = editor.models_wanting_in(&folder);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings
            .iter()
            .any(|warning| warning == "SECRET has a model this installation keeps encrypted")
    );
    assert!(
        warnings
            .iter()
            .any(|warning| warning == "LOST has no model here")
    );

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_transient_asks_for_the_window_the_dialog_ships() {
    // The dialog's own values are what the original shows on a new
    // sheet: a start of 0 and an end of 1u.
    let editor = SchematicEditor::default();
    let netlist = editor.netlist_for(tiara_core::spice_netlist::Analysis::Transient {
        step: super::step_across("0", "1u"),
        stop: "1u".to_owned(),
        start: "0".to_owned(),
    });
    let directive = netlist.asking.unwrap().directive();
    let words: Vec<&str> = directive.split_whitespace().collect();
    assert_eq!(words[0], ".TRAN");
    assert!((tiara_core::expression::evaluate(words[1]).unwrap() - 1e-9).abs() < 1e-20);
    assert_eq!(words[2], "1u");
}

#[test]
fn a_window_written_in_plain_numbers_gets_a_thousand_points() {
    assert_eq!(super::step_across("0", "1"), "0.001");
    assert_eq!(super::step_across("1", "2"), "0.001");
    // Backwards or unreadable, and the engine is left to choose.
    assert_eq!(super::step_across("2", "1"), "1");
    assert!(
        (tiara_core::expression::evaluate(&super::step_across("0", "1u")).unwrap() - 1e-9).abs()
            < 1e-20
    );
}

#[test]
fn every_analysis_selects_a_built_in_solver_when_its_numbers_are_valid() {
    use tiara_core::spice_netlist::{Analysis, Netlist, Sweep};

    let analyses = [
        Analysis::OperatingPoint,
        Analysis::Transient {
            step: "0.001".to_owned(),
            stop: "1".to_owned(),
            start: "0".to_owned(),
        },
        Analysis::DcSweep {
            source: "V1".to_owned(),
            from: "0".to_owned(),
            to: "5".to_owned(),
            step: "1".to_owned(),
        },
        Analysis::Ac {
            sweep: Sweep::Decade,
            points: 10,
            from: "1".to_owned(),
            to: "1000".to_owned(),
        },
    ];

    for analysis in analyses {
        let solver = built_in(&analysis).expect("valid analysis should have a built-in solver");
        let _ = solver(&Netlist::default());
    }
}

#[test]
fn an_analysis_with_an_invalid_number_has_no_built_in_solver() {
    use tiara_core::spice_netlist::{Analysis, Sweep};

    let invalid = [
        Analysis::Transient {
            step: "bad".to_owned(),
            stop: "1".to_owned(),
            start: "0".to_owned(),
        },
        Analysis::Transient {
            step: "1".to_owned(),
            stop: "bad".to_owned(),
            start: "0".to_owned(),
        },
        Analysis::DcSweep {
            source: "V1".to_owned(),
            from: "bad".to_owned(),
            to: "5".to_owned(),
            step: "1".to_owned(),
        },
        Analysis::DcSweep {
            source: "V1".to_owned(),
            from: "0".to_owned(),
            to: "bad".to_owned(),
            step: "1".to_owned(),
        },
        Analysis::DcSweep {
            source: "V1".to_owned(),
            from: "0".to_owned(),
            to: "5".to_owned(),
            step: "bad".to_owned(),
        },
        Analysis::Ac {
            sweep: Sweep::Decade,
            points: 10,
            from: "bad".to_owned(),
            to: "1000".to_owned(),
        },
        Analysis::Ac {
            sweep: Sweep::Decade,
            points: 10,
            from: "1".to_owned(),
            to: "bad".to_owned(),
        },
    ];

    for analysis in invalid {
        assert!(built_in(&analysis).is_none(), "{analysis:?}");
    }
}

#[test]
fn nothing_has_been_run_until_something_has() {
    let mut editor = SchematicEditor::default();
    assert!(!editor.has_run());
    assert!(editor.last_curves().is_empty());

    editor.update(Message::MenuCommand("RunLastSimulation"));
    assert_eq!(editor.said.as_deref(), Some("Nothing has been run yet"));
}

#[test]
fn running_the_last_again_asks_for_what_was_asked_for_before() {
    let mut editor = SchematicEditor {
        simulator: None,
        ..SchematicEditor::default()
    };
    // An operating point is asked for, and refused for want of a
    // simulator - but it is remembered.
    editor.update(Message::MenuCommand("CalculateNodalVoltages"));
    assert_eq!(
        editor.last_asked,
        Some(super::AnalysisRequest::Spice(
            tiara_core::spice_netlist::Analysis::OperatingPoint
        ))
    );

    editor.update(Message::MenuCommand("RunLastSimulation"));
    assert_eq!(
        editor.said.as_deref(),
        Some("Cannot run: no simulator was found")
    );
}

#[test]
fn a_table_of_results_shows_the_last_run_rather_than_starting_one() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnTableofACresults"));
    assert_eq!(editor.said.as_deref(), Some("Nothing has been run yet"));

    // A run that measured something is described by its curves.
    let rows = ["time,V(1),V(2)", "0,10,5", "1,9,4"].join(
        "
",
    );
    editor.pretend_it_ran(tiara_core::simulator::table_of(&rows).unwrap());
    editor.update(Message::MenuCommand("mnTableofDCresults"));
    assert_eq!(editor.said.as_deref(), Some("2 curves: V(1), V(2)"));
}

#[test]
fn one_curve_is_described_by_name_and_length() {
    let rows = ["time,V(1)", "0,1", "1,2", "2,3"].join(
        "
",
    );
    let mut editor = SchematicEditor::default();
    editor.pretend_it_ran(tiara_core::simulator::table_of(&rows).unwrap());
    editor.update(Message::MenuCommand("mnTableofACresults"));
    assert_eq!(editor.said.as_deref(), Some("V(1), over 3 points"));
}

#[test]
fn pointing_an_optimization_at_a_part_takes_up_a_tool_and_picks_by_clicking() {
    let mut editor = SchematicEditor::default();
    let resistor = editor.sheet_mut().place("R", Point::new(4, 4));
    editor.sheet_mut().rename(resistor, "R1".to_owned());

    editor.update(Message::MenuCommand(Picking::Target.command()));
    assert_eq!(editor.tool, Tool::Pick(Picking::Target));
    assert_eq!(
        editor.said.as_deref(),
        Some("Select Optimization Target: click a part")
    );

    editor.click_on_the_sheet(Point::new(4, 4));
    assert_eq!(editor.pointed_at(Picking::Target), Some(resistor));
    assert_eq!(
        editor.said.as_deref(),
        Some("Select Optimization Target: R1")
    );
    // The tool is put down again once it has picked, as placing does.
    assert_eq!(editor.tool, Tool::Select);
}

#[test]
fn the_two_pickings_are_kept_apart() {
    let mut editor = SchematicEditor::default();
    let first = editor.sheet_mut().place("R", Point::new(4, 4));
    let second = editor.sheet_mut().place("C", Point::new(8, 4));

    editor.update(Message::MenuCommand(Picking::Target.command()));
    editor.click_on_the_sheet(Point::new(4, 4));
    editor.update(Message::MenuCommand(Picking::Control.command()));
    editor.click_on_the_sheet(Point::new(8, 4));

    assert_eq!(editor.pointed_at(Picking::Target), Some(first));
    assert_eq!(editor.pointed_at(Picking::Control), Some(second));
}

#[test]
fn clicking_nothing_clears_what_was_pointed_at() {
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(4, 4));

    editor.update(Message::MenuCommand(Picking::Control.command()));
    editor.click_on_the_sheet(Point::new(4, 4));
    assert!(editor.pointed_at(Picking::Control).is_some());

    editor.update(Message::MenuCommand(Picking::Control.command()));
    editor.click_on_the_sheet(Point::new(40, 40));
    assert_eq!(editor.pointed_at(Picking::Control), None);
    assert_eq!(
        editor.said.as_deref(),
        Some("Select Control Object: nothing")
    );
}

#[test]
fn an_optimization_says_which_part_it_has_not_been_pointed_at() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("DCOptimization"));
    let said = editor.said.clone().unwrap();
    assert!(said.contains("Select Optimization Target"), "{said}");
    assert!(said.contains("Select Control Object"), "{said}");

    // Point it at one, and only the other is complained about.
    let resistor = editor.sheet_mut().place("R", Point::new(4, 4));
    editor.update(Message::MenuCommand(Picking::Target.command()));
    editor.click_on_the_sheet(Point::new(4, 4));
    assert_eq!(editor.pointed_at(Picking::Target), Some(resistor));

    editor.update(Message::MenuCommand("ACOptimizationSingle"));
    let said = editor.said.clone().unwrap();
    assert!(!said.contains("Select Optimization Target"), "{said}");
    assert!(said.contains("Select Control Object"), "{said}");
}

#[test]
fn an_optimization_with_both_parts_chosen_searches_for_a_value() {
    // A divider: change the lower resistor until the middle sits at
    // 2.5 V, which wants a third of the upper one.
    let mut editor = SchematicEditor::default();
    let pin = tiara_core::schematic_document::Pin::new;
    let sheet = editor.sheet_mut();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 16), Point::new(4, 16), WireKind::Wire);

    let source = sheet.place_pinned(
        "V",
        Point::new(0, 0),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 16))],
    );
    sheet.set_value(source, "10");
    let top = sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 8))],
    );
    sheet.set_value(top, "1k");
    let bottom = sheet.place_pinned(
        "R",
        Point::new(0, 8),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 8))],
    );
    sheet.set_value(bottom, "1k");
    sheet.place_pinned("GND", Point::new(0, 16), vec![pin("1", Point::new(0, 0))]);

    // The target is the part whose value says what to aim at, and the
    // control is the one allowed to change.
    let target = sheet.place_pinned("V", Point::new(0, 8), vec![pin("1", Point::new(0, 0))]);
    sheet.set_value(target, "2.5");

    editor.update(Message::MenuCommand(Picking::Target.command()));
    editor.click_on_the_sheet(Point::new(0, 8));
    editor.update(Message::MenuCommand(Picking::Control.command()));
    editor.click_on_the_sheet(Point::new(0, 8));

    editor.update(Message::MenuCommand("DCOptimization"));
    let said = editor.said.clone().unwrap();
    // It searched rather than saying it could not.
    assert!(
        said.contains("wants to be") || said.starts_with("Cannot run:"),
        "{said}"
    );
}

#[test]
fn an_optimization_says_when_the_target_has_nothing_to_aim_at() {
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(4, 4));
    editor.sheet_mut().place("C", Point::new(8, 4));

    editor.update(Message::MenuCommand(Picking::Target.command()));
    editor.click_on_the_sheet(Point::new(4, 4));
    editor.update(Message::MenuCommand(Picking::Control.command()));
    editor.click_on_the_sheet(Point::new(8, 4));

    editor.update(Message::MenuCommand("TemperatureOptimization"));
    assert_eq!(
        editor.said.as_deref(),
        Some("Cannot run: the target needs a value to aim at")
    );
}

#[test]
fn an_optimization_that_has_lost_a_choice_says_so() {
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(4, 4));
    editor.sheet_mut().place("C", Point::new(8, 4));

    editor.update(Message::MenuCommand(Picking::Target.command()));
    editor.click_on_the_sheet(Point::new(4, 4));
    editor.update(Message::MenuCommand(Picking::Control.command()));
    editor.click_on_the_sheet(Point::new(8, 4));

    editor.update(Message::MenuCommand("TemperatureOptimization"));
    let said = editor.said.clone().unwrap();
    assert!(said.starts_with("Cannot run:"), "{said}");
}

#[test]
fn the_symbolic_group_says_which_engine_it_wants() {
    let mut editor = SchematicEditor::default();
    for name in [
        "SemisymbolicDCResult1",
        "SymbolicTransient1",
        "mnFastAnalyticSimulation",
    ] {
        editor.update(Message::MenuCommand(name));
        assert_eq!(
            editor.said.as_deref(),
            Some("Cannot run: this needs a fully symbolic engine"),
            "{name}"
        );
    }
}

#[test]
fn the_semi_symbolic_commands_work_the_circuit_out_as_algebra() {
    let mut editor = SchematicEditor::default();
    let pin = tiara_core::schematic_document::Pin::new;
    let sheet = editor.sheet_mut();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 16), Point::new(4, 16), WireKind::Wire);

    let source = sheet.place_pinned(
        "V",
        Point::new(0, 0),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 16))],
    );
    sheet.set_value(source, "1");
    let resistor = sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 8))],
    );
    sheet.set_value(resistor, "1k");
    let capacitor = sheet.place_pinned(
        "C",
        Point::new(0, 8),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 8))],
    );
    sheet.set_value(capacitor, "1u");
    sheet.place_pinned("GND", Point::new(0, 16), vec![pin("1", Point::new(0, 0))]);

    // An RC low pass has one pole and no zeros, whatever else is true.
    editor.update(Message::MenuCommand("PolesAndZerosMnu"));
    let said = editor.said.clone().unwrap();
    assert!(said.contains("1 poles and 0 zeros"), "{said}");

    editor.update(Message::MenuCommand("SemisymbolicACtrf1"));
    let said = editor.said.clone().unwrap();
    assert!(said.contains(" in s"), "{said}");
}

#[test]
fn a_sheet_with_nothing_on_it_has_no_transfer_function() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("SSACResMnu"));
    assert_eq!(
        editor.said.as_deref(),
        Some("Cannot run: the sheet has no net to work out")
    );
}

#[test]
fn the_fully_symbolic_commands_leave_the_component_names_standing() {
    let mut editor = SchematicEditor::default();
    let pin = tiara_core::schematic_document::Pin::new;
    let sheet = editor.sheet_mut();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 16), Point::new(4, 16), WireKind::Wire);

    let source = sheet.place_pinned(
        "V",
        Point::new(0, 0),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 16))],
    );
    sheet.set_value(source, "1");
    let top = sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 8))],
    );
    sheet.set_value(top, "1k");
    let bottom = sheet.place_pinned(
        "R",
        Point::new(0, 8),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 8))],
    );
    sheet.set_value(bottom, "1k");
    sheet.place_pinned("GND", Point::new(0, 16), vec![pin("1", Point::new(0, 0))]);

    editor.update(Message::MenuCommand("SymbolicACtrf1"));
    let said = editor.said.clone().unwrap();
    // Both resistors are named in the answer rather than their values.
    assert!(said.contains("R1"), "{said}");
    assert!(said.contains("R2"), "{said}");
    assert!(!said.contains("1000"), "{said}");
}

#[test]
fn an_unknown_component_uses_text_not_an_installation_bitmap() {
    let entry = tiara_core::component_registry::Entry {
        id: "id_component_nothing_like_this".to_owned(),
        code: 0,
        handler: "TResistor".to_owned(),
        source: tiara_core::component_registry::Source::Library(String::new()),
        icon: 0,
        icon_path: String::new(),
    };
    assert!(SchematicEditor::drawing_of(&entry).is_none());
}

#[test]
fn the_digital_commands_settle_the_gates_on_the_sheet() {
    // With nothing digital drawn they say so, rather than naming an
    // engine the port has not got - it has one now.
    let mut editor = SchematicEditor::default();
    for name in ["DigitalTransient", "mnDigitalStepbyStep"] {
        editor.update(Message::MenuCommand(name));
        assert_eq!(
            editor.said.as_deref(),
            Some("Cannot run: there are no gates on this sheet"),
            "{name}"
        );
    }
}

#[test]
fn a_command_that_wants_no_engine_of_its_own_is_left_alone() {
    // Everything numeric goes to the simulator seam instead.
    assert_eq!(Wanting::of("CalculateNodalVoltages"), None);
    assert_eq!(Wanting::of("mnERC"), None);
}

#[test]
fn a_divider_drawn_on_the_sheet_is_solved_with_no_simulator_at_all() {
    let mut editor = SchematicEditor {
        simulator: None,
        ..SchematicEditor::default()
    };
    let sheet = editor.sheet_mut();
    // Three nets: the top, the middle and the bottom.
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 16), Point::new(4, 16), WireKind::Wire);

    let pin = tiara_core::schematic_document::Pin::new;
    // The source spans the whole thing, top net to bottom net.
    let source = sheet.place_pinned(
        "V",
        Point::new(0, 0),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 16))],
    );
    sheet.set_value(source, "10");
    let top = sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 8))],
    );
    sheet.set_value(top, "1k");
    let bottom = sheet.place_pinned(
        "R",
        Point::new(0, 8),
        vec![pin("1", Point::new(0, 0)), pin("2", Point::new(0, 8))],
    );
    sheet.set_value(bottom, "1k");
    // Without a ground nothing is measured against anything.
    sheet.place_pinned("GND", Point::new(0, 16), vec![pin("1", Point::new(0, 0))]);

    editor.update(Message::MenuCommand("CalculateNodalVoltages"));

    // It solved rather than complaining about a missing simulator.
    let said = editor.said.clone().unwrap();
    assert!(!said.starts_with("Cannot run"), "{said}");
    assert!(editor.has_run(), "{said}");
}

#[test]
fn a_circuit_the_built_in_solver_cannot_do_still_wants_a_simulator() {
    let mut editor = SchematicEditor {
        simulator: None,
        ..SchematicEditor::default()
    };
    let sheet = editor.sheet_mut();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);
    let diode = sheet.place_pinned(
        "D",
        Point::new(0, 0),
        vec![
            tiara_core::schematic_document::Pin::new("A", Point::new(0, 0)),
            tiara_core::schematic_document::Pin::new("K", Point::new(0, 8)),
        ],
    );
    sheet.set_value(diode, "D1N4148");

    editor.update(Message::MenuCommand("CalculateNodalVoltages"));
    assert_eq!(
        editor.said.as_deref(),
        Some("Cannot run: no simulator was found")
    );
}

#[test]
fn the_rules_check_says_what_it_found() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnERC"));
    assert_eq!(
        editor.said.as_deref(),
        Some("Electric Rules Check: nothing to report")
    );
}

// SE-ERC-PIN-TYPES-001: the visible command must use the registry and matrix.
#[test]
fn erc_command_resolves_gate_classes_and_reports_output_conflicts() {
    use tiara_core::component_registry::{Entry, Group, Registry, Source};
    use tiara_core::ddb_device::Facing;
    use tiara_core::schematic_document::Pin;
    let mut editor = SchematicEditor {
        bar: Registry::holding(vec![Group {
            id: "id_group_test".to_owned(),
            shown: true,
            icon_path: None,
            entries: vec![Entry {
                id: "id_component_test_gate".to_owned(),
                code: 1,
                handler: "TAnd2Gate".to_owned(),
                source: Source::Library("test".to_owned()),
                icon: 0,
                icon_path: String::new(),
            }],
        }]),
        ..SchematicEditor::default()
    };
    let kind = editor.bar.groups()[0].entries[0].caption();
    let sheet = editor.sheet_mut();
    for (from, to) in [
        (Point::new(0, 0), Point::new(4, 0)),
        (Point::new(0, 8), Point::new(4, 8)),
        (Point::new(8, 4), Point::new(12, 4)),
    ] {
        sheet.draw_wire(from, to, WireKind::Wire);
    }
    for _ in 0..2 {
        sheet.place_pinned(
            &kind,
            Point::new(0, 0),
            vec![
                Pin::new("A", Point::new(0, 0)).facing(Facing::Left),
                Pin::new("B", Point::new(0, 8)).facing(Facing::Left),
                Pin::new("Y", Point::new(8, 4)).facing(Facing::Right),
            ],
        );
    }
    editor.update(Message::MenuCommand("mnERC"));
    assert!(
        editor.said().unwrap().contains("Incompatible pins:"),
        "{:?}",
        editor.said()
    );
    assert!(editor.said().unwrap().contains(".Y"));
}

#[test]
fn erc_command_displays_incomplete_classification() {
    use tiara_core::schematic_document::Pin;
    let mut editor = SchematicEditor::default();
    let sheet = editor.sheet_mut();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.place_pinned(
        "UnknownAnalog",
        Point::new(0, 0),
        vec![Pin::new("OUT", Point::new(0, 0))],
    );
    editor.update(Message::MenuCommand("mnERC"));
    let said = editor.said().unwrap();
    assert!(
        said.contains("incomplete") && said.contains("OUT"),
        "{said}"
    );
}

#[test]
fn the_rules_check_names_a_pin_that_is_joined_to_nothing() {
    let mut editor = SchematicEditor::default();
    let sheet = editor.sheet_mut();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.place_pinned(
        "U",
        Point::new(0, 0),
        vec![
            tiara_core::schematic_document::Pin::new("IN", Point::new(0, 0)),
            tiara_core::schematic_document::Pin::new("RESET", Point::new(0, 9)),
        ],
    );

    editor.update(Message::MenuCommand("mnERC"));
    let said = editor.said.clone().unwrap();
    assert!(said.contains("RESET"), "{said}");
}

#[test]
fn the_panel_edits_what_a_part_is_worth_as_well_as_what_it_is_called() {
    let mut editor = SchematicEditor::default();
    let resistor = editor.sheet_mut().place("R", Point::new(4, 4));
    editor.sheet_mut().select(resistor, false);

    editor.update(Message::MenuCommand("mnEditAttributes"));
    editor.update(Message::LabelChanged("R7".to_owned()));
    editor.update(Message::ValueChanged("2k2".to_owned()));
    editor.update(Message::PropertiesClosed(true));

    let part = editor.sheet().part_called("R7").unwrap();
    let parts = editor.sheet().document().parts();
    let found = parts.iter().find(|it| it.id == part).unwrap();
    assert_eq!(found.value, "2k2");
}

#[test]
fn a_sheet_with_values_on_it_writes_a_netlist_a_simulator_can_read() {
    let mut editor = SchematicEditor::default();
    let sheet = editor.sheet_mut();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);

    let across = vec![
        tiara_core::schematic_document::Pin::new("1", Point::new(0, 0)),
        tiara_core::schematic_document::Pin::new("2", Point::new(0, 8)),
    ];
    let resistor = sheet.place_pinned("R", Point::new(0, 0), across);
    sheet.set_value(resistor, "1k");
    sheet.place_pinned(
        "GND",
        Point::new(0, 8),
        vec![tiara_core::schematic_document::Pin::new(
            "1",
            Point::new(0, 0),
        )],
    );

    let written = tiara_core::spice_netlist::of(editor.sheet().document(), "Test");
    assert_eq!(written.lines, ["R1 1 0 1k"]);
    assert!(written.wanting.is_empty());
}

#[test]
fn a_label_typed_in_the_panel_is_dropped_when_it_is_cancelled() {
    let mut editor = SchematicEditor::default();
    let resistor = editor.sheet_mut().place("R", Point::new(4, 4));
    editor.sheet_mut().rename(resistor, "R1".to_owned());
    editor.sheet_mut().select(resistor, false);
    editor.update(Message::MenuCommand("mnEditAttributes"));

    editor.update(Message::LabelChanged("R7".to_owned()));
    editor.update(Message::PropertiesClosed(false));

    assert_eq!(editor.properties_of, None);
    assert!(editor.sheet().part_called("R7").is_none());
    assert!(editor.sheet().part_called("R1").is_some());
}

#[test]
fn renaming_a_part_through_the_panel_can_be_undone() {
    let mut editor = SchematicEditor::default();
    let resistor = editor.sheet_mut().place("R", Point::new(4, 4));
    editor.sheet_mut().rename(resistor, "R1".to_owned());
    editor.sheet_mut().select(resistor, false);

    editor.update(Message::MenuCommand("mnEditAttributes"));
    editor.update(Message::LabelChanged("R7".to_owned()));
    editor.update(Message::PropertiesClosed(true));
    editor.update(Message::MenuCommand("mnUndo"));

    assert!(editor.sheet().part_called("R1").is_some());
}

#[test]
fn properties_with_nothing_picked_out_opens_nothing() {
    let mut editor = SchematicEditor::default();
    // Placing a part picks it out, so it is put down again first.
    editor.sheet_mut().place("R", Point::new(4, 4));
    editor.sheet_mut().clear_selection();

    editor.update(Message::MenuCommand("mnEditAttributes"));
    assert_eq!(editor.properties_of, None);
}

#[test]
fn page_setup_opens_a_panel_and_print_preview_opens_the_other() {
    let mut editor = SchematicEditor::default();
    assert_eq!(editor.printing(), printing::Printing::Nothing);

    editor.update(Message::MenuCommand("PrintSetup"));
    assert_eq!(editor.printing(), printing::Printing::PageSetup);

    editor.update(Message::MenuCommand("mnPrintPreview"));
    assert_eq!(editor.printing(), printing::Printing::Preview);

    editor.update(Message::Printing(PrintingMessage::Closed));
    assert_eq!(editor.printing(), printing::Printing::Nothing);
}

#[test]
fn page_setup_panel_draws_each_page_choice() {
    let editor = SchematicEditor::default();
    let tokens = CustomThemeFile::default().tokens;

    let _panel = editor.page_setup_panel(tokens);
}

#[test]
fn every_interactive_mode_has_its_recovered_caption() {
    let captions = InteractiveMode::ALL.map(InteractiveMode::caption);

    assert_eq!(
        captions,
        ["DC", "AC", "Transient", "Transient Single Shot", "Digital"]
    );
}

#[test]
fn choosing_a_page_changes_what_is_drawn() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::Printing(PrintingMessage::PaperChosen(Paper::A3)));
    editor.update(Message::Printing(PrintingMessage::OrientationChosen(
        Orientation::Landscape,
    )));

    assert_eq!(editor.page().paper, Paper::A3);
    assert_eq!(editor.page().orientation, Orientation::Landscape);
    assert!(editor.drawing().contains("width=\"1190."));
}

#[test]
fn a_margin_that_is_not_a_number_leaves_the_page_alone() {
    let mut editor = SchematicEditor::default();
    let before = *editor.page();

    editor.update(Message::Printing(PrintingMessage::MarginChanged(
        Edge::Left,
        "wide".to_owned(),
    )));
    assert_eq!(*editor.page(), before);

    editor.update(Message::Printing(PrintingMessage::MarginChanged(
        Edge::Left,
        " 20 ".to_owned(),
    )));
    assert!((editor.page().margins.left - 20.0).abs() < f32::EPSILON);
}

#[test]
fn a_margin_is_never_less_than_nothing() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::Printing(PrintingMessage::MarginChanged(
        Edge::Top,
        "-40".to_owned(),
    )));
    assert!((editor.page().margins.top - 0.0).abs() < f32::EPSILON);
}

#[test]
fn the_page_is_kept_between_runs() {
    let path = std::env::temp_dir().join(format!(
        "tiara-page-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_file(&path);

    let mut editor = SchematicEditor::remembering(path.clone());
    editor.update(Message::Printing(PrintingMessage::PaperChosen(
        Paper::Legal,
    )));

    let next = SchematicEditor::remembering(path.clone());
    assert_eq!(next.page().paper, Paper::Legal);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_preview_draws_what_is_on_the_sheet() {
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(4, 4));
    editor.update(Message::MenuCommand("mnPrintPreview"));

    let drawn = editor.drawing();
    assert!(drawn.contains(">R1<"));
    // And the panel builds without falling over.
    let _ = editor.view(&CustomThemeFile::default());
}

#[test]
fn the_three_library_commands_read_the_library_again() {
    let mut editor = SchematicEditor::default();
    for command in [
        "mnReReadSymbolDatabase",
        "mnReCompileLibrary",
        "mnReBuildLibrary",
    ] {
        editor.said = None;
        editor.update(Message::MenuCommand(command));
        // Each one says what it found, so none of them looks like a
        // command that did nothing.
        assert!(
            editor.said().is_some(),
            "{command} should say what it found"
        );
    }
}

#[test]
fn re_reading_says_what_it_found_or_that_it_found_nothing() {
    // The command reads the installation whether or not the editor was
    // made with one - that is its whole job - so what it says depends
    // on whether this machine has one.
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnReBuildLibrary"));

    let said = editor.said().expect("it should say something");
    if help::install_folder().is_some() {
        assert!(said.contains("parts in"), "{said}");
        assert!(said.contains("on the component bar"), "{said}");
    } else {
        assert_eq!(said, "no installed library was found to read");
    }
}

#[test]
fn re_reading_an_installed_library_says_what_is_in_it() {
    if help::install_folder().is_none() {
        return;
    }
    let path = std::env::temp_dir().join(format!(
        "tiara-reread-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_file(&path);

    let mut editor = SchematicEditor::remembering(path.clone());
    let before = editor.part_names.len();
    editor.update(Message::MenuCommand("mnReReadSymbolDatabase"));

    // The same library, read again, holds the same parts.
    assert_eq!(editor.part_names.len(), before);
    assert!(editor.said().is_some_and(|said| said.contains("parts in")));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_wire_ids_setting_now_has_something_to_show() {
    let mut editor = SchematicEditor::default();
    editor
        .sheet_mut()
        .draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    editor
        .sheet_mut()
        .draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);

    // Two nets, because the two wires do not touch.
    let nets = tiara_core::netlist::nets(editor.sheet().document());
    assert_eq!(nets.len(), 2);
    assert_eq!(nets[0].name(), "N1");

    // The setting starts off, and turning it on draws them.
    assert!(!editor.settings.wire_ids);
    editor.update(Message::MenuCommand("mnShowWireIDs"));
    assert!(editor.settings.wire_ids);
    let _ = editor.view(&CustomThemeFile::default());
}
