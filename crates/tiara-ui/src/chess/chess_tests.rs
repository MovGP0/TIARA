use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum SessionCall {
    Create,
    Resolve,
    Disable,
    Apply(ResolvedPortSettings),
    Dialogs(String, String),
    Refresh,
    Start,
    Stop,
}

#[derive(Debug, Default)]
struct SessionHost {
    calls: Vec<SessionCall>,
    settings: Option<ResolvedPortSettings>,
}

impl ChessSessionHost for SessionHost {
    fn create_terminal(&mut self) -> TerminalHandle {
        self.calls.push(SessionCall::Create);
        TerminalHandle(42)
    }

    fn resolve_port_settings(&mut self, _terminal: TerminalHandle) -> Option<ResolvedPortSettings> {
        self.calls.push(SessionCall::Resolve);
        self.settings
    }

    fn disable_terminal_control(&mut self, _terminal: TerminalHandle) {
        self.calls.push(SessionCall::Disable);
    }

    fn apply_port_settings(&mut self, settings: ResolvedPortSettings) {
        self.calls.push(SessionCall::Apply(settings));
    }

    fn configure_save_dialogs(&mut self, filter: &str, default_extension: &str) {
        self.calls.push(SessionCall::Dialogs(
            filter.to_owned(),
            default_extension.to_owned(),
        ));
    }

    fn refresh_board(&mut self) {
        self.calls.push(SessionCall::Refresh);
    }

    fn start_terminal(&mut self, _terminal: TerminalHandle) {
        self.calls.push(SessionCall::Start);
    }

    fn stop_terminal(&mut self, _terminal: TerminalHandle) {
        self.calls.push(SessionCall::Stop);
    }
}

#[derive(Debug, Default)]
struct BoardHost {
    clicks: Vec<(TerminalHandle, bool, i32, i32)>,
}

impl ChessBoardHost for BoardHost {
    fn board_clicked(&mut self, terminal: TerminalHandle, primary_button: bool, x: i32, y: i32) {
        self.clicks.push((terminal, primary_button, x, y));
    }
}

#[derive(Debug, Default)]
struct PollHost {
    polling: bool,
    reads: Vec<String>,
    accept: bool,
    monitor: String,
    dispatched: Vec<String>,
    pumps: usize,
}

impl ChessPollHost for PollHost {
    fn is_polling(&mut self, _terminal: TerminalHandle) -> bool {
        self.polling
    }

    fn poll_terminal(&mut self, _terminal: TerminalHandle) -> String {
        if self.reads.is_empty() {
            String::new()
        } else {
            self.reads.remove(0)
        }
    }

    fn append_to_monitor(&mut self, text: &str) {
        self.monitor.push_str(text);
    }

    fn is_dispatchable_line(&mut self, _line: &str) -> bool {
        self.accept
    }

    fn dispatch_line(&mut self, line: &str) {
        self.dispatched.push(line.to_owned());
    }

    fn process_application_messages(&mut self) {
        self.pumps += 1;
    }
}

fn polling_session() -> ChessSession {
    ChessSession {
        terminal: Some(TerminalHandle(1)),
        started: true,
        ..ChessSession::default()
    }
}

#[test]
fn the_create_handler_is_a_proven_no_op() {
    create_chess_form();
}

#[test]
fn show_starts_the_session_only_after_the_port_settings_resolve() {
    let mut host = SessionHost {
        settings: Some(ResolvedPortSettings {
            first: 3,
            second: 7,
        }),
        ..SessionHost::default()
    };

    let session = show_chess_form(&mut host);

    assert_eq!(session.terminal, Some(TerminalHandle(42)));
    assert!(session.started);
    assert!(session.transcript.is_empty());
    assert!(session.pending_line.is_empty());
    assert_eq!(session.counter, 0);
    assert!(!session.flag);
    assert_eq!(
        host.calls,
        [
            SessionCall::Create,
            SessionCall::Resolve,
            SessionCall::Dialogs(TEXT_FILE_FILTER.to_owned(), TEXT_FILE_EXTENSION.to_owned()),
            SessionCall::Apply(ResolvedPortSettings {
                first: 3,
                second: 7
            }),
            SessionCall::Refresh,
            SessionCall::Start,
        ]
    );
}

#[test]
fn a_failed_resolve_greys_the_control_and_leaves_the_session_unstarted() {
    let mut host = SessionHost::default();

    let session = show_chess_form(&mut host);

    assert!(!session.started);
    assert_eq!(
        host.calls,
        [
            SessionCall::Create,
            SessionCall::Resolve,
            SessionCall::Disable
        ]
    );
}

#[test]
fn close_stops_the_terminal_releases_the_lists_and_frees_the_form() {
    let mut host = SessionHost {
        settings: Some(ResolvedPortSettings {
            first: 1,
            second: 2,
        }),
        ..SessionHost::default()
    };
    let mut session = show_chess_form(&mut host);
    session.transcript.push("e2e4".to_owned());
    host.calls.clear();

    assert_eq!(close_chess_form(&mut session, &mut host), CloseAction::Free);

    assert_eq!(host.calls, [SessionCall::Stop]);
    assert!(session.transcript.is_empty());
    assert!(session.terminal.is_none());
    assert!(!session.started);
}

#[test]
fn a_board_click_forwards_the_button_and_position_to_the_terminal() {
    let mut host = BoardHost::default();
    let session = ChessSession {
        terminal: Some(TerminalHandle(5)),
        ..ChessSession::default()
    };

    board_mouse_down(&session, true, 120, 240, &mut host);
    board_mouse_down(&session, false, 8, 9, &mut host);
    board_mouse_down(&ChessSession::default(), true, 1, 1, &mut host);

    assert_eq!(
        host.clicks,
        [
            (TerminalHandle(5), true, 120, 240),
            (TerminalHandle(5), false, 8, 9),
        ]
    );
}

#[test]
fn a_partial_read_only_accumulates_until_the_line_break_arrives() {
    let mut host = PollHost {
        polling: true,
        accept: true,
        reads: vec!["e2".to_owned(), "e4".to_owned()],
        ..PollHost::default()
    };
    let mut session = polling_session();

    assert_eq!(poll_chess_terminal(&mut session, &mut host), 0);
    assert_eq!(poll_chess_terminal(&mut session, &mut host), 0);

    assert_eq!(session.pending_line, "e2e4");
    assert!(session.transcript.is_empty());
    assert_eq!(host.monitor, "e2e4");
    assert_eq!(host.pumps, 2);
}

#[test]
fn a_completed_accepted_line_is_recorded_and_dispatched_line_by_line() {
    let mut host = PollHost {
        polling: true,
        accept: true,
        reads: vec!["e2e4\nd7d5\n".to_owned()],
        ..PollHost::default()
    };
    let mut session = polling_session();

    assert_eq!(poll_chess_terminal(&mut session, &mut host), 2);

    assert_eq!(session.transcript, ["e2e4\nd7d5\n".to_owned()]);
    assert_eq!(host.dispatched, ["e2e4".to_owned(), "d7d5".to_owned()]);
    assert!(session.pending_line.is_empty());
}

#[test]
fn a_rejected_line_is_dropped_without_blocking_the_next_one() {
    let mut host = PollHost {
        polling: true,
        accept: false,
        reads: vec!["noise\n".to_owned()],
        ..PollHost::default()
    };
    let mut session = polling_session();

    assert_eq!(poll_chess_terminal(&mut session, &mut host), 0);

    assert!(session.transcript.is_empty());
    assert!(host.dispatched.is_empty());
    assert!(session.pending_line.is_empty());
    assert_eq!(host.monitor, "noise\n");
}

#[test]
fn a_terminal_that_is_not_polling_skips_the_read_and_the_message_pump() {
    let mut host = PollHost {
        polling: false,
        reads: vec!["e2e4\n".to_owned()],
        ..PollHost::default()
    };
    let mut session = polling_session();

    assert_eq!(poll_chess_terminal(&mut session, &mut host), 0);

    assert_eq!(host.pumps, 0);
    assert_eq!(host.reads.len(), 1);
}

#[test]
fn an_idle_poll_pumps_messages_and_changes_nothing_else() {
    let mut host = PollHost {
        polling: true,
        accept: true,
        ..PollHost::default()
    };
    let mut session = polling_session();

    assert_eq!(poll_chess_terminal(&mut session, &mut host), 0);

    assert_eq!(host.pumps, 1);
    assert!(session.pending_line.is_empty());
    assert!(host.monitor.is_empty());
}

#[derive(Debug, Default)]
struct DialogRecorder {
    open: Option<PathBuf>,
    save: Option<PathBuf>,
    calls: Vec<&'static str>,
}

impl TranscriptDialog for DialogRecorder {
    fn choose_demo_to_open(&mut self) -> Option<PathBuf> {
        self.calls.push("open");
        self.open.clone()
    }

    fn choose_transcript_to_save(&mut self) -> Option<PathBuf> {
        self.calls.push("save");
        self.save.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum StorageEvent {
    Load(PathBuf),
    Save(PathBuf, Vec<String>),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum LoadResult {
    #[default]
    Complete,
    FailAfterPartial,
}

#[derive(Debug, Default)]
struct StorageRecorder {
    loaded_lines: Vec<String>,
    load_result: LoadResult,
    events: Vec<StorageEvent>,
}

impl TranscriptStorage for StorageRecorder {
    fn load_lines(&mut self, path: &Path, destination: &mut Vec<String>) -> Result<(), String> {
        self.events.push(StorageEvent::Load(path.to_owned()));
        destination.clone_from(&self.loaded_lines);
        match self.load_result {
            LoadResult::Complete => Ok(()),
            LoadResult::FailAfterPartial => Err("read failed".to_owned()),
        }
    }

    fn save_lines(&mut self, path: &Path, lines: &[String]) -> Result<(), String> {
        self.events
            .push(StorageEvent::Save(path.to_owned(), lines.to_vec()));
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TerminalEvent {
    Send(String),
    Stage(StagedMove),
}

#[derive(Debug, Default)]
struct TerminalRecorder {
    events: Vec<TerminalEvent>,
}

impl ChessTerminal for TerminalRecorder {
    fn send_line(&mut self, line: &str) -> Result<(), String> {
        self.events.push(TerminalEvent::Send(line.to_owned()));
        Ok(())
    }

    fn stage_move(&mut self, movement: StagedMove) -> Result<(), String> {
        self.events.push(TerminalEvent::Stage(movement));
        Ok(())
    }
}

fn active_window() -> Window {
    Window {
        demo_lines: vec![">> Ready".to_owned(), "e2e4".to_owned()],
        game_log: vec!["preserved".to_owned()],
        replay_index: 1,
        playback: PlaybackState::Active,
    }
}

#[test]
fn load_cancel_preserves_all_chess_and_replay_state() {
    let mut window = active_window();
    let expected = window.clone();
    let mut dialog = DialogRecorder::default();
    let mut storage = StorageRecorder::default();
    let mut terminal = TerminalRecorder::default();

    let outcome = window.load_and_play_demo(&mut dialog, &mut storage, &mut terminal);

    assert_eq!(outcome, Ok(CommandOutcome::Cancelled));
    assert_eq!(window, expected);
    assert!(storage.events.is_empty());
    assert!(terminal.events.is_empty());
}

#[test]
fn successful_load_starts_at_line_one_and_dispatches_the_player_move() {
    let mut window = active_window();
    let mut dialog = DialogRecorder {
        open: Some(PathBuf::from("demo.txt")),
        ..DialogRecorder::default()
    };
    let mut storage = StorageRecorder {
        loaded_lines: vec![
            ">> Ready".to_owned(),
            "e2e4 player".to_owned(),
            "e7e5 engine".to_owned(),
        ],
        ..StorageRecorder::default()
    };
    let mut terminal = TerminalRecorder::default();

    let outcome = window.load_and_play_demo(&mut dialog, &mut storage, &mut terminal);

    assert_eq!(outcome, Ok(CommandOutcome::Applied));
    assert_eq!(window.replay_index(), 2);
    assert_eq!(window.playback(), PlaybackState::Active);
    assert_eq!(window.game_log(), ["preserved"]);
    assert_eq!(
        terminal.events,
        vec![
            TerminalEvent::Send("e2e4 player".to_owned()),
            TerminalEvent::Stage(StagedMove {
                source: [Some('e'), Some('2')],
                destination: [Some('e'), Some('4')],
            }),
        ]
    );
}

#[test]
fn failed_load_keeps_replacement_lines_but_old_index_and_active_state() {
    let mut window = active_window();
    window.replay_index = 9;
    window.playback = PlaybackState::Inactive;
    let mut dialog = DialogRecorder {
        open: Some(PathBuf::from("broken.txt")),
        ..DialogRecorder::default()
    };
    let mut storage = StorageRecorder {
        loaded_lines: vec!["partial".to_owned()],
        load_result: LoadResult::FailAfterPartial,
        events: Vec::new(),
    };
    let mut terminal = TerminalRecorder::default();

    let result = window.load_and_play_demo(&mut dialog, &mut storage, &mut terminal);

    assert_eq!(result, Err("read failed".to_owned()));
    assert_eq!(window.demo_lines(), ["partial"]);
    assert_eq!(window.replay_index(), 9);
    assert_eq!(window.playback(), PlaybackState::Inactive);
    assert!(terminal.events.is_empty());
}

#[test]
fn end_and_lowercase_result_markers_stop_without_terminal_effects() {
    for lines in [
        vec![">> Ready".to_owned()],
        vec![">> Ready".to_owned(), "game is draw".to_owned()],
        vec![">> Ready".to_owned(), "black mates".to_owned()],
    ] {
        let mut window = Window {
            demo_lines: lines,
            replay_index: 1,
            playback: PlaybackState::Active,
            ..Window::default()
        };
        let mut terminal = TerminalRecorder::default();

        let step = window.dispatch_next_demo_move(&mut terminal);

        assert!(step.is_ok());
        assert_eq!(window.playback(), PlaybackState::Inactive);
        assert!(terminal.events.is_empty());
    }
}

#[test]
fn stop_marker_search_is_case_sensitive() {
    let mut window = Window {
        demo_lines: vec![">> Ready".to_owned(), "Draw by agreement".to_owned()],
        replay_index: 1,
        playback: PlaybackState::Active,
        ..Window::default()
    };
    let mut terminal = TerminalRecorder::default();

    let step = window.dispatch_next_demo_move(&mut terminal);

    assert_eq!(step, Ok(ReplayStep::Sent));
    assert_eq!(window.replay_index(), 2);
    assert_eq!(terminal.events.len(), 2);
}

#[test]
fn short_move_is_sent_before_its_available_prefix_is_staged() {
    let mut window = Window {
        demo_lines: vec![">> Ready".to_owned(), "e2".to_owned()],
        replay_index: 1,
        playback: PlaybackState::Active,
        ..Window::default()
    };
    let mut terminal = TerminalRecorder::default();

    let step = window.dispatch_next_demo_move(&mut terminal);

    assert_eq!(step, Ok(ReplayStep::Sent));
    assert_eq!(
        terminal.events,
        vec![
            TerminalEvent::Send("e2".to_owned()),
            TerminalEvent::Stage(StagedMove {
                source: [Some('e'), Some('2')],
                destination: [None, None],
            }),
        ]
    );
}

#[test]
fn save_cancel_is_noop_and_acceptance_writes_only_the_game_log() {
    let window = active_window();
    let mut cancelled_dialog = DialogRecorder::default();
    let mut storage = StorageRecorder::default();

    let cancelled = window.save_game(&mut cancelled_dialog, &mut storage);

    assert_eq!(cancelled, Ok(CommandOutcome::Cancelled));
    assert!(storage.events.is_empty());

    let mut accepted_dialog = DialogRecorder {
        save: Some(PathBuf::from("game.txt")),
        ..DialogRecorder::default()
    };
    let saved = window.save_game(&mut accepted_dialog, &mut storage);

    assert_eq!(saved, Ok(CommandOutcome::Applied));
    assert_eq!(
        storage.events,
        vec![StorageEvent::Save(
            PathBuf::from("game.txt"),
            vec!["preserved".to_owned()]
        )]
    );
}
