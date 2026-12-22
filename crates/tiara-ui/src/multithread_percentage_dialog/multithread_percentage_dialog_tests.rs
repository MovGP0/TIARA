use std::cell::Cell;

use super::*;

#[test]
fn circuit_states_have_stable_labels() {
    assert_eq!(CircuitState::Waiting.to_string(), "Waiting");
    assert_eq!(CircuitState::Running.to_string(), "Running");
    assert_eq!(CircuitState::Finished.to_string(), "Finished");
}

#[test]
fn initialization_installs_progress_handler_and_caches_empty_state() {
    let route = Rc::new(RefCell::new(ApplicationMessageRoute::default()));
    let calls = Rc::new(Cell::new(0));
    let handler_calls = Rc::clone(&calls);
    let handler: ApplicationMessageHandler = Rc::new(move |_| {
        handler_calls.set(handler_calls.get() + 1);
    });
    let window = Window::initialize_progress_dialog(Rc::clone(&route), handler, None);

    route.borrow().dispatch(&mut ApplicationMessage {
        message_id: 1,
        result: 0,
    });

    assert_eq!(calls.get(), 1);
    assert!(window.circuits.is_empty());
    assert_eq!(window.counts, ProgressCounts::default());
    assert_eq!(window.running_label_template, "Running: %d");
    assert_eq!(window.waiting_label_template, "Waiting: %d");
    assert_eq!(window.finished_label_template, "Finished: %d");
}

#[test]
fn destruction_restores_an_empty_message_route() {
    let route = Rc::new(RefCell::new(ApplicationMessageRoute::default()));
    let calls = Rc::new(Cell::new(0));
    let handler_calls = Rc::clone(&calls);
    let mut window = Window::initialize_progress_dialog(
        Rc::clone(&route),
        Rc::new(move |_| handler_calls.set(handler_calls.get() + 1)),
        None,
    );

    window.destroy_progress_dialog();
    route.borrow().dispatch(&mut ApplicationMessage {
        message_id: 1,
        result: 0,
    });

    assert_eq!(calls.get(), 0);
}

#[test]
fn cancellation_sets_shared_flag_and_notifies_registered_circuits() {
    let route = Rc::new(RefCell::new(ApplicationMessageRoute::default()));
    let shared_stop = Arc::new(AtomicBool::new(false));
    let callback_count = Rc::new(Cell::new(0));
    let registered_count = Rc::clone(&callback_count);
    let mut window =
        Window::initialize_progress_dialog(route, Rc::new(|_| {}), Some(Arc::clone(&shared_stop)));
    window.add_circuit(CircuitProgress::new(
        "Registered",
        CircuitState::Running,
        Some(Box::new(move || {
            registered_count.set(registered_count.get() + 1);
        })),
    ));
    window.add_circuit(CircuitProgress::new(
        "No callback",
        CircuitState::Waiting,
        None,
    ));

    window.update(Message::CancelPressed);

    assert!(shared_stop.load(Ordering::Acquire));
    assert_eq!(callback_count.get(), 1);
    assert_eq!(window.circuits.len(), 2);
}

#[test]
fn show_starts_timing_and_blocks_background_windows() {
    let route = Rc::new(RefCell::new(ApplicationMessageRoute::default()));
    let mut window = Window::initialize_progress_dialog(route, Rc::new(|_| {}), None);
    let active_window = window::Id::unique();
    let started_at = Instant::now();

    window.show_progress_dialog(Some(active_window), started_at);

    assert!(matches!(
        window.lifecycle,
        DialogLifecycle::Visible {
            previous_active_id: Some(id),
            started_at: actual_start,
        } if id == active_window && actual_start == started_at
    ));
}

#[test]
fn hide_stops_timing_and_unblocks_background_windows() {
    let route = Rc::new(RefCell::new(ApplicationMessageRoute::default()));
    let mut window = Window::initialize_progress_dialog(route, Rc::new(|_| {}), None);
    window.show_progress_dialog(Some(window::Id::unique()), Instant::now());

    let _focus_task = window.hide_progress_dialog();

    assert!(matches!(window.lifecycle, DialogLifecycle::Hidden));
}

#[test]
fn timer_formats_elapsed_time_and_is_inactive_while_hidden() {
    let route = Rc::new(RefCell::new(ApplicationMessageRoute::default()));
    let mut window = Window::initialize_progress_dialog(route, Rc::new(|_| {}), None);
    let started_at = Instant::now();

    window.refresh_elapsed_time(started_at + Duration::from_secs(3_661));
    assert_eq!(window.elapsed, "00:00:00");

    window.show_progress_dialog(None, started_at);
    window.refresh_elapsed_time(started_at + Duration::from_secs(3_661));
    assert_eq!(window.elapsed, "1:01:01");

    let _focus_task = window.hide_progress_dialog();
    window.refresh_elapsed_time(started_at + Duration::from_secs(7_322));
    assert_eq!(window.elapsed, "1:01:01");
}

#[test]
fn cancellation_without_shared_flag_or_circuits_is_a_no_op() {
    let route = Rc::new(RefCell::new(ApplicationMessageRoute::default()));
    let mut window = Window::initialize_progress_dialog(route, Rc::new(|_| {}), None);

    window.request_worker_cancellation();

    assert!(window.circuits.is_empty());
}

#[test]
fn destruction_restores_previous_handler_and_releases_circuits() {
    let previous_calls = Rc::new(Cell::new(0));
    let recorded_calls = Rc::clone(&previous_calls);
    let previous_handler: ApplicationMessageHandler = Rc::new(move |_| {
        recorded_calls.set(recorded_calls.get() + 1);
    });
    let route = Rc::new(RefCell::new(ApplicationMessageRoute::default()));
    route
        .borrow_mut()
        .set_handler(Some(Rc::clone(&previous_handler)));
    let mut window = Window::initialize_progress_dialog(Rc::clone(&route), Rc::new(|_| {}), None);
    window.add_circuit(CircuitProgress::new(
        "Circuit",
        CircuitState::Finished,
        None,
    ));

    window.destroy_progress_dialog();
    route.borrow().dispatch(&mut ApplicationMessage {
        message_id: 2,
        result: 0,
    });

    assert!(window.circuits.is_empty());
    assert_eq!(previous_calls.get(), 1);
}
