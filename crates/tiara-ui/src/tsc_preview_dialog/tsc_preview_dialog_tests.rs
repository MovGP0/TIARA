use std::path::Path;
use std::time::Duration;

use iced::Task;

use super::{Message, PreviewRequest, State};

fn discard(task: Task<Message>) {
    drop(task);
}

#[test]
fn timer_event_stops_timer_before_exposing_preview_request() {
    let mut state = State::new("circuits/filter.tsc");
    state.schedule_preview(Duration::from_millis(250));

    discard(state.update(Message::TimerElapsed));

    assert_eq!(state.timer_interval(), None);
    assert_eq!(state.pending_preview_count(), 1);
    assert_eq!(
        state.take_preview_request(),
        Some(PreviewRequest {
            circuit_path: Path::new("circuits/filter.tsc").to_path_buf(),
        })
    );
}

#[test]
fn each_direct_timer_event_queues_the_current_path() {
    let mut state = State::new("first.tsc");

    state.on_timer_elapsed();
    state.set_circuit_path("second.tsc");
    state.on_timer_elapsed();

    assert_eq!(state.pending_preview_count(), 2);
    assert_eq!(
        state
            .take_preview_request()
            .map(|request| request.circuit_path),
        Some(Path::new("first.tsc").to_path_buf())
    );
    assert_eq!(
        state
            .take_preview_request()
            .map(|request| request.circuit_path),
        Some(Path::new("second.tsc").to_path_buf())
    );
}
