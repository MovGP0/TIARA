use std::future::Future;
use std::task::{Context, Poll, Waker};

use super::*;

#[derive(Default)]
struct Backend {
    stop_count: usize,
    fail: bool,
}

impl OllamaDownloadBackend for Backend {
    fn stop_downloader(&mut self) -> BackendFuture<'_, Result<(), BackendError>> {
        self.stop_count += 1;
        let result = if self.fail {
            Err(BackendError("stop failed".to_owned()))
        } else {
            Ok(())
        };
        Box::pin(async move { result })
    }
}

fn window(mode: u32) -> OllamaDownloadWindow {
    OllamaDownloadWindow::new(mode, "embed", "tina", "supplied")
}

#[test]
fn update_routes_combo_start_and_cancel_messages() {
    let mut window = window(4);
    window.update(Message::ComboModelChanged("chosen".to_owned()));
    assert_eq!(window.combo_model, "chosen");

    window.update(Message::Start);
    assert_eq!(window.take_pending_action(), Some(PendingAction::Start));
    window.update(Message::Cancel);
    assert_eq!(window.take_pending_action(), Some(PendingAction::Cancel));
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
fn start_queues_bit_selected_models_in_source_order() {
    let mut window = window(2 | 8 | 0x10);
    assert_eq!(window.start_click(), StartOutcome::Queued(3));
    assert!(window.activity.timer_enabled);
    assert_eq!(
        window
            .queue
            .iter()
            .map(|descriptor| descriptor.model.as_str())
            .collect::<Vec<_>>(),
        vec!["embed", "tina", "supplied"]
    );
}

#[test]
fn form_create_resets_the_owned_queue_and_download_activity_state() {
    let mut window = window(2);
    window.queue.push_back(ModelDescriptor {
        model: "queued".to_owned(),
    });
    window.current_model = Some(ModelDescriptor {
        model: "current".to_owned(),
    });
    window.activity.downloader_running = true;
    window.activity.queue_dispatch_in_progress = true;
    window.activity.timer_enabled = true;

    window.form_create();

    assert!(window.queue.is_empty());
    assert_eq!(window.current_model, None);
    assert!(!window.activity.downloader_running);
    assert!(!window.activity.queue_dispatch_in_progress);
    assert!(window.activity.timer_enabled);
}

#[test]
fn form_close_always_selects_the_free_action() {
    let window = window(2);

    for mut action in [
        CloseAction::None,
        CloseAction::Hide,
        CloseAction::Free,
        CloseAction::Minimize,
    ] {
        window.form_close(&mut action);
        assert_eq!(action, CloseAction::Free);
    }
}

#[test]
fn form_destroy_releases_models_and_stops_an_active_downloader() {
    let mut window = window(2);
    window.queue.push_back(ModelDescriptor {
        model: "queued".to_owned(),
    });
    window.current_model = Some(ModelDescriptor {
        model: "current".to_owned(),
    });
    window.activity.timer_enabled = true;
    window.activity.downloader_running = true;
    let mut backend = Backend::default();

    assert_eq!(block_on(window.form_destroy(&mut backend)), Ok(()));

    assert!(window.queue.is_empty());
    assert_eq!(window.current_model, None);
    assert!(!window.activity.timer_enabled);
    assert!(!window.activity.downloader_running);
    assert_eq!(backend.stop_count, 1);
}

#[test]
fn form_destroy_keeps_completed_cleanup_when_process_stop_fails() {
    let mut window = window(2);
    window.queue.push_back(ModelDescriptor {
        model: "queued".to_owned(),
    });
    window.current_model = Some(ModelDescriptor {
        model: "current".to_owned(),
    });
    window.activity.timer_enabled = true;
    window.activity.downloader_running = true;
    let mut backend = Backend {
        fail: true,
        ..Backend::default()
    };

    assert!(block_on(window.form_destroy(&mut backend)).is_err());

    assert!(window.queue.is_empty());
    assert_eq!(window.current_model, None);
    assert!(!window.activity.timer_enabled);
    assert!(window.activity.downloader_running);
    assert_eq!(backend.stop_count, 1);
}

#[test]
fn form_show_populates_and_selects_the_first_model_only_for_exact_mode_four() {
    let mut window = window(4);
    let models = vec!["first".to_owned(), "second".to_owned()];

    window.form_show(&models);

    assert_eq!(window.available_models, models);
    assert_eq!(window.combo_model, "first");
    assert!(window.selector.visible);
    assert!(window.selector.enabled);
    assert!(window.memo_lines.is_empty());
}

#[test]
fn form_show_hides_selector_and_appends_each_requested_missing_model_message() {
    let mut window = window(1 | 2 | 8 | 0x10);
    window.memo_lines.push("existing".to_owned());

    window.form_show(&["ignored".to_owned()]);

    assert!(!window.selector.visible);
    assert!(!window.selector.enabled);
    assert!(window.available_models.is_empty());
    assert_eq!(
        window.memo_lines,
        vec![
            "existing",
            "No model found!",
            "No embeddings model found!",
            "Tina LLM model not found. Press Start to download the model...!",
            "Model supplied not found. Press Start to download the model...!",
        ]
    );
}

#[test]
fn idle_timer_disables_itself_or_starts_the_first_queued_model() {
    let mut idle = window(2);
    idle.activity.timer_enabled = true;
    assert!(idle.timer_tick(None).is_empty());
    assert!(!idle.activity.timer_enabled);

    let mut queued = window(2);
    queued.queue.push_back(ModelDescriptor {
        model: "first".to_owned(),
    });
    queued.queue.push_back(ModelDescriptor {
        model: "second".to_owned(),
    });
    assert_eq!(
        queued.timer_tick(None),
        vec![TimerEffect::StartDownload("first".to_owned())]
    );
    assert_eq!(
        queued
            .current_model
            .as_ref()
            .map(|item| item.model.as_str()),
        Some("first")
    );
    assert_eq!(queued.queue.len(), 1);
    assert!(queued.activity.downloader_running);
    assert!(!queued.activity.queue_dispatch_in_progress);
    assert_eq!(queued.memo_lines, vec!["Downloading model: 'first' ... "]);
}

#[test]
fn busy_timer_yields_without_changing_download_state() {
    let mut window = window(2);
    window.activity.queue_dispatch_in_progress = true;
    window.queue.push_back(ModelDescriptor {
        model: "queued".to_owned(),
    });

    assert_eq!(window.timer_tick(None), vec![TimerEffect::YieldToUi]);
    assert_eq!(window.queue.len(), 1);
    assert!(!window.activity.downloader_running);
}

#[test]
fn running_timer_updates_progress_and_forwards_model_list() {
    let mut window = window(2);
    window.current_model = Some(ModelDescriptor {
        model: "granite".to_owned(),
    });
    window.activity.downloader_running = true;
    window.memo_lines.push("starting".to_owned());

    let effects = window.timer_tick(Some(
        r#"{"percent":100,"total":20,"completed":5,"model_list":["a"],"digest":"sha256:abcdef","finished":0}"#,
    ));

    assert_eq!(window.progress_percent, 99);
    assert_eq!(
        window.memo_lines,
        vec!["Downloading model:  'granite'  sha256:...def [5 / 20]"]
    );
    assert_eq!(
        effects,
        vec![TimerEffect::UpdateModelList(serde_json::json!(["a"]))]
    );
    assert!(window.activity.downloader_running);
}

#[test]
fn completed_and_already_downloaded_reports_stop_the_downloader() {
    let mut completed = window(2);
    completed.current_model = Some(ModelDescriptor {
        model: "complete".to_owned(),
    });
    completed.activity.downloader_running = true;
    completed.memo_lines.push("starting".to_owned());
    assert_eq!(
        completed.timer_tick(Some(
            r#"{"total":20,"completed":20,"digest":"123456","finished":1}"#
        )),
        vec![TimerEffect::StopDownloader]
    );
    assert_eq!(completed.progress_percent, 100);
    assert_eq!(
        completed.memo_lines,
        vec!["Downloading model:  'complete'  sha256:...456  completed"]
    );
    assert!(!completed.activity.downloader_running);

    let mut present = window(2);
    present.current_model = Some(ModelDescriptor {
        model: "present".to_owned(),
    });
    present.activity.downloader_running = true;
    assert_eq!(
        present.timer_tick(Some(r#"{"digest":"abcdef","finished":2}"#)),
        vec![TimerEffect::StopDownloader]
    );
    assert_eq!(present.memo_lines, vec!["Model present already downloaded"]);
}

#[test]
fn error_report_disables_timer_clears_queue_and_preserves_error_value() {
    let mut window = window(2);
    window.activity.timer_enabled = true;
    window.activity.downloader_running = true;
    window.queue.push_back(ModelDescriptor {
        model: "queued".to_owned(),
    });

    assert_eq!(
        window.timer_tick(Some(r#"{"error":"network"}"#)),
        vec![TimerEffect::ShowError(Value::String("network".to_owned()))]
    );
    assert!(!window.activity.timer_enabled);
    assert!(window.queue.is_empty());
    assert_eq!(window.memo_lines, vec!["Error occured"]);
    assert!(window.activity.downloader_running);
}

#[test]
fn missing_or_invalid_result_is_a_running_noop() {
    let mut window = window(2);
    window.activity.downloader_running = true;

    assert!(window.timer_tick(None).is_empty());
    assert!(window.timer_tick(Some("not json")).is_empty());
    assert!(window.activity.downloader_running);
    assert!(window.memo_lines.is_empty());
}

#[test]
fn exact_mode_four_queues_unvalidated_combo_text() {
    let mut window = window(4);
    assert_eq!(window.start_click(), StartOutcome::Queued(1));
    assert_eq!(
        window.queue.front().map(|item| item.model.as_str()),
        Some("")
    );
}

#[test]
fn nonempty_queue_is_noop_while_unsupported_mode_still_enables_timer() {
    let mut active = window(2);
    active.queue.push_back(ModelDescriptor {
        model: "existing".to_owned(),
    });
    assert_eq!(active.start_click(), StartOutcome::QueueAlreadyActive);
    assert!(!active.activity.timer_enabled);
    assert_eq!(active.queue.len(), 1);

    let mut unsupported = window(1);
    assert_eq!(unsupported.start_click(), StartOutcome::Queued(0));
    assert!(unsupported.activity.timer_enabled);
}

#[test]
fn cancel_disables_timer_stops_only_active_downloader_and_preserves_queue() {
    let mut window = window(2);
    window.activity.timer_enabled = true;
    window.activity.downloader_running = true;
    window.queue.push_back(ModelDescriptor {
        model: "queued".to_owned(),
    });
    let mut backend = Backend::default();
    assert_eq!(block_on(window.cancel_bound_event(&mut backend)), Ok(()));
    assert!(!window.activity.timer_enabled);
    assert!(!window.activity.downloader_running);
    assert_eq!(window.queue.len(), 1);
    assert_eq!(backend.stop_count, 1);

    assert_eq!(block_on(window.cancel_bound_event(&mut backend)), Ok(()));
    assert_eq!(backend.stop_count, 1);
}

#[test]
fn failed_process_stop_keeps_running_state_after_timer_shutdown() {
    let mut window = window(2);
    window.activity.timer_enabled = true;
    window.activity.downloader_running = true;
    let mut backend = Backend {
        fail: true,
        ..Backend::default()
    };
    assert!(block_on(window.cancel_bound_event(&mut backend)).is_err());
    assert!(!window.activity.timer_enabled);
    assert!(window.activity.downloader_running);
}
