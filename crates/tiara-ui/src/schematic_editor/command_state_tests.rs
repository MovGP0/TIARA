use super::{EditorState, is_enabled, is_shown};

fn empty() -> EditorState {
    EditorState::default()
}

fn drawn() -> EditorState {
    EditorState {
        has_components: true,
        ..EditorState::default()
    }
}

fn selected() -> EditorState {
    EditorState {
        has_selection: true,
        ..EditorState::default()
    }
}

#[test]
fn an_empty_document_cannot_be_saved_or_printed() {
    // Which is what the original greys with a new, untouched schematic.
    for name in [
        "Save",
        "SaveAs",
        "mnSaveAll",
        "PrintSetup",
        "mnPrintPreview",
        "Print",
    ] {
        assert!(!is_enabled(name, empty()), "{name} should be greyed");
    }
}

#[test]
fn a_drawn_document_can_be() {
    for name in [
        "Save",
        "SaveAs",
        "mnSaveAll",
        "PrintSetup",
        "mnPrintPreview",
        "Print",
    ] {
        assert!(is_enabled(name, drawn()), "{name} should be offered");
    }
}

#[test]
fn the_export_and_import_groups_are_greyed_but_not_their_members() {
    assert!(!is_enabled("Export", empty()));
    assert!(!is_enabled("Import", empty()));
    for name in [
        "ExportNetlist",
        "ExportWMF",
        "PCBAuto1",
        "ExportAltiumSchematic",
        "ExportXML",
        "ImportXML",
        "ImportUserLibs",
        "ImportIbis",
        "mnLTSpiceImport",
    ] {
        assert!(
            is_enabled(name, empty()),
            "{name} is offered by the original even on an empty sheet"
        );
    }

    // Five members of the Import group are greyed all the same, and
    // not because the sheet is empty: they do nothing in the original
    // and the port has no reader for them either. See the rule above.
    for name in [
        "ImportTINA",
        "ImportPalmtopCircuit",
        "ImportPSpice",
        "ImportEDIF",
        "ImportDigit",
    ] {
        assert!(!is_enabled(name, empty()));
        assert!(!is_enabled(name, drawn()));
    }
}

#[test]
fn entering_a_macro_needs_a_selection() {
    assert!(!is_enabled("mnOpenMacro", empty()));
    assert!(is_enabled("mnOpenMacro", selected()));
}

#[test]
fn the_commands_that_act_on_a_selection_need_one() {
    for name in [
        "Cut",
        "Copy",
        "mnDelete",
        "mnRotateLeft",
        "mnRotateRight",
        "mnMirror",
        "mnEditAttributes",
        "mnEditSymbol",
        "mnLock",
        "mnUnlock",
        "mnClearLock",
        "mnArrange",
    ] {
        assert!(!is_enabled(name, empty()), "{name} should be greyed");
        assert!(is_enabled(name, selected()), "{name} should be offered");
    }
}

#[test]
fn built_in_analysis_is_offered_for_a_circuit_without_an_external_simulator() {
    let without = EditorState {
        has_components: true,
        ..EditorState::default()
    };
    let with = EditorState {
        has_components: true,
        has_a_simulator: true,
        ..EditorState::default()
    };

    for name in [
        "CalculateNodalVoltages",
        "CalculateOperatingPoint",
        "ACTransferCharateristic",
        "DCTransferCharacteristic",
        "TemperatureAnalysis1",
        "DigitalTransient",
        "mnDigitalStepbyStep",
        "SteadyStateSolver",
        "mnStartInteractive",
    ] {
        assert!(
            is_enabled(name, without),
            "{name} has a built-in solver or a named refusal"
        );
        assert!(!is_enabled(name, empty()), "{name} needs a circuit");
        assert!(is_enabled(name, with), "{name} should be offered");
        // Still shown, as the original shows it: greyed is not hidden.
        assert!(is_shown(name, true, without), "{name} should be shown");
    }
}

#[test]
fn choosing_an_interactive_mode_needs_no_simulator_because_it_runs_nothing() {
    // The five share one handler in the original, which stores the menu
    // item's Tag; only `Start` begins anything.
    let nothing = empty();
    for name in [
        "mnIntAC",
        "mnIntDC",
        "mnIntTransient",
        "mnIntTransientSingleShot",
        "mnIntDigital",
    ] {
        assert!(is_enabled(name, nothing), "{name} chooses a mode");
    }
    assert!(!is_enabled("mnStartInteractive", nothing));
}

#[test]
fn the_rules_check_needs_no_simulator_because_it_solves_nothing() {
    // A rules check is about how a circuit is drawn, not what it does.
    let drawn_only = EditorState {
        has_components: true,
        ..EditorState::default()
    };
    assert!(is_enabled("mnERC", drawn_only));
}

#[test]
fn the_breadboard_view_is_never_offered_because_it_is_another_program() {
    // FUN_01ca13b0 launches pcbviewer.exe and sends it NewBreadBoard
    // and BreadBoardComplete; the port does not launch it, so neither
    // command is ever offered, whatever is on the sheet.
    for name in ["mnBreadBoardViewNew", "mnBreadBoardViewContinue"] {
        assert!(!is_enabled(name, empty()), "{name} should be greyed");
        assert!(!is_enabled(name, drawn()), "{name} should still be greyed");
        assert!(
            !is_enabled(name, selected()),
            "{name} should still be greyed"
        );
        // And it is still offered in the menu, as the original offers
        // it: greyed is not hidden.
        assert!(
            is_shown(name, true, empty()),
            "{name} should still be shown"
        );
    }
}

#[test]
fn arranging_greys_the_group_and_leaves_its_members_alone() {
    // The original greys `Arrange` itself and offers all four of these,
    // which only shows once the group is opened.
    assert!(!is_enabled("mnArrange", empty()));
    for name in [
        "mnBringToFront",
        "mnSendToBack",
        "mnBringForward",
        "mnSendBackward",
    ] {
        assert!(is_enabled(name, empty()), "{name} should be offered");
    }
}

#[test]
fn pasting_follows_the_clipboard_and_not_the_sheet() {
    assert!(!is_enabled("Paste", empty()));
    assert!(!is_enabled("Paste", selected()));

    let copied = EditorState {
        clipboard_has_content: true,
        ..EditorState::default()
    };
    assert!(is_enabled("Paste", copied));
}

#[test]
fn there_is_no_page_to_fit_to_until_something_is_drawn() {
    for name in ["PageWidth", "WholePage"] {
        assert!(!is_enabled(name, empty()), "{name} should be greyed");
        assert!(is_enabled(name, drawn()), "{name} should be offered");
    }
    // The other zoom steps are offered either way.
    for name in ["ZoomNormal", "ZoomAll", "ZoomIn", "ZoomOut"] {
        assert!(is_enabled(name, empty()), "{name} should be offered");
    }
}

#[test]
fn there_is_nothing_to_repeat_until_something_has_been_run() {
    assert!(!is_enabled("RunLastSimulation", empty()));

    let ran = EditorState {
        has_run_a_simulation: true,
        ..EditorState::default()
    };
    assert!(is_enabled("RunLastSimulation", ran));
}

#[test]
fn the_macro_commands_need_a_macro() {
    let inside = EditorState {
        inside_macro: true,
        ..EditorState::default()
    };
    for name in ["mnEditMacroProperties", "mnExportMacro"] {
        assert!(!is_enabled(name, empty()), "{name} should be greyed");
        assert!(is_enabled(name, inside), "{name} should be offered");
    }
}

#[test]
fn the_history_commands_follow_the_history() {
    assert!(!is_enabled("mnUndo", empty()));
    assert!(!is_enabled("mnRedo", empty()));

    let history = EditorState {
        can_undo: true,
        can_redo: true,
        ..EditorState::default()
    };
    assert!(is_enabled("mnUndo", history));
    assert!(is_enabled("mnRedo", history));
}

#[test]
fn the_card_commands_need_a_card() {
    let card = EditorState {
        has_hardware: true,
        ..EditorState::default()
    };
    for name in ["mnOpenTestcard", "mnCloseTestcard", "mnConfigFPGA"] {
        assert!(!is_enabled(name, empty()), "{name} should be greyed");
        assert!(is_enabled(name, card), "{name} should be offered");
    }
}

#[test]
fn leaving_a_macro_is_hidden_until_one_is_entered() {
    assert!(!is_shown("mnCloseMacro", true, empty()));

    let inside = EditorState {
        inside_macro: true,
        ..EditorState::default()
    };
    assert!(is_shown("mnCloseMacro", true, inside));
}

#[test]
fn the_two_instruments_the_original_withholds_stay_hidden() {
    for name in ["DCPowerSupply", "ParameterAnalyzer"] {
        assert!(!is_shown(name, true, empty()), "{name} should be hidden");
        assert!(!is_shown(name, true, drawn()), "{name} should stay hidden");
    }
}

#[test]
fn the_entries_the_original_shows_though_the_resource_hides_them() {
    for name in ["mnLanguage", "mn2DView"] {
        assert!(is_shown(name, false, empty()), "{name} should be shown");
    }
}

#[test]
fn the_entries_the_original_hides_though_the_resource_shows_them() {
    for name in [
        "mn3DView",
        "mnNodeNumbers",
        "mnChangeBitmap",
        "HelponSchematicEditor1",
    ] {
        assert!(!is_shown(name, true, empty()), "{name} should be hidden");
    }
}

#[test]
fn everything_else_follows_the_resource() {
    for name in ["mnNew", "Open", "mnClose", "mnExit", "Oscilloscope"] {
        assert!(is_shown(name, true, empty()), "{name} should be shown");
        assert!(!is_shown(name, false, empty()), "{name} should be hidden");
    }
}

#[test]
fn everything_else_is_offered() {
    for name in [
        "mnNew",
        "Open",
        "mnClose",
        "mnExit",
        "ListofMaterials1",
        "Oscilloscope",
        "mnSelectAll",
        "mnReconciliate",
    ] {
        assert!(is_enabled(name, empty()), "{name} should be offered");
    }
}

#[test]
fn the_cloud_commands_are_not_offered_at_all() {
    // Taken out on purpose: they talk to DesignSoft's subscription
    // service, which this port has no account with. The recovered menu
    // still records them, which is why the resource is asked and the
    // answer is still no.
    for command in [
        "mnCloud",
        "mnLoginToCloud",
        "mnLogoutFromCloud",
        "mnUploadToCloud",
        "mnDownloadFromCloud",
        "mnOpenFileFromWeb",
    ] {
        assert!(
            !is_shown(command, true, empty()),
            "{command} should not be drawn"
        );
    }
}

#[test]
fn the_help_commands_wait_for_an_installation_to_read_the_help_from() {
    let none = empty();
    assert!(!is_enabled("Contents", none));
    assert!(!is_enabled("HelpOnComponents", none));

    let installed = EditorState {
        has_help: true,
        ..empty()
    };
    assert!(is_enabled("Contents", installed));
    assert!(is_enabled("HelpOnComponents", installed));

    // Nothing else follows the help.
    assert!(is_enabled("mnNew", none));
}

#[test]
fn the_command_whose_handler_is_a_stub_is_never_offered() {
    // The original greys it whatever state it is in, because there is
    // nothing behind it in that build - and this port has no AI
    // assistant either. Nothing the editor does turns it on.
    for state in [empty(), drawn()] {
        assert!(!is_enabled("mnAIAssistant", state));
    }
    // It is still drawn, greyed, where the resource draws it.
    assert!(is_shown("mnAIAssistant", true, empty()));
}

#[test]
fn the_netlist_editor_is_offered_because_this_port_has_one() {
    // The original greys it: that build ships its handler as a stub.
    // This port is not that build - it has a Netlist Editor window - so
    // it offers the command and opens it. A deliberate departure, and
    // the one place the port is more than the original here.
    for state in [empty(), drawn()] {
        assert!(is_enabled("mnSPiceEditor", state));
    }
    assert!(is_shown("mnSPiceEditor", true, empty()));
}

#[test]
fn the_imports_that_do_nothing_are_not_offered() {
    // Five of the six import commands are stubs in the original and
    // the port has no reader for their formats, so it greys them
    // rather than offer a command that does nothing.
    for command in [
        "ImportTINA",
        "ImportPalmtopCircuit",
        "ImportPSpice",
        "ImportEDIF",
        "ImportDigit",
    ] {
        for state in [empty(), drawn()] {
            assert!(!is_enabled(command, state), "{command} should be greyed");
        }
        // They are still drawn, greyed, where the resource draws them.
        assert!(is_shown(command, true, empty()));
    }

    // The sixth reads a file the port now reads, so it is offered.
    assert!(is_enabled("mnLTSpiceImport", drawn()));
}
