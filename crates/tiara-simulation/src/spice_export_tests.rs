use super::*;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn offered_targets_apply_the_recovered_extended_setting_filter() {
    assert_eq!(
        SpiceTarget::offered(false),
        [SpiceTarget::Tina, SpiceTarget::PSpice]
    );
    assert_eq!(SpiceTarget::offered(true), SpiceTarget::ALL);
    let defaults = AnalysisSettingsGroup::default();
    for enabled in [false, true] {
        let (_, removed) = create_spice_export_dialog([&defaults; 3], [&defaults; 3], enabled);
        let expected: Vec<_> = SpiceTarget::ALL
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !removed.contains(index))
            .map(|(_, target)| target)
            .collect();
        assert_eq!(SpiceTarget::offered(enabled), expected);
    }
}

fn generated() -> GeneratedNetlist {
    GeneratedNetlist {
        title: "Owned circuit".into(),
        statements: vec!["R1 1 0 1k".into()],
        libraries: vec!["owned models.lib".into()],
        analysis: AnalysisDirectives {
            transient: Some(".TRAN 1n 10n".into()),
            dc_transfer: Some(".DC V1 0 5 1".into()),
            ac_transfer: Some(".AC DEC 10 1 1Meg".into()),
        },
        scope: ExportScope::Circuit,
    }
}

#[test]
fn target_identity_filename_mapping_and_serialized_options_keep_the_reference_order() {
    for (index, target, infix, name, serialized) in [
        (0, SpiceTarget::Tina, ".tina.", "Tina", "tina"),
        (1, SpiceTarget::PSpice, ".pspice.", "PSpice", "pSpice"),
        (2, SpiceTarget::LtSpice, ".ltspice.", "LTSpice", "ltSpice"),
        (
            3,
            SpiceTarget::Simetrix,
            ".simetrix.",
            "SIMetrix",
            "simetrix",
        ),
        (4, SpiceTarget::Simplis, ".simplis.", "SIMPLIS", "simplis"),
        (5, SpiceTarget::Xyce, ".xyce.", "Xyce", "xyce"),
    ] {
        assert_eq!(SpiceTarget::ALL[index], target);
        assert_eq!(SpiceTarget::try_from(index), Ok(target));
        let mut mapped = String::new();
        map_target_filename_infix(&mut mapped, index);
        assert_eq!(mapped, infix);
        assert_eq!(target.to_string(), name);
        assert_eq!(
            serde_json::to_string(&target).unwrap(),
            format!("\"{serialized}\"")
        );
        assert_eq!(
            serde_json::from_str::<SpiceTarget>(&format!("\"{serialized}\"")).unwrap(),
            target
        );
        assert_eq!(
            proposed_file_name(Path::new("folder/owned.tsc"), target, ".cir"),
            format!("owned{infix}cir")
        );
    }
    let mut mapped = "kept".to_owned();
    map_target_filename_infix(&mut mapped, usize::MAX);
    assert_eq!(mapped, "kept");
    assert!(SpiceTarget::try_from(6).is_err());
    assert!(serde_json::from_str::<SpiceTarget>("\"invented\"").is_err());
    assert_eq!(
        serde_json::to_string(&MacroMode::Content).unwrap(),
        "\"content\""
    );
    assert_eq!(
        proposed_file_name(Path::new(""), SpiceTarget::Tina, DEFAULT_EXTENSION),
        ".tina.cir"
    );
}

#[test]
fn every_analysis_mask_preserves_dc_ac_transient_order_and_omits_missing_directives() {
    assert_eq!(AnalysisSelection::transient_default().mask(), 1);
    for mask in 0..8 {
        let mut selection = AnalysisSelection::default();
        for (kind, bit) in [
            (AnalysisKind::Transient, 1),
            (AnalysisKind::DcTransfer, 4),
            (AnalysisKind::AcTransfer, 2),
        ] {
            selection.set(kind, mask & bit != 0);
            assert_eq!(selection.contains(kind), mask & bit != 0);
        }
        assert_eq!(selection.mask(), mask);
        let text = assemble_netlist(SpiceTarget::Tina, selection, &generated());
        let directives = text
            .lines()
            .filter(|line| {
                line.starts_with(".DC ") || line.starts_with(".AC ") || line.starts_with(".TRAN ")
            })
            .collect::<Vec<_>>();
        let mut expected = Vec::new();
        if mask & 4 != 0 {
            expected.push(".DC V1 0 5 1");
        }
        if mask & 2 != 0 {
            expected.push(".AC DEC 10 1 1Meg");
        }
        if mask & 1 != 0 {
            expected.push(".TRAN 1n 10n");
        }
        assert_eq!(directives, expected);
        selection.set(AnalysisKind::Transient, false);
        assert_eq!(selection.mask(), mask & !1);
    }
    let mut missing = generated();
    missing.analysis.transient = None;
    assert!(
        !assemble_netlist(
            SpiceTarget::Tina,
            AnalysisSelection::transient_default(),
            &missing
        )
        .contains(".TRAN")
    );
}

#[test]
fn exact_headers_library_directives_blank_lines_and_macro_terminators_are_shared() {
    let generated = generated();
    assert_eq!(
        assemble_netlist(
            SpiceTarget::Tina,
            AnalysisSelection::transient_default(),
            &generated
        ),
        "Owned circuit (TINA Netlist Editor format)\n.TRAN 1n 10n\nR1 1 0 1k\n.LIB \"owned models.lib\"\n\n.END\n"
    );
    for (target, header) in [
        (SpiceTarget::Tina, " (TINA Netlist Editor format)"),
        (SpiceTarget::PSpice, " (PSpice format)"),
        (SpiceTarget::LtSpice, " (LTSpice format)"),
        (SpiceTarget::Simetrix, " (SIMetrix format)"),
        (SpiceTarget::Simplis, " (Simplis format)"),
        (SpiceTarget::Xyce, " (Xyce format)"),
    ] {
        let text = assemble_netlist(target, AnalysisSelection::default(), &generated);
        assert_eq!(target.header_suffix(), header);
        let declaration = if target == SpiceTarget::Simetrix {
            "*#SIMETRIX\n"
        } else {
            ""
        };
        let comment = if target == SpiceTarget::Simplis {
            "* "
        } else {
            ""
        };
        assert!(text.starts_with(&format!("{comment}Owned circuit{header}\n{declaration}R1")));
        assert!(text.contains(if target == SpiceTarget::Xyce {
            ".INC \"owned models.lib\"\n"
        } else {
            ".LIB \"owned models.lib\"\n"
        }));
        assert_eq!(
            text.contains("\n.LIB\n\n.END\n"),
            target == SpiceTarget::PSpice
        );
        assert!(text.ends_with("\n\n.END\n"));
    }
    for (scope, ending) in [
        (ExportScope::Circuit, ".END\n"),
        (ExportScope::MacroNeedsEnd, ".ENDS\n"),
        (ExportScope::MacroHasEnd, "\n\n"),
    ] {
        let mut model = generated.clone();
        model.scope = scope;
        let text = assemble_netlist(SpiceTarget::Tina, AnalysisSelection::default(), &model);
        assert!(text.ends_with(ending));
        assert_eq!(
            text.lines().filter(|line| line.starts_with(".END")).count(),
            usize::from(scope != ExportScope::MacroHasEnd)
        );
    }
}

#[test]
fn analysis_group_defaults_and_extended_target_filtering_keep_the_source_rules() {
    let base = AnalysisSettingsGroup::default();
    let (changed, removed) =
        create_spice_export_dialog([&base, &base, &base], [&base, &base, &base], false);
    assert_eq!(
        changed,
        ChangedAnalysisGroups {
            first: true,
            second: false,
            third: false
        }
    );
    assert_eq!(removed, [5, 4, 3, 2]);
    for group in [
        AnalysisSettingsGroup {
            flags: vec![1],
            ..base.clone()
        },
        AnalysisSettingsGroup {
            values: vec![0.25],
            ..base.clone()
        },
        AnalysisSettingsGroup {
            bytes: vec![7],
            ..base.clone()
        },
        AnalysisSettingsGroup {
            text: "changed".into(),
            ..base.clone()
        },
    ] {
        let (changed, removed) =
            create_spice_export_dialog([&base, &group, &base], [&base, &base, &base], true);
        assert_eq!(
            changed,
            ChangedAnalysisGroups {
                first: false,
                second: true,
                third: false
            }
        );
        assert!(removed.is_empty());
    }
}

type Events = Rc<RefCell<Vec<String>>>;

struct Backend {
    events: Events,
    failure: &'static str,
}
struct Writer {
    events: Events,
    fail: bool,
    output: String,
}
struct Progress(Events);

impl NetlistBackend for Backend {
    type Graph = String;
    type AnalysisState = u8;
    type ExportObject = bool;
    fn validate(&mut self, graph: &String) -> Result<(), String> {
        self.events.borrow_mut().push(format!("validate:{graph}"));
        if self.failure == "validation" {
            Err("invalid graph".into())
        } else {
            Ok(())
        }
    }
    fn generate(
        &mut self,
        target: SpiceTarget,
        mode: MacroMode,
        graph: &String,
        analysis: &u8,
        object: &bool,
    ) -> Result<GeneratedNetlist, String> {
        self.events.borrow_mut().push(format!(
            "generate:{target}:{mode:?}:{graph}:{analysis}:{object}"
        ));
        if self.failure == "generation" {
            Err("unsupported model".into())
        } else {
            Ok(generated())
        }
    }
}
impl FileWriter for Writer {
    fn write(&mut self, path: &Path, text: &str) -> Result<(), String> {
        self.events
            .borrow_mut()
            .push(format!("write:{}", path.display()));
        if self.fail {
            return Err("storage failed".into());
        }
        self.output = text.into();
        Ok(())
    }
}
impl ProgressReporter for Progress {
    fn show(&mut self, caption: &str) {
        self.0.borrow_mut().push(format!("show:{caption}"));
    }
    fn close(&mut self) {
        self.0.borrow_mut().push("close".into());
    }
}

#[test]
fn export_contract_forwards_options_and_closes_progress_for_success_and_each_failure_stage() {
    for stage in ["success", "validation", "generation", "write"] {
        let events = Events::default();
        let mut backend = Backend {
            events: events.clone(),
            failure: stage,
        };
        let mut writer = Writer {
            events: events.clone(),
            fail: stage == "write",
            output: String::new(),
        };
        let mut progress = Progress(events.clone());
        let graph = "owned graph".to_owned();
        let mut analyses = AnalysisSelection::transient_default();
        analyses.set(AnalysisKind::AcTransfer, true);
        let result = SpiceExporter::export(
            &ExportJob {
                output_path: Path::new("owned.cir"),
                target: SpiceTarget::Xyce,
                analyses,
                macro_mode: MacroMode::Content,
                context: ExportContext {
                    graph: &graph,
                    analysis_state: &6,
                    export_object: &true,
                },
            },
            &mut backend,
            &mut writer,
            &mut progress,
        );
        let calls = events.borrow();
        assert_eq!(calls[0], "validate:owned graph");
        if stage == "validation" {
            assert_eq!(
                result,
                Err(SpiceExportError::Validation("invalid graph".into()))
            );
            assert_eq!(calls.len(), 1);
        } else {
            assert_eq!(
                &calls[1..3],
                [
                    "show:Exporting...",
                    "generate:Xyce:Content:owned graph:6:true"
                ]
            );
            assert_eq!(calls.last().unwrap(), "close");
            assert_eq!(calls.len(), if stage == "generation" { 4 } else { 5 });
            match stage {
                "generation" => assert_eq!(
                    result,
                    Err(SpiceExportError::Generation("unsupported model".into()))
                ),
                "write" => assert_eq!(
                    result,
                    Err(SpiceExportError::Write("storage failed".into()))
                ),
                _ => {
                    assert!(result.is_ok());
                    assert!(writer.output.contains(".AC DEC"));
                    assert!(writer.output.contains(".TRAN"));
                    assert!(!writer.output.contains(".DC "));
                }
            }
        }
        assert_eq!(writer.output.is_empty(), stage != "success");
    }
}

#[test]
fn standard_file_and_path_adapters_use_real_storage_and_report_write_failures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp");
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join(format!("spice-export-contract-{}.cir", std::process::id()));
    let expected = assemble_netlist(
        SpiceTarget::Tina,
        AnalysisSelection::default(),
        &generated(),
    );
    StdFileWriter.write(&path, &expected).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
    assert!(StdPathProbe.directory_exists(&directory));
    assert!(!StdPathProbe.directory_exists(&path));
    assert!(
        StdFileWriter
            .write(&path.join("blocked.cir"), "unwritten")
            .is_err()
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn typed_decks_keep_generated_statements_libraries_and_analysis_order() -> std::io::Result<()> {
    use tiara_format_ports::{Export, ExportMapper, Import};
    fn round_trip<D: Dialect>(
        target: SpiceTarget,
        dialect: D,
        model: &GeneratedNetlist,
    ) -> std::io::Result<()> {
        let mut analyses = AnalysisSelection::transient_default();
        analyses.set(AnalysisKind::AcTransfer, true);
        analyses.set(AnalysisKind::DcTransfer, true);
        let adapter = DeckAdapter { dialect, analyses };
        let deck = adapter.to_record(model)?;
        let mut output = Vec::new();
        adapter.export(model, &mut output)?;
        assert_eq!(output, assemble_netlist(target, analyses, model).as_bytes());
        assert_eq!(output, deck.encode()?);
        assert_eq!(adapter.import(&output)?, *model);
        assert_eq!(target.writer().checked(analyses, model)?.as_bytes(), output);
        Ok(())
    }
    let mut model = generated();
    model
        .statements
        .push(".UNKNOWN future=7\n+ retained".into());
    model.libraries.push("second.lib".into());
    round_trip(SpiceTarget::Tina, tiara_format_tina_spice::Tina, &model)?;
    round_trip(SpiceTarget::PSpice, tiara_format_pspice::PSpice, &model)?;
    round_trip(SpiceTarget::LtSpice, tiara_format_ltspice::LtSpice, &model)?;
    round_trip(
        SpiceTarget::Simetrix,
        tiara_format_simetrix::Simetrix,
        &model,
    )?;
    model.analysis.transient=Some(".TRAN 1e-9 1e-8 0 1e-9\n.OPTIONS OUTPUT INITIAL_INTERVAL=1e-9 0 1e-9\n.PRINT TRAN FORMAT=CSV PRECISION=17 V(1)".into());
    round_trip(SpiceTarget::Xyce, tiara_format_xyce::Xyce, &model)?;
    model.analysis = AnalysisDirectives {
        transient: Some(
            ".TRAN 1e-8 0\n.OPTIONS PSP_START=0 PSP_END=1e-8 PSP_NPT=11\n.PRINT ALL".into(),
        ),
        ..Default::default()
    };
    model.title = "Ω".repeat(115);
    round_trip(SpiceTarget::Simplis, tiara_format_simplis::Simplis, &model)?;
    Ok(())
}

#[test]
fn invalid_simulator_fields_never_reach_the_writer() {
    use tiara_format_ports::Export;
    let adapter = DeckAdapter {
        dialect: tiara_format_simplis::Simplis,
        analyses: AnalysisSelection::default(),
    };
    for bad in ["missing\"quote.lib", "two\nlines", ""] {
        let mut model = generated();
        model.libraries = vec![bad.into()];
        let mut output = Vec::new();
        assert!(adapter.export(&model, &mut output).is_err());
        assert!(output.is_empty());
    }
    for bad in [".END".to_owned(), "x".repeat(81), "C1 1 0 \0".to_owned()] {
        let mut model = generated();
        model.statements = vec![bad];
        let mut output = Vec::new();
        assert!(adapter.export(&model, &mut output).is_err());
        assert!(output.is_empty());
    }
}

#[test]
fn macro_endings_and_library_trailers_round_trip_with_no_duplicate_ends() -> std::io::Result<()> {
    use tiara_format_ports::{Export, Import};
    let adapter = DeckAdapter {
        dialect: tiara_format_pspice::PSpice,
        analyses: AnalysisSelection::default(),
    };
    for scope in [ExportScope::MacroHasEnd, ExportScope::MacroNeedsEnd] {
        let mut model = GeneratedNetlist {
            title: "Amplifier".into(),
            statements: vec![".SUBCKT X a b".into(), "R1 a b 1k".into()],
            scope,
            libraries: vec!["common.lib".into()],
            analysis: AnalysisDirectives::default(),
        };
        if scope == ExportScope::MacroHasEnd {
            model.statements.push(".ENDS".into());
        }
        let mut bytes = Vec::new();
        adapter.export(&model, &mut bytes)?;
        assert_eq!(String::from_utf8_lossy(&bytes).matches(".ENDS").count(), 1);
        assert_eq!(adapter.import(&bytes)?, model);
    }
    Ok(())
}
