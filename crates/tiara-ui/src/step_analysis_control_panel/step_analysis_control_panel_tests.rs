use std::time::Instant;

use iced::Task;
use tiara_core::step_analysis::{BackendKind, SimulationScenario};

use super::{
    AllocationHandle, CleanupHandle, CloseAction, DEFAULT_DELAY_MILLISECONDS, HELP_CONTEXT,
    Message, PanelHostAdapter, PanelHostSession, PanelPlacement, State, TIME_EPSILON, Transport,
};

struct FakeHost {
    with_allocation: bool,
    events: Vec<&'static str>,
}

impl FakeHost {
    const fn new(with_allocation: bool) -> Self {
        Self {
            with_allocation,
            events: Vec::new(),
        }
    }
}

impl PanelHostAdapter for FakeHost {
    fn acquire_session(&mut self) -> PanelHostSession {
        self.events.push("acquire");
        PanelHostSession::new(
            CleanupHandle::new(7),
            self.with_allocation.then_some(AllocationHandle::new(9)),
            PanelPlacement {
                left: 1_200,
                top: 700,
            },
        )
    }

    fn release_cleanup(&mut self, _handle: CleanupHandle) {
        self.events.push("cleanup");
    }

    fn release_allocation(&mut self, _handle: AllocationHandle) {
        self.events.push("allocation");
    }
}

#[test]
fn transport_update_routes_speed_and_ideal_mode_messages() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    let original_delay = state.delay_milliseconds;
    discard(state.update(Message::SpeedUp));
    assert!(state.delay_milliseconds <= original_delay);
    discard(state.update(Message::SlowDown));
    discard(state.update(Message::IdealModeChanged(true)));
    assert!(state.ideal.checked);
}

#[test]
fn subscription_interval_selects_stop_playback_and_idle_states() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    assert_eq!(state.subscription_interval(), None);

    state.playback.timed = true;
    state.analysis_loop.exit = false;
    assert_eq!(
        state.subscription_interval(),
        Some(std::time::Duration::from_millis(u64::from(
            state.delay_milliseconds
        )))
    );

    state.session.stop_pending = true;
    assert_eq!(
        state.subscription_interval(),
        Some(std::time::Duration::from_millis(
            super::STOP_POLL_MILLISECONDS
        ))
    );
}

fn discard(task: Task<Message>) {
    drop(task);
}

fn assert_time_equal(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= TIME_EPSILON);
}

#[test]
fn rebuild_creates_buffers_results_and_initial_display() {
    let state = State::new(BackendKind::Normal, SimulationScenario::default());
    assert!(state.backend.is_some());
    assert_eq!(state.result_entries.len(), state.scenario.node_count);
    assert_time_equal(state.current_time(), 0.0);
    assert_eq!(state.delay_milliseconds(), DEFAULT_DELAY_MILLISECONDS);
}

#[test]
fn form_show_acquires_host_resources_places_panel_and_selects_stop() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    state.pause();
    let mut host = FakeHost::new(true);

    state.form_show(&mut host);

    assert_eq!(host.events, ["acquire"]);
    assert!(state.host_session.is_some());
    assert_eq!(
        state.placement(),
        Some(PanelPlacement {
            left: 1_200,
            top: 700,
        })
    );
    assert_eq!(state.transport(), Transport::Stop);
    assert_eq!(state.help_context(), HELP_CONTEXT);
    assert!(state.is_visible());
}

#[test]
fn form_hide_releases_resources_in_order_and_is_safe_when_repeated() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    let mut host = FakeHost::new(true);
    state.form_show(&mut host);

    state.form_hide(&mut host);
    state.form_hide(&mut host);

    assert_eq!(host.events, ["acquire", "cleanup", "allocation"]);
    assert!(state.host_session.is_none());
    assert!(!state.is_visible());
}

#[test]
fn form_hide_skips_release_for_an_absent_optional_allocation() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    let mut host = FakeHost::new(false);
    state.form_show(&mut host);

    state.form_hide(&mut host);

    assert_eq!(host.events, ["acquire", "cleanup"]);
}

#[test]
fn play_pause_and_resume_keep_current_time() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    discard(state.update(Message::Play));
    discard(state.update(Message::Tick(Instant::now())));
    let paused_time = state.current_time();
    discard(state.update(Message::Pause));
    assert_eq!(state.transport(), Transport::Pause);
    discard(state.update(Message::Play));
    assert_time_equal(state.current_time(), paused_time);
}

#[test]
fn next_advances_without_playback_delay() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    discard(state.update(Message::Next));
    discard(state.update(Message::Tick(Instant::now())));
    assert_time_equal(state.current_time(), 1.0);
    assert!(!state.playback.timed);
}

#[test]
fn previous_uses_retained_event_history() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    state.current_time = 2.0;
    discard(state.update(Message::Previous));
    discard(state.update(Message::Tick(Instant::now())));
    assert_time_equal(state.current_time(), 1.0);
}

#[test]
fn speed_controls_preserve_recovered_bounds() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    state.speed_up();
    assert_eq!(state.delay_milliseconds(), 512);
    state.slow_down();
    assert_eq!(state.delay_milliseconds(), 1_024);
    state.delay_milliseconds = 1;
    state.speed_up();
    assert_eq!(state.delay_milliseconds(), 1);
}

#[test]
fn cooperative_stop_rebuilds_ready_state() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    discard(state.update(Message::Play));
    discard(state.update(Message::Stop));
    assert!(state.session.stop_pending);
    discard(state.update(Message::Tick(Instant::now())));
    assert_eq!(state.transport(), Transport::Stop);
    assert!(!state.session.active);
    assert_time_equal(state.current_time(), 0.0);
    assert!(state.controls_enabled);
}

#[test]
fn active_close_is_vetoed_until_deferred_stop_finishes() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    discard(state.update(Message::Play));
    assert!(!state.query_close());
    discard(state.update(Message::DeferredClose));
    discard(state.update(Message::Tick(Instant::now())));
    assert!(!state.is_visible());
    assert_eq!(state.close_action(), CloseAction::Free);
    assert_eq!(state.close_action() as u8, 2);
}

#[test]
fn ideal_mode_no_change_is_no_op_and_change_rebuilds() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    let original_backend = state.backend.clone();
    state.change_ideal_mode(true);
    assert_eq!(state.backend, original_backend);
    state.change_ideal_mode(false);
    assert!(!state.ideal.runtime);
    assert_eq!(state.delay_milliseconds(), DEFAULT_DELAY_MILLISECONDS);
}

#[test]
fn alternate_backend_reports_fifty_no_progress_iterations() {
    let mut state = State::new(BackendKind::Alternate, SimulationScenario::default());
    state.force_alternate_no_progress(true);
    state.analysis_loop.exit = false;
    state.analysis_loop.bounded_exit = false;
    for _ in 0..50 {
        state.run_alternate_iteration();
        state.analysis_loop.idle = false;
    }
    assert!(state.analysis_error.is_some());
    assert!(!state.session.active);
    assert!(state.close_requested());
    assert!(!state.is_visible());
}

#[test]
fn special_mode_override_controls_effective_ideal_mode() {
    let mut state = State::new(BackendKind::Normal, SimulationScenario::default());
    state.set_special_mode_override(Some(false));
    assert!(!state.ideal.runtime);
    assert!(!state.backend.as_ref().expect("backend").ideal_mode);
}
