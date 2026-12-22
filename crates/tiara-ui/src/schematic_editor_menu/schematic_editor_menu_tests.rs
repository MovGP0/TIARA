use super::*;

#[derive(Debug, Default)]
struct RepaintHost {
    repaints: usize,
}

impl RedrawHost for RepaintHost {
    fn repaint_canvas(&mut self) {
        self.repaints += 1;
    }
}

#[test]
fn redraw_only_repaints() {
    let mut host = RepaintHost::default();

    redraw_editor(&mut host);

    assert_eq!(host.repaints, 1);
}

#[test]
fn every_inert_command_really_does_nothing() {
    for command in [
        InertCommand::PrintSetup,
        InertCommand::Print,
        InertCommand::PrintPreview,
        InertCommand::SpiceEditor,
        InertCommand::ImportTina,
        InertCommand::ImportPalmtopCircuit,
        InertCommand::ImportPSpice,
        InertCommand::ImportEdif,
        InertCommand::Save,
        InertCommand::SaveAs,
        InertCommand::OpenTestcard,
        InertCommand::AnalysisMenu,
        InertCommand::EditorActivated,
        InertCommand::ImportLogicConverter,
        InertCommand::CheckForUpdates,
        InertCommand::AiAssistant,
    ] {
        run_inert_command(command);
    }
}

#[derive(Debug, Default)]
struct HelpHost {
    resolved: Vec<PathBuf>,
    shown: Vec<(u32, PathBuf)>,
}

impl EditorHelpHost for HelpHost {
    fn resolve_localized_help(&mut self, base_path: &Path) -> PathBuf {
        self.resolved.push(base_path.to_path_buf());
        base_path.with_extension("de.chm")
    }

    fn show_help_context(&mut self, context: u32, help_file: &Path) {
        self.shown.push((context, help_file.to_path_buf()));
    }
}

#[test]
fn editor_help_resolves_the_localized_file_and_uses_the_fixed_context() {
    let mut host = HelpHost::default();

    let resolved = open_editor_help(Path::new(r"C:\TINA\HELP"), &mut host);

    assert_eq!(host.resolved, [Path::new(r"C:\TINA\HELP").join(HELP_FILE)]);
    assert_eq!(host.shown, [(EDITOR_HELP_CONTEXT, resolved)]);
}

#[derive(Debug, Default)]
struct CancelHost {
    cancels: usize,
}

impl EditorCancelHost for CancelHost {
    fn cancel_current_operation(&mut self) {
        self.cancels += 1;
    }
}

#[test]
fn the_popup_cancel_forwards_to_the_shared_command() {
    let mut host = CancelHost::default();

    cancel_current_operation(&mut host);

    assert_eq!(host.cancels, 1);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ViewStep {
    Mode(ViewMode),
    Repaint,
}

#[derive(Debug, Default)]
struct ViewHost {
    steps: Vec<ViewStep>,
}

impl ViewModeHost for ViewHost {
    fn set_view_mode(&mut self, mode: ViewMode) {
        self.steps.push(ViewStep::Mode(mode));
    }

    fn repaint_editor(&mut self) {
        self.steps.push(ViewStep::Repaint);
    }
}

#[test]
fn both_view_commands_set_their_mode_and_always_repaint() {
    let mut host = ViewHost::default();

    set_view_mode(ViewMode::PageLayout, &mut host);
    set_view_mode(ViewMode::PageLayout, &mut host);
    set_view_mode(ViewMode::Normal, &mut host);

    assert_eq!(
        host.steps,
        [
            ViewStep::Mode(ViewMode::PageLayout),
            ViewStep::Repaint,
            ViewStep::Mode(ViewMode::PageLayout),
            ViewStep::Repaint,
            ViewStep::Mode(ViewMode::Normal),
            ViewStep::Repaint,
        ]
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum HistoryStep {
    Scripted(HistoryDirection),
    Apply(HistoryDirection),
    Repaint,
}

#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools)]
struct HistoryHost {
    scripting: bool,
    blocked: bool,
    available: bool,
    busy: bool,
    steps: Vec<HistoryStep>,
}

impl EditorHistoryHost for HistoryHost {
    fn scripting_active(&mut self) -> bool {
        self.scripting
    }

    fn run_scripted_history(&mut self, direction: HistoryDirection) {
        self.steps.push(HistoryStep::Scripted(direction));
    }

    fn editing_blocked(&mut self) -> bool {
        self.blocked
    }

    fn history_available(&mut self, _direction: HistoryDirection) -> bool {
        self.available
    }

    fn editor_busy(&mut self) -> bool {
        self.busy
    }

    fn apply_history(&mut self, direction: HistoryDirection) {
        self.steps.push(HistoryStep::Apply(direction));
    }

    fn repaint_editor(&mut self) {
        self.steps.push(HistoryStep::Repaint);
    }
}

#[test]
fn the_two_directions_log_their_own_script_calls() {
    assert_eq!(HistoryDirection::Undo.script_call(), "Undo()");
    assert_eq!(HistoryDirection::Redo.script_call(), "Redo()");
}

#[test]
fn a_running_script_takes_the_scripted_path_without_touching_the_document() {
    let mut host = HistoryHost {
        scripting: true,
        ..HistoryHost::default()
    };

    assert!(step_history(HistoryDirection::Undo, &mut host));

    assert_eq!(host.steps, [HistoryStep::Scripted(HistoryDirection::Undo)]);
}

#[test]
fn an_interactive_step_needs_the_guard_the_history_and_an_idle_editor() {
    let mut ready = HistoryHost {
        available: true,
        ..HistoryHost::default()
    };
    assert!(step_history(HistoryDirection::Redo, &mut ready));
    assert_eq!(
        ready.steps,
        [
            HistoryStep::Apply(HistoryDirection::Redo),
            HistoryStep::Repaint
        ]
    );

    for host in [
        &mut HistoryHost {
            blocked: true,
            available: true,
            ..HistoryHost::default()
        },
        &mut HistoryHost::default(),
        &mut HistoryHost {
            available: true,
            busy: true,
            ..HistoryHost::default()
        },
    ] {
        assert!(!step_history(HistoryDirection::Undo, host));
        assert!(host.steps.is_empty());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum InterpreterStep {
    Create,
    Front,
    Show(i32),
}

#[derive(Debug, Default)]
struct InterpreterHost {
    exists: bool,
    steps: Vec<InterpreterStep>,
}

impl InterpreterWindowHost for InterpreterHost {
    fn window_exists(&mut self) -> bool {
        self.exists
    }

    fn create_window(&mut self) {
        self.exists = true;
        self.steps.push(InterpreterStep::Create);
    }

    fn bring_to_front(&mut self) {
        self.steps.push(InterpreterStep::Front);
    }

    fn show_window(&mut self, show_command: i32) {
        self.steps.push(InterpreterStep::Show(show_command));
    }
}

#[test]
fn the_interpreter_window_is_created_once_and_then_brought_forward() {
    let mut host = InterpreterHost::default();

    assert!(open_interpreter_window(&mut host));
    assert!(!open_interpreter_window(&mut host));

    assert_eq!(
        host.steps,
        [
            InterpreterStep::Create,
            InterpreterStep::Show(RESTORE_SHOW_COMMAND),
            InterpreterStep::Front,
            InterpreterStep::Show(RESTORE_SHOW_COMMAND),
        ]
    );
}
