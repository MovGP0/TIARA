use std::path::Path;

use super::*;

#[test]
fn update_routes_each_decrypt_dialog_message() {
    let mut window = Window::default();
    let messages = [
        Message::SourceFolderChanged("source".to_owned()),
        Message::TargetFolderChanged("target".to_owned()),
        Message::TargetPrefixChanged("prefix".to_owned()),
        Message::TargetSameChanged(true),
        Message::SourceFolderSelected(Some(PathBuf::from("selected-source"))),
        Message::SourceFolderSelected(None),
        Message::TargetFolderSelected(Some(PathBuf::from("selected-target"))),
        Message::TargetFolderSelected(None),
        Message::Accept,
        Message::Cancel,
        Message::Help,
    ];
    for message in messages {
        drop(window.update(message));
    }
    drop(window.update(Message::BrowseSourceFolder));
    drop(window.update(Message::BrowseTargetFolder));
    assert_eq!(window.source_folder, "selected-source");
    assert_eq!(window.target_folder, "selected-target");
}

#[test]
fn create_clears_only_the_settings_loaded_marker() {
    let mut window = Window {
        settings_loaded: true,
        ..Window::default()
    };

    window.initialize_decrypt_circuits_dialog();

    assert!(!window.settings_loaded);
    assert_eq!(window.target_prefix, "_m");
}

#[test]
fn show_loads_all_three_stored_values() {
    let mut window = Window::default();
    let settings = StoredSettings {
        source_folder: "source".to_owned(),
        target_folder: "target".to_owned(),
        target_prefix: "_decoded".to_owned(),
    };

    window.load_decrypt_circuits_settings(&settings);

    assert_eq!(window.source_folder, "source");
    assert_eq!(window.target_folder, "target");
    assert_eq!(window.target_prefix, "_decoded");
    assert!(window.settings_loaded);
}

#[test]
fn accepted_settings_override_only_the_staged_target() {
    let mut window = Window {
        source_folder: "source".to_owned(),
        target_folder: "visible target".to_owned(),
        target_prefix: "_m".to_owned(),
        target_same: true,
        ..Window::default()
    };

    window.stage_accepted_settings();

    assert_eq!(window.target_folder, "visible target");
    assert_eq!(
        window.accepted_request,
        Some(DecryptCircuitsRequest {
            source_folder: "source".to_owned(),
            target_folder: "source".to_owned(),
            target_prefix: "_m".to_owned(),
        })
    );
}

#[test]
fn canceled_folder_result_keeps_visible_edits() {
    let mut window = Window {
        source_folder: "source".to_owned(),
        target_folder: "target".to_owned(),
        ..Window::default()
    };

    let _source_task = window.update(Message::SourceFolderSelected(None));
    let _target_task = window.update(Message::TargetFolderSelected(None));

    assert_eq!(window.source_folder, "source");
    assert_eq!(window.target_folder, "target");
}

#[test]
fn accepted_folder_results_replace_only_the_matching_edit() {
    let mut window = Window {
        source_folder: "source".to_owned(),
        target_folder: "target".to_owned(),
        ..Window::default()
    };

    let _source_task = window.update(Message::SourceFolderSelected(Some(PathBuf::from(
        "new source",
    ))));
    assert_eq!(
        window.source_folder,
        Path::new("new source").to_string_lossy()
    );
    assert_eq!(window.target_folder, "target");

    let _target_task = window.update(Message::TargetFolderSelected(Some(PathBuf::from(
        "new target",
    ))));
    assert_eq!(
        window.source_folder,
        Path::new("new source").to_string_lossy()
    );
    assert_eq!(
        window.target_folder,
        Path::new("new target").to_string_lossy()
    );
}

#[derive(Default)]
struct Transformer {
    paths: Vec<(PathBuf, PathBuf)>,
    skip_first: bool,
}

impl CircuitTransformer for Transformer {
    fn rewrite(&mut self, source: &Path, target: &Path) -> Result<bool, String> {
        self.paths
            .push((source.to_path_buf(), target.to_path_buf()));
        let write = !self.skip_first || self.paths.len() > 1;
        Ok(write)
    }
}

#[test]
fn batch_uses_first_dot_stem_skips_failed_load_and_cancels_between_files() {
    let request = DecryptCircuitsRequest {
        source_folder: "source".to_owned(),
        target_folder: "target".to_owned(),
        target_prefix: "_m".to_owned(),
    };
    let sources = vec![
        PathBuf::from("source/filter.old.tsc"),
        PathBuf::from("source/amplifier.tsc"),
    ];
    let mut transformer = Transformer {
        skip_first: true,
        ..Transformer::default()
    };
    let mut progress = Vec::new();
    let mut cancellation_checks = 0;

    let result = process_circuit_paths(
        &request,
        &sources,
        2,
        &mut transformer,
        || {
            cancellation_checks += 1;
            cancellation_checks == 1
        },
        |value| progress.push(value),
    )
    .expect("batch");

    assert_eq!(
        result,
        DecryptBatchResult {
            discovered: 2,
            processed: 1,
            written: 0,
            cancelled: true,
        }
    );
    assert_eq!(
        transformer.paths,
        [(
            PathBuf::from("source/filter.old.tsc"),
            PathBuf::from("target/filter_m.tsc")
        )]
    );
    assert_eq!(
        progress,
        [
            BatchProgress {
                current: 0,
                total: 2,
            },
            BatchProgress {
                current: 1,
                total: 2,
            },
        ]
    );
}

#[test]
fn accepted_empty_source_persists_settings_and_reports_zero_progress() {
    let mut window = Window {
        accepted_request: Some(DecryptCircuitsRequest {
            source_folder: "missing-tiara-decrypt-source".to_owned(),
            target_folder: "target".to_owned(),
            target_prefix: "_decoded".to_owned(),
        }),
        ..Window::default()
    };
    let mut transformer = Transformer::default();
    let mut progress = Vec::new();

    let result = window
        .run_accepted_batch(&mut transformer, || false, |value| progress.push(value))
        .expect("batch");

    assert_eq!(result, DecryptBatchResult::default());
    assert_eq!(progress, [BatchProgress::default()]);
    assert_eq!(window.source_folder, "missing-tiara-decrypt-source");
    assert_eq!(window.target_folder, "target");
    assert_eq!(window.target_prefix, "_decoded");
}
