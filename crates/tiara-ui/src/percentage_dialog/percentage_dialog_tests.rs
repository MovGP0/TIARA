use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostEvent {
    CancelCallback,
    Command(MainWindowCommand),
    RemoveUpdates,
    ScheduleUpdates(Duration),
}

#[derive(Default)]
struct Host {
    cancel_callback_available: bool,
    main_window_available: bool,
    events: Vec<HostEvent>,
}

struct LifecycleHost {
    automation_mode: bool,
    main_window_available: bool,
    window_count: usize,
    events: Vec<String>,
}

#[derive(Default)]
struct CreationHost(Vec<String>);

#[derive(Default)]
struct DestroyHost(Vec<String>);

impl ProgressDialogDestroyHost for DestroyHost {
    fn remove_display_updates(&mut self) {
        self.0.push("remove-updates".to_owned());
    }

    fn restore_application_title(&mut self, title: &str) {
        self.0.push(format!("restore-title:{title}"));
    }
}

impl ProgressDialogCreationHost for CreationHost {
    fn layout_metrics(&mut self) -> [i32; 3] {
        self.0.push("layout".to_owned());
        [11, 13, 17]
    }

    fn initialize_progress_display(&mut self) {
        self.0.push("progress".to_owned());
    }

    fn pause_caption(&mut self) -> String {
        self.0.push("pause-caption".to_owned());
        "Wait|Continue".to_owned()
    }

    fn reset_shared_percentage(&mut self) {
        self.0.push("reset-percentage".to_owned());
    }

    fn apply_dialog_theme(&mut self) {
        self.0.push("theme".to_owned());
    }

    fn application_title(&mut self) -> String {
        self.0.push("application-title".to_owned());
        "TINA".to_owned()
    }

    fn title_separator(&mut self) -> String {
        self.0.push("separator".to_owned());
        " - ".to_owned()
    }

    fn dialog_caption(&mut self) -> String {
        self.0.push("dialog-caption".to_owned());
        "Calculating".to_owned()
    }
}

impl ProgressDialogLifecycleHost for LifecycleHost {
    fn current_time_marker(&mut self) -> ProgressTimeMarker {
        self.events.push("time".to_owned());
        ProgressTimeMarker(37)
    }

    fn automation_mode_active(&mut self) -> bool {
        self.events.push("automation".to_owned());
        self.automation_mode
    }

    fn main_window_available(&mut self) -> bool {
        self.events.push("main-window".to_owned());
        self.main_window_available
    }

    fn set_main_controls_enabled(&mut self, enabled: bool) {
        self.events.push(format!("main-controls:{enabled}"));
    }

    fn application_window_count(&mut self) -> usize {
        self.events.push("window-count".to_owned());
        self.window_count
    }

    fn set_application_window_enabled(&mut self, index: usize, enabled: bool) {
        self.events.push(format!("window:{index}:{enabled}"));
    }

    fn set_main_close_command_enabled(&mut self, enabled: bool) {
        self.events.push(format!("close:{enabled}"));
    }
}

impl ProgressDialogHost for Host {
    fn cancel_running_calculation(&mut self) {
        if self.cancel_callback_available {
            self.events.push(HostEvent::CancelCallback);
        }
    }

    fn send_main_window_command(&mut self, command: MainWindowCommand) {
        if self.main_window_available {
            self.events.push(HostEvent::Command(command));
        }
    }

    fn remove_display_updates(&mut self) {
        self.events.push(HostEvent::RemoveUpdates);
    }

    fn schedule_display_updates(&mut self, interval: Duration) {
        self.events.push(HostEvent::ScheduleUpdates(interval));
    }
}

#[test]
fn running_cancel_allows_close_and_invokes_only_an_available_callback() {
    let mut window = Window::default();
    let mut host = Host {
        cancel_callback_available: true,
        ..Host::default()
    };

    window.update(Message::CancelPressed, &mut host);

    assert!(window.can_close());
    assert_eq!(host.events, [HostEvent::CancelCallback]);

    let mut no_callback_window = Window::default();
    let mut no_callback_host = Host::default();
    no_callback_window.request_cancellation(&mut no_callback_host);
    assert!(no_callback_window.can_close());
    assert!(no_callback_host.events.is_empty());
}

#[test]
fn paused_cancel_allows_close_and_uses_command_one_when_host_exists() {
    let mut window = paused_window();
    let mut host = Host {
        main_window_available: true,
        ..Host::default()
    };

    window.request_cancellation(&mut host);

    assert!(window.can_close());
    assert_eq!(host.events, [HostEvent::Command(MainWindowCommand::Cancel)]);
}

#[test]
fn running_preview_is_one_shot_and_consumer_resets_modal_state() {
    let mut window = Window::default();
    let mut host = Host::default();

    window.request_preview(&mut host);
    window.request_preview(&mut host);

    assert_eq!(window.preview_request(), RequestState::Pending);
    assert_eq!(window.modal_result(), REQUEST_MODAL_RESULT);
    assert!(host.events.is_empty());

    window.complete_preview_request();
    assert_eq!(window.preview_request(), RequestState::Idle);
    assert_eq!(window.modal_result(), NORMAL_MODAL_RESULT);
}

#[test]
fn paused_preview_sends_command_two_without_setting_request_flag() {
    let mut window = paused_window();
    let mut host = Host {
        main_window_available: true,
        ..Host::default()
    };

    window.request_preview(&mut host);

    assert_eq!(window.preview_request(), RequestState::Idle);
    assert_eq!(window.modal_result(), NORMAL_MODAL_RESULT);
    assert_eq!(
        host.events,
        [HostEvent::Command(MainWindowCommand::Preview)]
    );
}

#[test]
fn running_pause_request_removes_updates_once_and_enters_paused_state() {
    let mut window = Window::default();
    let mut host = Host::default();

    window.request_pause_or_resume(&mut host);
    window.request_pause_or_resume(&mut host);

    assert_eq!(host.events, [HostEvent::RemoveUpdates]);
    assert_eq!(window.pause_request(), RequestState::Pending);
    assert_eq!(window.modal_result(), REQUEST_MODAL_RESULT);

    window.enter_paused_state();
    assert_eq!(window.phase(), CalculationPhase::Paused);
    assert_eq!(window.pause_request(), RequestState::Idle);
    assert_eq!(window.modal_result(), NORMAL_MODAL_RESULT);
    assert_eq!(window.pause_button_caption(), "Run");
}

#[test]
fn resume_sends_command_three_then_resumes_and_schedules_updates() {
    let mut window = paused_window();
    let mut host = Host {
        main_window_available: true,
        ..Host::default()
    };

    window.request_pause_or_resume(&mut host);

    assert_eq!(window.phase(), CalculationPhase::Running);
    assert_eq!(window.pause_button_caption(), "Pause");
    assert_eq!(
        host.events,
        [
            HostEvent::Command(MainWindowCommand::Resume),
            HostEvent::ScheduleUpdates(DISPLAY_UPDATE_INTERVAL),
        ]
    );
}

#[test]
fn resume_without_main_window_still_restores_local_state_and_timer() {
    let mut window = paused_window();
    let mut host = Host::default();

    window.request_pause_or_resume(&mut host);

    assert_eq!(window.phase(), CalculationPhase::Running);
    assert_eq!(window.pause_button_caption(), "Pause");
    assert_eq!(
        host.events,
        [HostEvent::ScheduleUpdates(DISPLAY_UPDATE_INTERVAL)]
    );
}

#[test]
fn show_records_time_then_disables_interactive_application_controls() {
    let mut window = Window::default();
    let mut host = LifecycleHost {
        automation_mode: false,
        main_window_available: true,
        window_count: 3,
        events: Vec::new(),
    };

    window.show(&mut host);

    assert_eq!(window.shown_at(), Some(ProgressTimeMarker(37)));
    assert_eq!(
        host.events,
        [
            "time",
            "automation",
            "main-window",
            "main-controls:false",
            "window-count",
            "window:0:false",
            "window:1:false",
            "window:2:false",
            "close:false",
        ]
    );
}

#[test]
fn show_in_automation_mode_only_records_time() {
    let mut window = Window::default();
    let mut host = LifecycleHost {
        automation_mode: true,
        main_window_available: true,
        window_count: 3,
        events: Vec::new(),
    };

    window.show(&mut host);

    assert_eq!(window.shown_at(), Some(ProgressTimeMarker(37)));
    assert_eq!(host.events, ["time", "automation"]);
}

#[test]
fn show_without_main_window_only_records_time_and_checks_environment() {
    let mut window = Window::default();
    let mut host = LifecycleHost {
        automation_mode: false,
        main_window_available: false,
        window_count: 3,
        events: Vec::new(),
    };

    window.show(&mut host);

    assert_eq!(window.shown_at(), Some(ProgressTimeMarker(37)));
    assert_eq!(host.events, ["time", "automation", "main-window"]);
}

#[test]
fn hide_restores_application_controls_when_main_window_exists() {
    let mut window = Window::default();
    let mut host = LifecycleHost {
        automation_mode: true,
        main_window_available: true,
        window_count: 2,
        events: Vec::new(),
    };

    window.hide(&mut host);

    assert_eq!(
        host.events,
        [
            "main-window",
            "main-controls:true",
            "window-count",
            "window:0:true",
            "window:1:true",
            "close:true",
        ]
    );
}

#[test]
fn hide_without_main_window_is_a_no_op() {
    let mut window = Window::default();
    let mut host = LifecycleHost {
        automation_mode: false,
        main_window_available: false,
        window_count: 2,
        events: Vec::new(),
    };

    window.hide(&mut host);

    assert_eq!(host.events, ["main-window"]);
}

#[test]
fn create_initializes_layout_caption_progress_theme_and_title_state() {
    let mut window = Window::default();
    let mut host = CreationHost::default();

    window.create(&mut host);

    assert_eq!(window.layout_metrics(), [11, 13, 17]);
    assert_eq!(window.pause_button_caption(), "Wait");
    assert_eq!(window.title_template(), "TINA - Calculating - {percent}%");
    assert_eq!(window.application_title(), "TINA");
    assert_eq!(
        host.0,
        [
            "layout",
            "progress",
            "pause-caption",
            "reset-percentage",
            "theme",
            "application-title",
            "separator",
            "dialog-caption",
        ]
    );
}

#[test]
fn destroy_removes_display_updates_before_restoring_application_title() {
    let mut window = Window::default();
    let mut creation_host = CreationHost::default();
    let mut destroy_host = DestroyHost::default();
    window.create(&mut creation_host);

    window.destroy(&mut destroy_host);

    assert_eq!(destroy_host.0, ["remove-updates", "restore-title:TINA"]);
}

#[test]
fn activation_refreshes_running_and_paused_caption_parts() {
    let mut running = Window {
        stored_pause_caption: "Wait|Continue".to_owned(),
        displayed_pause_caption: "stale".to_owned(),
        ..Window::default()
    };
    let mut paused = Window {
        phase: CalculationPhase::Paused,
        stored_pause_caption: "Wait|Continue".to_owned(),
        displayed_pause_caption: "stale".to_owned(),
        ..Window::default()
    };

    running.activate();
    paused.activate();

    assert_eq!(running.pause_button_caption(), "Wait");
    assert_eq!(paused.pause_button_caption(), "Continue");
}

#[test]
fn button_notebook_change_sets_active_page_width_to_150_pixels() {
    let mut window = Window::default();

    window.button_notebook_changed();

    assert_eq!(window.button_page_width(), 150);
}

#[test]
fn message_notebook_change_sets_active_page_width_to_150_pixels() {
    let mut window = Window::default();

    window.message_notebook_changed();

    assert_eq!(window.message_page_width(), 150);
}

fn paused_window() -> Window {
    let mut window = Window {
        pause_request: RequestState::Pending,
        ..Window::default()
    };
    window.enter_paused_state();
    window
}
