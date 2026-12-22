use super::*;

#[test]
fn every_export_error_names_its_failed_stage() {
    assert_eq!(
        SpiceExportError::Dialog("cancelled".to_owned()).to_string(),
        "save dialog failed: cancelled"
    );
    assert_eq!(
        SpiceExportError::Validation("invalid".to_owned()).to_string(),
        "graph validation failed: invalid"
    );
    assert_eq!(
        SpiceExportError::Generation("unsupported".to_owned()).to_string(),
        "netlist generation failed: unsupported"
    );
    assert_eq!(
        SpiceExportError::Write("disk full".to_owned()).to_string(),
        "file write failed: disk full"
    );
}

mod export_create_tests {
    use super::*;

    fn group(value: f64) -> AnalysisSettingsGroup {
        AnalysisSettingsGroup {
            flags: vec![1, 2],
            values: vec![value],
            bytes: vec![7],
            text: "sine".to_owned(),
        }
    }

    #[test]
    fn each_group_is_ticked_only_when_one_of_its_fields_differs() {
        let live = [group(1.0), group(2.0), group(3.0)];
        let reference = [group(1.0), group(9.0), group(3.0)];

        let (changed, removed) = create_spice_export_dialog(
            [&live[0], &live[1], &live[2]],
            [&reference[0], &reference[1], &reference[2]],
            true,
        );

        assert_eq!(
            changed,
            ChangedAnalysisGroups {
                first: false,
                second: true,
                third: false,
            }
        );
        assert!(removed.is_empty());
    }

    #[test]
    fn an_unchanged_circuit_still_ticks_the_first_group() {
        let live = [group(1.0), group(2.0), group(3.0)];

        let (changed, _) = create_spice_export_dialog(
            [&live[0], &live[1], &live[2]],
            [&live[0], &live[1], &live[2]],
            true,
        );

        assert_eq!(
            changed,
            ChangedAnalysisGroups {
                first: true,
                second: false,
                third: false,
            }
        );
    }

    #[test]
    fn the_extended_targets_are_removed_from_the_highest_index_down() {
        let live = [group(1.0), group(2.0), group(3.0)];

        let (_, removed) = create_spice_export_dialog(
            [&live[0], &live[1], &live[2]],
            [&live[0], &live[1], &live[2]],
            false,
        );

        assert_eq!(removed, EXTENDED_TARGET_INDEXES.to_vec());
        assert!(removed.windows(2).all(|pair| pair[0] > pair[1]));
    }
}

mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct FakeDialog {
        selected: Option<PathBuf>,
        requests: Vec<SaveDialogRequest>,
    }

    impl SaveDialogAdapter for FakeDialog {
        fn select_path(&mut self, request: &SaveDialogRequest) -> Result<Option<PathBuf>, String> {
            self.requests.push(request.clone());
            Ok(self.selected.clone())
        }
    }

    #[derive(Debug, Default)]
    struct FakeProbe {
        source_exists: bool,
    }

    impl PathProbe for FakeProbe {
        fn directory_exists(&self, _path: &Path) -> bool {
            self.source_exists
        }
    }

    #[derive(Debug, Default)]
    struct FakeWriter {
        writes: Vec<(PathBuf, String)>,
    }

    impl FileWriter for FakeWriter {
        fn write(&mut self, path: &Path, contents: &str) -> Result<(), String> {
            self.writes.push((path.to_path_buf(), contents.to_owned()));
            Ok(())
        }
    }

    #[derive(Debug, Default)]
    struct FakeProgress {
        events: Vec<String>,
    }

    impl ProgressReporter for FakeProgress {
        fn show(&mut self, caption: &str) {
            self.events.push(format!("show:{caption}"));
        }

        fn close(&mut self) {
            self.events.push("close".to_owned());
        }
    }

    #[derive(Debug, Default)]
    struct FakeBackend {
        validate_error: Option<String>,
        generate_error: Option<String>,
        calls: Vec<String>,
    }

    impl NetlistBackend for FakeBackend {
        type Graph = String;
        type AnalysisState = String;
        type ExportObject = String;

        fn validate(&mut self, graph: &Self::Graph) -> Result<(), String> {
            self.calls.push(format!("validate:{graph}"));
            self.validate_error
                .as_ref()
                .map_or(Ok(()), |error| Err(error.clone()))
        }

        fn generate(
            &mut self,
            target: SpiceTarget,
            macro_mode: MacroMode,
            graph: &Self::Graph,
            analysis_state: &Self::AnalysisState,
            export_object: &Self::ExportObject,
        ) -> Result<GeneratedNetlist, String> {
            self.calls.push(format!(
                "generate:{target}:{macro_mode:?}:{graph}:{analysis_state}:{export_object}"
            ));
            if let Some(error) = &self.generate_error {
                return Err(error.clone());
            }
            Ok(GeneratedNetlist {
                title: "Circuit".to_owned(),
                statements: vec!["R1 1 0 1k".to_owned()],
                libraries: vec!["models.lib".to_owned()],
                analysis: AnalysisDirectives {
                    transient: Some(".TRAN 1n 10n".to_owned()),
                    dc_transfer: Some(".DC V1 0 5 1".to_owned()),
                    ac_transfer: Some(".AC DEC 10 1 1Meg".to_owned()),
                },
                scope: ExportScope::Circuit,
            })
        }
    }

    fn context() -> ExportContext<'static, String, String, String> {
        static GRAPH: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| "graph".to_owned());
        static ANALYSIS: std::sync::LazyLock<String> =
            std::sync::LazyLock::new(|| "analysis".to_owned());
        static EXPORT: std::sync::LazyLock<String> =
            std::sync::LazyLock::new(|| "caller".to_owned());
        ExportContext {
            graph: &GRAPH,
            analysis_state: &ANALYSIS,
            export_object: &EXPORT,
        }
    }

    #[test]
    fn target_index_mapping_preserves_unsupported_destination() {
        let mut value = "unchanged".to_owned();
        map_target_filename_infix(&mut value, 99);
        assert_eq!(value, "unchanged");
        for (index, expected) in [
            ".tina.",
            ".pspice.",
            ".ltspice.",
            ".simetrix.",
            ".simplis.",
            ".xyce.",
        ]
        .into_iter()
        .enumerate()
        {
            map_target_filename_infix(&mut value, index);
            assert_eq!(value, expected);
        }
    }

    #[test]
    fn save_dialog_cancel_stops_before_backend_and_write() {
        let window = Window::new(
            PathBuf::from("C:/design/main.tsc"),
            PathBuf::from("C:/User Examples"),
            "cir",
        );
        let mut dialog = FakeDialog::default();
        let mut backend = FakeBackend::default();
        let mut writer = FakeWriter::default();
        let mut progress = FakeProgress::default();
        let outcome = window.export(
            &mut dialog,
            &FakeProbe {
                source_exists: true,
            },
            &mut backend,
            &mut writer,
            &mut progress,
            context(),
        );
        assert_eq!(outcome, Ok(ExportClickOutcome::Cancelled));
        assert_eq!(dialog.requests[0].suggested_file_name, "main.tina.cir");
        assert_eq!(dialog.requests[0].initial_directory, Path::new("C:/design"));
        assert!(backend.calls.is_empty());
        assert!(writer.writes.is_empty());
        assert!(progress.events.is_empty());
    }

    #[test]
    fn accepted_export_routes_options_and_writes_after_generation() {
        let mut window = Window::new(
            PathBuf::from("C:/missing/main.tsc"),
            PathBuf::from("C:/User Examples"),
            ".cir",
        );
        drop(window.update(Message::TargetSelected(SpiceTarget::Xyce)));
        drop(window.update(Message::MacroModeSelected(MacroMode::Content)));
        drop(window.update(Message::AnalysisChanged(AnalysisKind::DcTransfer, true)));
        let output = PathBuf::from("C:/out/main.xyce.cir");
        let mut dialog = FakeDialog {
            selected: Some(output.clone()),
            requests: Vec::new(),
        };
        let mut backend = FakeBackend::default();
        let mut writer = FakeWriter::default();
        let mut progress = FakeProgress::default();
        let outcome = window.export(
            &mut dialog,
            &FakeProbe::default(),
            &mut backend,
            &mut writer,
            &mut progress,
            context(),
        );
        assert_eq!(outcome, Ok(ExportClickOutcome::Written(output.clone())));
        assert_eq!(
            dialog.requests[0].initial_directory,
            Path::new("C:/User Examples")
        );
        assert!(backend.calls[1].contains("generate:Xyce:Content"));
        assert_eq!(progress.events, ["show:Exporting...", "close"]);
        assert_eq!(writer.writes[0].0, output);
        assert!(writer.writes[0].1.contains("Circuit (Xyce format)"));
        assert!(writer.writes[0].1.contains(".DC V1 0 5 1"));
        assert!(writer.writes[0].1.contains(".TRAN 1n 10n"));
        assert!(!writer.writes[0].1.contains(".AC DEC"));
        assert!(writer.writes[0].1.contains(".INC \"models.lib\""));
        assert!(writer.writes[0].1.ends_with(".END\n"));
    }

    #[test]
    fn validation_and_generation_failures_do_not_write_partial_files() {
        let window = Window::new(PathBuf::from("main.tsc"), PathBuf::from("examples"), "cir");
        let output = PathBuf::from("out.cir");
        let mut dialog = FakeDialog {
            selected: Some(output),
            requests: Vec::new(),
        };
        let mut backend = FakeBackend {
            validate_error: Some("invalid graph".to_owned()),
            ..FakeBackend::default()
        };
        let mut writer = FakeWriter::default();
        let mut progress = FakeProgress::default();
        let validation = window.export(
            &mut dialog,
            &FakeProbe::default(),
            &mut backend,
            &mut writer,
            &mut progress,
            context(),
        );
        assert_eq!(
            validation,
            Err(SpiceExportError::Validation("invalid graph".to_owned()))
        );
        assert!(progress.events.is_empty());
        assert!(writer.writes.is_empty());

        backend.validate_error = None;
        backend.generate_error = Some("unsupported device".to_owned());
        let generation = window.export(
            &mut dialog,
            &FakeProbe::default(),
            &mut backend,
            &mut writer,
            &mut progress,
            context(),
        );
        assert_eq!(
            generation,
            Err(SpiceExportError::Generation(
                "unsupported device".to_owned()
            ))
        );
        assert_eq!(progress.events, ["show:Exporting...", "close"]);
        assert!(writer.writes.is_empty());
    }
}
