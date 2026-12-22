use std::future::Future;
use std::task::{Context, Poll, Waker};

use super::*;

#[test]
fn every_auto_test_error_has_a_specific_message() {
    assert_eq!(
        AutoTestError::Backend(BackendError("backend error".to_owned())).to_string(),
        "backend error"
    );
    assert_eq!(
        AutoTestError::FailedToLoad(PathBuf::from("fixture.tsc")).to_string(),
        "Failed to load: fixture.tsc"
    );
    assert_eq!(
        AutoTestError::MissingRunState.to_string(),
        "The LLM auto-test run state is missing."
    );
    assert_eq!(
        AutoTestError::NoConfigurations.to_string(),
        "The LLM auto-test has no selected configurations."
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Exists(PathBuf),
    Load(PathBuf),
    Apply(TestConfiguration),
    Progress(Progress),
    Fixture(FixtureCircuit),
    Request(LlmRequest),
    Persist(PathBuf, ReportDocument),
    Complete(CompletionStatus),
    Stop,
}

struct Backend {
    exists: bool,
    load_fails: bool,
    questions: Vec<TestQuestion>,
    events: Vec<Event>,
}

impl Default for Backend {
    fn default() -> Self {
        Self {
            exists: true,
            load_fails: false,
            questions: vec![question(1, "First", "")],
            events: Vec::new(),
        }
    }
}

impl AutoTestBackend for Backend {
    fn test_data_exists<'a>(
        &'a mut self,
        path: &'a Path,
    ) -> BackendFuture<'a, Result<bool, BackendError>> {
        self.events.push(Event::Exists(path.to_path_buf()));
        let exists = self.exists;
        Box::pin(async move { Ok(exists) })
    }

    fn load_questions<'a>(
        &'a mut self,
        path: &'a Path,
    ) -> BackendFuture<'a, Result<Vec<TestQuestion>, BackendError>> {
        self.events.push(Event::Load(path.to_path_buf()));
        let result = if self.load_fails {
            Err(BackendError("invalid JSON".to_owned()))
        } else {
            Ok(self.questions.clone())
        };
        Box::pin(async move { result })
    }

    fn apply_configuration(
        &mut self,
        configuration: TestConfiguration,
    ) -> BackendFuture<'_, Result<(), BackendError>> {
        self.events.push(Event::Apply(configuration));
        Box::pin(async { Ok(()) })
    }

    fn update_progress(
        &mut self,
        progress: Progress,
    ) -> BackendFuture<'_, Result<(), BackendError>> {
        self.events.push(Event::Progress(progress));
        Box::pin(async { Ok(()) })
    }

    fn open_fixture(
        &mut self,
        fixture: FixtureCircuit,
    ) -> BackendFuture<'_, Result<(), BackendError>> {
        self.events.push(Event::Fixture(fixture));
        Box::pin(async { Ok(()) })
    }

    fn dispatch_request(
        &mut self,
        request: LlmRequest,
    ) -> BackendFuture<'_, Result<(), BackendError>> {
        self.events.push(Event::Request(request));
        Box::pin(async { Ok(()) })
    }

    fn persist_report<'a>(
        &'a mut self,
        path: &'a Path,
        report: ReportDocument,
    ) -> BackendFuture<'a, Result<(), BackendError>> {
        self.events.push(Event::Persist(path.to_path_buf(), report));
        Box::pin(async { Ok(()) })
    }

    fn show_completion(
        &mut self,
        status: CompletionStatus,
    ) -> BackendFuture<'_, Result<(), BackendError>> {
        self.events.push(Event::Complete(status));
        Box::pin(async { Ok(()) })
    }

    fn stop_llm(&mut self) -> BackendFuture<'_, Result<(), BackendError>> {
        self.events.push(Event::Stop);
        Box::pin(async { Ok(()) })
    }
}

fn question(item_id: i64, value: &str, comment: &str) -> TestQuestion {
    TestQuestion {
        item_id,
        question: value.to_owned(),
        comment: comment.to_owned(),
        extra: "extra".to_owned(),
    }
}

fn manager() -> AutoTestManager {
    AutoTestManager::new(
        PathBuf::from("tina"),
        PathBuf::from("work"),
        "tina-model",
        "meta-model",
    )
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

#[test]
fn iced_start_message_builds_mask_in_fixed_checkbox_order() {
    let mut window = AutoTestWindow {
        checked_cases: [true, false, true, true],
        ..AutoTestWindow::default()
    };
    window.update(Message::Start);
    assert_eq!(
        window.take_pending_action(),
        Some(PendingAction::Start(ConfigurationMask::from_checked([
            true, false, true, true
        ])))
    );
}

#[test]
fn zero_mask_is_noop_without_backend_work() -> Result<(), AutoTestError> {
    let mut manager = manager();
    let mut backend = Backend::default();
    let outcome = block_on(manager.coordinate_start(ConfigurationMask::default(), &mut backend))?;
    assert_eq!(outcome, None);
    assert!(backend.events.is_empty());
    Ok(())
}

#[test]
fn setup_keeps_configuration_order_and_dispatches_one_request() -> Result<(), AutoTestError> {
    let mut manager = manager();
    let mut backend = Backend::default();
    let outcome = block_on(manager.coordinate_start(
        ConfigurationMask::from_checked([true, true, true, true]),
        &mut backend,
    ))?;
    assert_eq!(outcome, Some(ProgressOutcome::RequestDispatched));
    assert!(manager.active);
    let applied = backend.events.iter().find_map(|event| match event {
        Event::Apply(configuration) => Some(configuration),
        _ => None,
    });
    assert!(matches!(
        applied,
        Some(TestConfiguration {
            label,
            extraction_mode: ExtractionMode::TinaInstructions,
        }) if label == "Local: tina-model"
    ));
    assert!(matches!(backend.events.last(), Some(Event::Request(_))));
    Ok(())
}

#[test]
fn missing_file_still_reaches_progression_without_new_state() {
    let mut manager = manager();
    let mut backend = Backend {
        exists: false,
        ..Backend::default()
    };
    let outcome = block_on(manager.coordinate_start(
        ConfigurationMask::from_checked([true, false, false, false]),
        &mut backend,
    ));
    assert_eq!(outcome, Err(AutoTestError::MissingRunState));
    assert_eq!(backend.events.len(), 1);
}

#[test]
fn skipped_question_opens_fixture_then_dispatches_next_question() -> Result<(), AutoTestError> {
    let mut manager = manager();
    let mut backend = Backend {
        questions: vec![
            question(1, "Skip", "calculate voltage; not processed"),
            question(2, "Send", ""),
        ],
        ..Backend::default()
    };
    let outcome = block_on(manager.coordinate_start(
        ConfigurationMask::from_checked([true, false, false, false]),
        &mut backend,
    ))?;
    assert_eq!(outcome, Some(ProgressOutcome::RequestDispatched));
    assert!(
        backend
            .events
            .contains(&Event::Fixture(FixtureCircuit::CalculateVoltage))
    );
    assert!(matches!(
        backend.events.last(),
        Some(Event::Request(LlmRequest { question, .. })) if question == "Send"
    ));
    Ok(())
}

#[test]
fn no_match_is_recorded_once_and_completion_persists_twice() -> Result<(), AutoTestError> {
    let mut manager = manager();
    let mut backend = Backend {
        questions: vec![question(7, "Only", "")],
        ..Backend::default()
    };
    block_on(manager.coordinate_start(
        ConfigurationMask::from_checked([true, false, false, false]),
        &mut backend,
    ))?;
    let outcome = block_on(manager.advance(&mut backend))?;
    assert_eq!(
        outcome,
        ProgressOutcome::Completed(CompletionStatus::CompletedWithErrors)
    );
    let report = manager.report().ok_or(AutoTestError::MissingRunState)?;
    assert_eq!(
        report
            .entries
            .iter()
            .filter(|entry| matches!(entry, ReportEntry::Failed { .. }))
            .count(),
        1
    );
    assert_eq!(
        backend
            .events
            .iter()
            .filter(|event| matches!(event, Event::Persist(_, _)))
            .count(),
        2
    );
    assert!(matches!(backend.events.last(), Some(Event::Stop)));
    assert!(manager.form_released);
    Ok(())
}

#[test]
fn matched_response_completes_without_failure() -> Result<(), AutoTestError> {
    let mut manager = manager();
    let mut backend = Backend::default();
    block_on(manager.coordinate_start(
        ConfigurationMask::from_checked([false, true, false, false]),
        &mut backend,
    ))?;
    manager.record_response(true)?;
    assert_eq!(
        block_on(manager.advance(&mut backend))?,
        ProgressOutcome::Completed(CompletionStatus::Completed)
    );
    assert!(manager.report().is_some_and(|report| {
        report
            .entries
            .iter()
            .all(|entry| !matches!(entry, ReportEntry::Failed { .. }))
    }));
    Ok(())
}

#[test]
fn cancel_respects_close_query_and_orders_persist_before_stop() -> Result<(), AutoTestError> {
    let window = AutoTestWindow::default();
    let mut manager = manager();
    let mut backend = Backend::default();
    block_on(manager.setup_selected_configurations(
        ConfigurationMask::from_checked([true, false, false, false]),
        &mut backend,
    ))?;
    let event_count = backend.events.len();
    assert!(!block_on(window.cancel_click(
        false,
        &mut manager,
        &mut backend
    ))?);
    assert_eq!(backend.events.len(), event_count);
    assert!(block_on(window.cancel_click(
        true,
        &mut manager,
        &mut backend
    ))?);
    assert!(matches!(
        backend.events.get(event_count),
        Some(Event::Persist(_, _))
    ));
    assert!(matches!(backend.events.last(), Some(Event::Stop)));
    assert!(!manager.active);
    assert!(manager.form_released);
    Ok(())
}
