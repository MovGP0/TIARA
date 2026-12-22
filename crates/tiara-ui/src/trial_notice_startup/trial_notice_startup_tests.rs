use super::{
    Message, TrialExpiryDateSource, TrialNoticeStartupAdapter, UrlLauncher, Window,
    run_startup_gate,
};
use tiara_core::trial_notice::{StartupOutcome, TrialPage, TrialPeriod};

#[derive(Default)]
struct Launcher {
    pages: Vec<TrialPage>,
    fail: bool,
}

impl UrlLauncher for Launcher {
    type Error = ();

    fn open(&mut self, page: TrialPage) -> Result<(), Self::Error> {
        self.pages.push(page);
        if self.fail { Err(()) } else { Ok(()) }
    }
}

struct StartupAdapter {
    period: TrialPeriod,
    modal_outcome: StartupOutcome,
    period_requests: usize,
    modal_periods: Vec<TrialPeriod>,
    termination_requests: usize,
}

struct ExpiryDates {
    current: i64,
    license: Option<i64>,
    setup: Option<i64>,
    fallback: i64,
    current_error: bool,
    calls: Vec<String>,
}

impl TrialExpiryDateSource for ExpiryDates {
    type Error = &'static str;

    fn current_day(&mut self) -> Result<i64, Self::Error> {
        self.calls.push("current".to_owned());
        if self.current_error {
            Err("current day unavailable")
        } else {
            Ok(self.current)
        }
    }

    fn modified_day(&mut self, file_name: &str) -> Result<Option<i64>, Self::Error> {
        self.calls.push(file_name.to_owned());
        match file_name {
            "license.ini" => Ok(self.license),
            "setup.ini" => Ok(self.setup),
            _ => unreachable!("the recovered lookup uses two fixed names"),
        }
    }

    fn executable_comment_day(&mut self) -> Result<i64, Self::Error> {
        self.calls.push("executable-comment".to_owned());
        Ok(self.fallback)
    }
}

fn expiry_dates() -> ExpiryDates {
    ExpiryDates {
        current: 100,
        license: Some(40),
        setup: Some(50),
        fallback: 60,
        current_error: false,
        calls: Vec::new(),
    }
}

impl TrialNoticeStartupAdapter for StartupAdapter {
    fn trial_period(&mut self) -> TrialPeriod {
        self.period_requests += 1;
        self.period
    }

    fn show_trial_notice(&mut self, period: TrialPeriod) -> StartupOutcome {
        self.modal_periods.push(period);
        self.modal_outcome
    }

    fn request_termination(&mut self) {
        self.termination_requests += 1;
    }
}

fn period() -> TrialPeriod {
    TrialPeriod {
        elapsed_days: 4,
        total_days: 30,
    }
}

#[test]
fn activation_scales_remaining_days_and_refreshes_both_labels() {
    let window = Window::new(TrialPeriod {
        elapsed_days: 11,
        total_days: 30,
    });

    assert_eq!(window.progress_position(), 63);
    assert_eq!(window.days_left_label(), "19 days left");
    assert_eq!(window.total_days_label(), "30");
}

#[test]
fn activation_handles_expired_and_zero_length_periods() {
    let expired = Window::new(TrialPeriod {
        elapsed_days: 35,
        total_days: 30,
    });
    assert_eq!(expired.progress_position(), 0);
    assert_eq!(expired.days_left_label(), "0 days left");
    assert_eq!(expired.total_days_label(), "30");

    let zero_length = Window::new(TrialPeriod::default());
    assert_eq!(zero_length.progress_position(), 0);
    assert_eq!(zero_length.days_left_label(), "0 days left");
    assert_eq!(zero_length.total_days_label(), "0");
}

#[test]
fn close_query_reads_the_permission_without_consuming_it() {
    let mut window = Window::new(period());

    assert!(!window.query_close());
    assert!(!window.query_close());
    window.continue_startup();
    assert!(window.query_close());
    assert!(window.query_close());
}

#[test]
fn form_create_is_a_complete_noop_when_expiry_display_is_disabled() {
    let mut window = Window::new(period());
    let mut dates = expiry_dates();

    assert_eq!(window.form_create(false, &mut dates), Ok(false));
    assert!(window.welcome_visible());
    assert!(!window.expiry_message_visible());
    assert_eq!(window.expiry_message(), "");
    assert!(dates.calls.is_empty());
}

#[test]
fn form_create_prefers_license_date_and_formats_expired_days() {
    let mut window = Window::new(period());
    let mut dates = expiry_dates();

    assert_eq!(window.form_create(true, &mut dates), Ok(true));
    assert!(!window.welcome_visible());
    assert!(window.expiry_message_visible());
    assert_eq!(window.expiry_message(), "Trial expired 30 days ago.");
    assert_eq!(dates.calls, vec!["license.ini", "current"]);
}

#[test]
fn form_create_uses_setup_then_comment_fallback_and_clamps_to_zero() {
    let mut setup_window = Window::new(period());
    let mut setup_dates = ExpiryDates {
        license: None,
        setup: Some(80),
        ..expiry_dates()
    };
    assert_eq!(setup_window.form_create(true, &mut setup_dates), Ok(true));
    assert_eq!(setup_window.expiry_message(), "Trial expired 0 days ago.");
    assert_eq!(
        setup_dates.calls,
        vec!["license.ini", "setup.ini", "current"]
    );

    let mut fallback_window = Window::new(period());
    let mut fallback_dates = ExpiryDates {
        license: None,
        setup: None,
        ..expiry_dates()
    };
    assert_eq!(
        fallback_window.form_create(true, &mut fallback_dates),
        Ok(true)
    );
    assert_eq!(
        fallback_window.expiry_message(),
        "Trial expired 10 days ago."
    );
    assert_eq!(
        fallback_dates.calls,
        vec!["license.ini", "setup.ini", "executable-comment", "current"]
    );
}

#[test]
fn form_create_keeps_visibility_changes_when_date_read_fails() {
    let mut window = Window::new(period());
    let mut dates = ExpiryDates {
        current_error: true,
        ..expiry_dates()
    };

    assert_eq!(
        window.form_create(true, &mut dates),
        Err("current day unavailable")
    );
    assert!(!window.welcome_visible());
    assert!(window.expiry_message_visible());
    assert_eq!(window.expiry_message(), "");
}

#[test]
fn buy_now_queues_typed_order_page_and_stops_even_when_launch_fails() {
    let mut window = Window::new(period());
    drop(window.update(Message::BuyNow));
    assert_eq!(window.pending_page(), Some(TrialPage::Order));
    assert_eq!(window.outcome(), Some(StartupOutcome::Stop));
    assert!(window.query_close());
    assert!(!window.is_visible());

    let mut launcher = Launcher {
        fail: true,
        ..Launcher::default()
    };
    assert!(window.launch_pending_page(&mut launcher));
    assert_eq!(launcher.pages, vec![TrialPage::Order]);
    assert!(!window.launch_pending_page(&mut launcher));
}

#[test]
fn continue_closes_without_external_page_or_stop_result() {
    let mut window = Window::new(period());
    window.continue_startup();
    assert_eq!(window.pending_page(), None);
    assert_eq!(window.outcome(), Some(StartupOutcome::Continue));
    assert!(window.query_close());
}

#[test]
fn distributors_queue_the_recovered_typed_page_and_stop() {
    let mut window = Window::new(period());
    window.open_distributors();
    let mut launcher = Launcher::default();
    assert!(window.launch_pending_page(&mut launcher));
    assert_eq!(launcher.pages, vec![TrialPage::Distributors]);
    assert_eq!(window.outcome(), Some(StartupOutcome::Stop));
}

#[test]
fn disabled_startup_gate_has_no_modal_or_termination_side_effects() {
    let mut adapter = StartupAdapter {
        period: period(),
        modal_outcome: StartupOutcome::Stop,
        period_requests: 0,
        modal_periods: Vec::new(),
        termination_requests: 0,
    };
    assert_eq!(
        run_startup_gate(false, &mut adapter),
        StartupOutcome::Continue
    );
    assert_eq!(adapter.period_requests, 0);
    assert!(adapter.modal_periods.is_empty());
    assert_eq!(adapter.termination_requests, 0);
}

#[test]
fn enabled_startup_gate_requests_termination_only_for_stop() {
    let mut stop = StartupAdapter {
        period: period(),
        modal_outcome: StartupOutcome::Stop,
        period_requests: 0,
        modal_periods: Vec::new(),
        termination_requests: 0,
    };
    assert_eq!(run_startup_gate(true, &mut stop), StartupOutcome::Stop);
    assert_eq!(stop.modal_periods, vec![period()]);
    assert_eq!(stop.termination_requests, 1);

    let mut continue_startup = StartupAdapter {
        modal_outcome: StartupOutcome::Continue,
        ..stop
    };
    continue_startup.termination_requests = 0;
    assert_eq!(
        run_startup_gate(true, &mut continue_startup),
        StartupOutcome::Continue
    );
    assert_eq!(continue_startup.termination_requests, 0);
}
