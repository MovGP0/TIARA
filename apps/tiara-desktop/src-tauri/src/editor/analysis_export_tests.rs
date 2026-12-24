use super::*;
use crate::{Edit, Workspace};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use tiara_circuit::schematic_document::Point;
use tiara_simulation::analysis_request::{Spacing, StartingPoint};

static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

fn editor() -> Editor {
    let mut editor = Editor::default();
    editor.example();
    editor
}

fn transient() -> TransientSettings {
    TransientSettings {
        start_display: "1u".into(),
        end_display: "5u".into(),
        starting_point: StartingPoint::ZeroInitialValues,
        ..TransientSettings::default()
    }
}

fn ac() -> AcTransferSettings {
    AcTransferSettings {
        start_frequency: "1k".into(),
        end_frequency: "10k".into(),
        points: "4".into(),
        sweep_type: Spacing::Linear,
        ..AcTransferSettings::default()
    }
}

fn dc() -> DcTransferSettings {
    let mut settings = DcTransferSettings::default();
    settings.main.input = "V1".into();
    settings.main.end = "12".into();
    settings.main.points = "5".into();
    settings
}

fn selection(kinds: &[AnalysisKind]) -> AnalysisSelection {
    let mut selection = AnalysisSelection::default();
    for kind in kinds {
        selection.set(*kind, true);
    }
    selection
}

struct SettingsFile(PathBuf);
impl SettingsFile {
    fn new() -> Result<Self, String> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        Ok(Self(folder.join(format!(
            "export-analysis-{}-{}.tsm",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ))))
    }
}
impl Drop for SettingsFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn each_validated_group_is_retained_and_selected_export_requests_use_actual_values()
-> Result<(), String> {
    let mut editor = editor();
    let before = serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?;
    editor.prepare_analysis(AnalysisRequest::DcTransfer { settings: dc() })?;
    editor.prepare_analysis(AnalysisRequest::AcTransfer { settings: ac() })?;
    editor.prepare_analysis(AnalysisRequest::Transient {
        settings: transient(),
    })?;
    let settings = editor.analysis_status().settings.unwrap();
    assert_eq!(settings.dc_transfer, dc());
    assert_eq!(settings.ac_transfer, ac());
    assert_eq!(settings.transient, transient());
    let export = editor.prepare_export_analyses(selection(&[
        AnalysisKind::Transient,
        AnalysisKind::DcTransfer,
        AnalysisKind::AcTransfer,
    ]))?;
    assert_eq!(
        export.dc_transfer.as_ref().ok_or("DC")?.main.step,
        ((12.0_f64 - 0.0) / (5.0 - 1.0)).to_string()
    );
    assert_eq!(
        export.ac_transfer.as_ref().ok_or("AC")?.directive(),
        ".AC LIN 4 1k 10k"
    );
    let Analysis::TransientConfigured {
        step,
        stop,
        start,
        initial_state,
        ..
    } = export.transient.as_ref().ok_or("Transient")?
    else {
        return Err("Wrong transient request".into());
    };
    assert_eq!((stop.as_str(), start.as_str()), ("5u", "1u"));
    assert_eq!(
        *initial_state,
        tiara_circuit::spice_netlist::TransientInitialState::Zero
    );
    assert!(
        (expression::evaluate(step).map_err(|error| error.to_string())? - (5e-6 - 1e-6) / 1000.0)
            .abs()
            < 1e-18
    );
    editor.validate_export_analyses(&export)?;
    assert_eq!(
        serde_json::to_value(editor.snapshot()).map_err(|error| error.to_string())?,
        before
    );
    assert!(editor.analysis_status().pages.is_empty());
    Ok(())
}

#[test]
fn invalid_fields_keep_previous_groups_but_a_later_graph_refusal_keeps_validated_settings()
-> Result<(), String> {
    let mut editor = editor();
    editor.prepare_analysis(AnalysisRequest::Transient {
        settings: transient(),
    })?;
    let previous = editor.analysis_status().settings.unwrap();
    let mut invalid = transient();
    invalid.end_display = "negative syntax".into();
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::Transient { settings: invalid })
            .is_err()
    );
    let mut invalid = dc();
    invalid.main.input = "missing source".into();
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::DcTransfer { settings: invalid })
            .is_err()
    );
    let mut invalid = ac();
    invalid.end_frequency = "0".into();
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::AcTransfer { settings: invalid })
            .is_err()
    );
    assert_eq!(editor.analysis_status().settings.unwrap(), previous);
    let part = editor.snapshot().parts[0].id.number();
    editor.edit(Edit::Value {
        id: part,
        value: String::new(),
    })?;
    let next = TransientSettings {
        end_display: "9u".into(),
        ..transient()
    };
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::Transient {
                settings: next.clone()
            })
            .is_err()
    );
    assert_eq!(editor.analysis_status().settings.unwrap().transient, next);
    assert!(editor.analysis_status().can_repeat);
    Ok(())
}

#[test]
fn unselected_groups_are_not_validated_and_nested_logarithmic_dc_is_never_made_linear()
-> Result<(), String> {
    let empty = Editor::default();
    let export = empty.prepare_export_analyses(AnalysisSelection::transient_default())?;
    assert!(
        export.transient.is_some() && export.dc_transfer.is_none() && export.ac_transfer.is_none()
    );
    assert!(
        empty
            .prepare_export_analyses(selection(&[AnalysisKind::DcTransfer]))
            .is_err()
    );
    let mut editor = editor();
    let placed = editor.edit(Edit::Place {
        kind: "V".into(),
        at: Point::new(30, 30),
    })?;
    let voltage = placed.parts.last().ok_or("Voltage source")?;
    let pins = voltage.pin_places();
    let ground = placed
        .parts
        .iter()
        .find(|part| part.kind == "GND")
        .ok_or("Ground")?
        .at;
    editor.edit(Edit::Wire {
        from: pins[0].1,
        to: pins[0].1.moved(0, -8),
    })?;
    editor.edit(Edit::Wire {
        from: pins[1].1,
        to: ground,
    })?;
    let mut settings = dc();
    settings.main.points = "3".into();
    settings.nested.input = "V2".into();
    settings.nested.start = "1".into();
    settings.nested.end = "10".into();
    settings.nested.points = "3".into();
    settings.nested.sweep_type = Spacing::Logarithmic;
    editor.prepare_analysis(AnalysisRequest::DcTransfer { settings })?;
    let export = editor.prepare_export_analyses(selection(&[AnalysisKind::DcTransfer]))?;
    let dc = export.dc_transfer.as_ref().ok_or("DC")?;
    assert!(dc.linear_analysis().is_none());
    let Some(tiara_simulation::dc_sweep::NestedSweep::Logarithmic(range)) = &dc.nested else {
        return Err("Nested logarithmic range was lost".into());
    };
    assert_eq!(
        (
            range.source.as_str(),
            range.from.as_str(),
            range.to.as_str(),
            range.points
        ),
        ("V2", "1", "10", 3)
    );
    Ok(())
}

#[test]
fn prepared_export_checks_source_scope_owner_and_only_selected_setting_changes()
-> Result<(), String> {
    let mut editor = editor();
    editor.prepare_analysis(AnalysisRequest::Transient {
        settings: transient(),
    })?;
    let export = editor.prepare_export_analyses(AnalysisSelection::transient_default())?;
    editor.prepare_analysis(AnalysisRequest::AcTransfer { settings: ac() })?;
    editor.edit(Edit::SelectAll {})?;
    editor.validate_export_analyses(&export)?;
    assert!(self::editor().validate_export_analyses(&export).is_err());
    editor.enter_macro_scope()?;
    assert!(editor.validate_export_analyses(&export).is_err());
    editor.leave_macro_scope()?;
    editor.prepare_analysis(AnalysisRequest::Transient {
        settings: TransientSettings {
            end_display: "8u".into(),
            ..transient()
        },
    })?;
    assert!(
        editor
            .validate_export_analyses(&export)
            .unwrap_err()
            .contains("settings changed")
    );
    let export = editor.prepare_export_analyses(AnalysisSelection::transient_default())?;
    editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(80, 80),
    })?;
    assert!(
        editor
            .validate_export_analyses(&export)
            .unwrap_err()
            .contains("circuit or scope")
    );
    Ok(())
}

#[test]
fn repeat_operating_point_tabs_and_file_loads_keep_their_document_lifecycle() -> Result<(), String>
{
    let file = SettingsFile::new()?;
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::Transient {
            settings: transient(),
        })?;
    workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::Repeat)?;
    assert_eq!(
        workspace
            .active_mut()
            .analysis_status()
            .settings
            .unwrap()
            .transient,
        transient()
    );
    workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::OperatingPoint)?;
    assert_eq!(
        workspace
            .active_mut()
            .analysis_status()
            .settings
            .unwrap()
            .transient,
        transient()
    );
    let owner = workspace.snapshot().document_id;
    workspace.new_document(false);
    assert_eq!(
        workspace.active_mut().analysis_status().settings.unwrap(),
        AnalysisSettings::default()
    );
    workspace.activate(&owner)?;
    let editor = workspace.active_mut();
    assert_eq!(
        editor.analysis_status().settings.unwrap().transient,
        transient()
    );
    assert!(editor.open(&file.0).is_err());
    assert_eq!(
        editor.analysis_status().settings.unwrap().transient,
        transient()
    );
    editor.save(&file.0)?;
    editor.open(&file.0)?;
    assert_eq!(
        editor.analysis_status().settings.unwrap(),
        AnalysisSettings::default()
    );
    assert!(!editor.analysis_status().can_repeat);
    let native = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    editor.open(&native)?;
    let status = editor.analysis_status();
    assert!(status.settings.is_none());
    assert!(
        serde_json::to_value(status)
            .map_err(|error| error.to_string())?
            .get("settings")
            .is_none()
    );
    assert!(
        editor
            .prepare_export_analyses(AnalysisSelection::transient_default())
            .unwrap_err()
            .contains("Native analysis settings")
    );
    let none = editor.prepare_export_analyses(AnalysisSelection::default())?;
    assert!(none.transient.is_none() && none.dc_transfer.is_none() && none.ac_transfer.is_none());
    Ok(())
}

#[test]
fn explicit_ceiling_survives_export_and_clearing_it_invalidates_the_prepared_deck()
-> Result<(), String> {
    let mut editor = editor();
    let mut settings = transient();
    settings.max_step = Some("500p".into());
    editor.prepare_analysis(AnalysisRequest::Transient {
        settings: settings.clone(),
    })?;
    let selected = selection(&[AnalysisKind::Transient]);
    let prepared = editor.prepare_export_analyses(selected)?;
    let directive = prepared
        .transient
        .as_ref()
        .ok_or("missing transient")?
        .directive();
    let fields = directive.split_whitespace().collect::<Vec<_>>();
    assert_eq!(fields[0], ".TRAN");
    assert_eq!(&fields[2..4], &["5u", "1u"]);
    assert!(
        (expression::evaluate(fields[4]).map_err(|why| why.to_string())? - 500e-12).abs() < 1e-22
    );
    assert!(directive.ends_with("UIC"), "{directive}");
    settings.max_step = None;
    editor.prepare_analysis(AnalysisRequest::Transient { settings })?;
    assert!(editor.validate_export_analyses(&prepared).is_err());
    let cleared = editor.prepare_export_analyses(selected)?;
    assert!(matches!(
        cleared.transient,
        Some(Analysis::TransientConfigured { max_step: None, .. })
    ));
    Ok(())
}
