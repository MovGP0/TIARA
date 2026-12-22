use super::*;

fn ready() -> CommandContext {
    CommandContext {
        editing_allowed: true,
        selection: SelectionKind::Schematic,
        code_editor_has_selection: false,
        edit_commands_available: true,
        view_has_selection: true,
        view_has_single_selection: true,
        command_running: false,
        editor_busy: false,
        simulation_running: false,
        text_editor_focused: false,
        document_protected: false,
        can_undo: true,
        can_redo: true,
        can_repeat_command: true,
        clipboard: ClipboardFormats {
            registered_schematic: true,
            ..ClipboardFormats::default()
        },
    }
}

#[test]
fn the_standard_clipboard_formats_are_the_windows_numbers() {
    assert_eq!(CF_TEXT, 1);
    assert_eq!(CF_BITMAP, 2);
    assert_eq!(CF_METAFILEPICT, 3);
    assert_eq!(CF_ENHMETAFILE, 14);
}

#[test]
fn an_empty_selection_counts_as_a_schematic_one() {
    assert!(SelectionKind::Empty.is_schematic());
    assert!(SelectionKind::Schematic.is_schematic());
    assert!(!SelectionKind::Code.is_schematic());
    assert!(!SelectionKind::Other.is_schematic());
}

#[test]
fn the_selection_rules_agree_when_everything_is_ready() {
    let context = ready();
    assert!(selection_command_enabled(context));
    assert!(readonly_selection_command_enabled(context));
    assert!(schematic_selection_command_enabled(context));
    assert!(single_selection_command_enabled(context));
}

#[test]
fn an_armed_tool_blocks_the_commands_that_would_change_the_selection() {
    let context = CommandContext {
        command_running: true,
        ..ready()
    };

    assert!(!selection_command_enabled(context));
    assert!(!readonly_selection_command_enabled(context));
    assert!(schematic_selection_command_enabled(context));
    assert!(single_selection_command_enabled(context));
}

#[test]
fn a_locked_editor_still_offers_the_read_only_commands() {
    let context = CommandContext {
        editing_allowed: false,
        ..ready()
    };

    assert!(!selection_command_enabled(context));
    assert!(readonly_selection_command_enabled(context));
    assert!(!schematic_selection_command_enabled(context));
}

#[test]
fn a_code_editor_selection_overrides_the_schematics_own_state() {
    let context = CommandContext {
        selection: SelectionKind::Code,
        code_editor_has_selection: true,
        editing_allowed: false,
        view_has_selection: false,
        command_running: true,
        ..ready()
    };

    assert!(selection_command_enabled(context));
    assert!(readonly_selection_command_enabled(context));
    assert!(!schematic_selection_command_enabled(context));
}

#[test]
fn a_code_selection_without_its_own_selection_overrides_nothing() {
    let context = CommandContext {
        selection: SelectionKind::Code,
        code_editor_has_selection: false,
        view_has_selection: false,
        ..ready()
    };

    assert!(!selection_command_enabled(context));
    assert!(!readonly_selection_command_enabled(context));
}

#[test]
fn the_master_gate_withdraws_every_selection_rule_at_once() {
    let context = CommandContext {
        edit_commands_available: false,
        ..ready()
    };

    assert!(!context.anything_selected());
    assert!(!context.single_selection());
    assert!(!selection_command_enabled(context));
    assert!(!readonly_selection_command_enabled(context));
    assert!(!schematic_selection_command_enabled(context));
    assert!(!single_selection_command_enabled(context));
}

#[test]
fn a_multiple_selection_keeps_only_the_single_object_rule_out() {
    let context = CommandContext {
        view_has_single_selection: false,
        ..ready()
    };

    assert!(schematic_selection_command_enabled(context));
    assert!(!single_selection_command_enabled(context));
}

#[test]
fn paste_accepts_any_of_the_six_recovered_formats() {
    for clipboard in [
        ClipboardFormats {
            registered_schematic: true,
            ..ClipboardFormats::default()
        },
        ClipboardFormats {
            registered_secondary: true,
            ..ClipboardFormats::default()
        },
        ClipboardFormats {
            text: true,
            ..ClipboardFormats::default()
        },
        ClipboardFormats {
            enhanced_metafile: true,
            ..ClipboardFormats::default()
        },
        ClipboardFormats {
            metafile: true,
            ..ClipboardFormats::default()
        },
        ClipboardFormats {
            bitmap: true,
            ..ClipboardFormats::default()
        },
    ] {
        assert!(clipboard.any_pasteable());
        assert!(paste_enabled(CommandContext {
            clipboard,
            ..ready()
        }));
    }

    assert!(!ClipboardFormats::default().any_pasteable());
    assert!(!paste_enabled(CommandContext {
        clipboard: ClipboardFormats::default(),
        ..ready()
    }));
}

#[test]
fn paste_needs_no_selection_only_the_master_gate() {
    let context = CommandContext {
        view_has_selection: false,
        view_has_single_selection: false,
        ..ready()
    };
    assert!(paste_enabled(context));

    assert!(!paste_enabled(CommandContext {
        edit_commands_available: false,
        ..context
    }));
}

#[test]
fn a_focused_text_editor_takes_paste_away_from_the_schematic() {
    let context = CommandContext {
        text_editor_focused: true,
        ..ready()
    };

    // The schematic path stands aside, and the fall-back path does not
    // apply because the selection is still a schematic one.
    assert!(!paste_enabled(context));
}

#[test]
fn a_code_selection_pastes_on_text_alone() {
    let context = CommandContext {
        selection: SelectionKind::Code,
        editing_allowed: false,
        command_running: true,
        text_editor_focused: true,
        clipboard: ClipboardFormats {
            text: true,
            ..ClipboardFormats::default()
        },
        ..ready()
    };
    assert!(paste_enabled(context));

    // A circuit on the clipboard is no use to the code editor.
    assert!(!paste_enabled(CommandContext {
        clipboard: ClipboardFormats {
            registered_schematic: true,
            ..ClipboardFormats::default()
        },
        ..context
    }));
}

#[test]
fn the_clipboard_commands_follow_whichever_editor_has_the_focus() {
    let schematic = ready();
    assert!(focused_clipboard_command_enabled(schematic));
    assert!(schematic_clipboard_command_enabled(schematic));

    let typing = CommandContext {
        text_editor_focused: true,
        ..ready()
    };
    assert!(!focused_clipboard_command_enabled(typing));
    assert!(!schematic_clipboard_command_enabled(typing));

    let code = CommandContext {
        selection: SelectionKind::Code,
        text_editor_focused: true,
        command_running: true,
        ..ready()
    };
    assert!(focused_clipboard_command_enabled(code));
    assert!(!schematic_clipboard_command_enabled(code));
}

#[test]
fn a_running_simulation_leaves_the_text_editor_its_commands() {
    let live = CommandContext {
        simulation_running: true,
        ..ready()
    };
    assert!(!simulation_command_enabled(live));

    assert!(simulation_command_enabled(CommandContext {
        text_editor_focused: true,
        ..live
    }));
}

#[test]
fn history_goes_grey_during_an_analysis() {
    let busy = CommandContext {
        editor_busy: true,
        ..ready()
    };
    assert!(!undo_enabled(busy));
    assert!(!redo_enabled(busy));

    assert!(undo_enabled(ready()));
    assert!(redo_enabled(ready()));
}

#[test]
fn history_follows_each_direction_independently() {
    let context = CommandContext {
        can_redo: false,
        ..ready()
    };

    assert!(undo_enabled(context));
    assert!(!redo_enabled(context));
}

#[test]
fn an_armed_tool_greys_the_history_too() {
    let context = CommandContext {
        command_running: true,
        ..ready()
    };

    assert!(!undo_enabled(context));
    assert!(!redo_enabled(context));
}

#[test]
fn units_and_tolerance_both_hang_off_the_values_flag() {
    let on = label_annotation_states(true, true, true);
    assert!(on.units_enabled);
    assert!(on.tolerance_enabled);

    let off = label_annotation_states(false, true, true);
    assert!(!off.units_enabled);
    assert!(!off.tolerance_enabled);
    // The ticks still report their own flags while the entries are grey.
    assert!(off.units_checked);
    assert!(off.tolerance_checked);
}

#[test]
fn a_protected_document_takes_paste_away_after_the_rules_allowed_it() {
    let context = ready();
    assert!(paste_enabled(context));

    let states = decide_command_states(CommandContext {
        document_protected: true,
        ..context
    });
    assert!(states.protected_override);
    assert!(!states.paste);
    // The selection rules are untouched by the override.
    assert!(states.selection_commands);
}

#[test]
fn a_refused_edit_guard_disables_the_whole_editable_set() {
    let states = decide_command_states(CommandContext {
        editing_allowed: false,
        ..ready()
    });

    assert!(states.blanket_disable);
    assert!(!states.selection_commands);
    assert!(!states.readonly_selection_commands);
    assert!(!states.schematic_selection_commands);
    assert!(!states.single_selection_commands);
    assert!(!states.armed_selection_command);
    assert!(!states.paste);
    assert!(!states.undo);
    assert!(!states.redo);
}

#[test]
fn the_blanket_disable_beats_a_code_editor_selection() {
    // The read-only rule would otherwise survive a locked editor.
    let states = decide_command_states(CommandContext {
        editing_allowed: false,
        selection: SelectionKind::Code,
        code_editor_has_selection: true,
        ..ready()
    });

    assert!(!states.readonly_selection_commands);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Apply(CommandStates),
    Checks,
    Unavailable,
    RunningCommand,
    Status,
}

#[derive(Debug, Default)]
struct Editor {
    context: Option<CommandContext>,
    flags: (bool, bool, bool),
    steps: Vec<Step>,
}

impl CommandStateHost for Editor {
    fn context(&mut self) -> Option<CommandContext> {
        self.context
    }

    fn label_annotation_flags(&mut self) -> (bool, bool, bool) {
        self.flags
    }

    fn apply(&mut self, states: CommandStates) {
        self.steps.push(Step::Apply(states));
    }

    fn refresh_independent_check_marks(&mut self) {
        self.steps.push(Step::Checks);
    }

    fn disable_unavailable_commands(&mut self) {
        self.steps.push(Step::Unavailable);
    }

    fn refresh_running_command(&mut self) {
        self.steps.push(Step::RunningCommand);
    }

    fn refresh_status(&mut self) {
        self.steps.push(Step::Status);
    }
}

#[test]
fn a_missing_view_ends_the_pass_before_anything_is_touched() {
    let mut host = Editor::default();

    assert_eq!(refresh_command_states(&mut host), None);
    assert!(host.steps.is_empty());
}

#[test]
fn the_pass_runs_every_stage_in_the_recovered_order() {
    let mut host = Editor {
        context: Some(ready()),
        flags: (true, true, false),
        ..Editor::default()
    };

    let states = refresh_command_states(&mut host).expect("the guards pass");

    assert_eq!(states.labels, label_annotation_states(true, true, false));
    assert_eq!(
        host.steps,
        [
            Step::Apply(states),
            Step::Checks,
            Step::Unavailable,
            Step::RunningCommand,
            Step::Status,
        ]
    );
}

#[test]
fn the_unavailable_commands_are_disabled_after_every_rule() {
    let mut host = Editor {
        context: Some(ready()),
        ..Editor::default()
    };

    refresh_command_states(&mut host);

    let unavailable = host
        .steps
        .iter()
        .position(|step| *step == Step::Unavailable)
        .expect("the unavailable pass runs");
    let applied = host
        .steps
        .iter()
        .position(|step| matches!(step, Step::Apply(_)))
        .expect("the rules are applied");

    assert!(unavailable > applied);
}
