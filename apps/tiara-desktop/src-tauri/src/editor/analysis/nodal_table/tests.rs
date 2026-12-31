use super::{AcBaseFunction, Category, Editor, Point, Report, Row};
use crate::{AnalysisRequest, AnalysisRun};
use std::f64::consts::TAU;
use std::path::Path;
use tiara_circuit::schematic_document::{NoteKind, Pin, virtual_connections::ConnectionEnd};

fn run(editor: &mut Editor, request: AnalysisRequest) -> Result<AnalysisRun, String> {
    let plan = editor.prepare_analysis(request)?;
    let results = plan.execute_pages()?;
    editor
        .finish_analysis_pages(&plan, results)?
        .ok_or_else(|| "Missing page".into())
}

fn row<'a>(report: &'a Report, category: Category, name: &str) -> Result<&'a Row, String> {
    report
        .rows
        .iter()
        .find(|r| r.name == name && r.category == category)
        .ok_or_else(|| format!("Missing {category:?} {name} in {report:?}"))
}

fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() < 1e-9 * want.abs().max(1.0),
        "{got} differs from {want}"
    );
}

fn table(page: &AnalysisRun) -> Result<&Report, String> {
    page.nodal
        .table
        .as_ref()
        .ok_or_else(|| "Missing table".into())
}

#[test]
fn divider_selects_nodes_parts_and_outputs_and_exports_only_visible_categories()
-> Result<(), String> {
    let mut editor = Editor::default();
    let snapshot = editor.example();
    let wire = snapshot
        .wires
        .iter()
        .find(|w| w.from == Point::new(31, 12))
        .ok_or("Output wire")?
        .id;
    let marker = editor
        .sheet
        .place_analysis_marker(NoteKind::Output, Point::new(44, 20), Point::new(44, 26))
        .ok_or("Output marker")?;
    let request = AnalysisRequest::DcTable;
    let page = run(&mut editor, request)?;
    assert_eq!(page.title, "Table of DC results");
    assert_eq!(editor.snapshot().nodal_probe_page, Some(page.id.clone()));
    let report = table(&page)?;
    let output = report
        .rows
        .iter()
        .find(|r| r.category == Category::Output && r.part == Some(marker))
        .ok_or("Missing marker")?;
    close(output.value, 10.0 / 2.0);
    let net = report
        .rows
        .iter()
        .find(|r| r.wires.contains(&wire))
        .ok_or("Missing output wire")?;
    assert_eq!(net.category, Category::Node);
    assert!(net.pins.contains(&Point::new(44, 20)));
    close(net.value, 5.0);
    let current = row(report, Category::Current, "V1")?;
    close(current.value, -10.0 / 2000.0);
    assert_eq!(current.part, editor.sheet.part_called("V1"));
    assert_eq!(current.phase, None);
    close(row(report, Category::Voltage, "R2")?.value.abs(), 5.0);
    close(
        row(report, Category::Current, "R2")?.value.abs(),
        10.0 / 2000.0,
    );
    assert!(editor.nodal_table_text(&page.id, &[]).is_err());
    let text = editor.nodal_table_text(&page.id, &[Category::Current])?;
    assert_eq!(text.lines().count(), 2 + 3);
    assert!(text.contains("Currents\tV1\t1\t0\t-0.005\tA"));
    assert!(!text.contains("Nodal voltages"));
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(
        editor.nodal_table_text(&repeated.id, &[Category::Current])?,
        text
    );
    assert!(
        editor
            .nodal_table_text(&page.id, &[Category::Node])
            .is_err()
    );
    let regular = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    assert!(regular.nodal.table.is_none());
    assert!(
        editor
            .nodal_table_text(&regular.id, &[Category::Current])
            .is_err()
    );
    Ok(())
}

#[test]
fn displaced_labels_follow_their_electrical_endpoint_and_retain_multiple_wire_ids()
-> Result<(), String> {
    let mut editor = Editor::default();
    let snap = editor.example();
    let wire = snap
        .wires
        .iter()
        .find(|w| w.from == Point::new(31, 12))
        .ok_or("Output wire")?
        .id;
    let pin = editor.sheet.part_called("R2").ok_or("R2")?;
    for end in [
        ConnectionEnd {
            id: wire,
            pin: None,
        },
        ConnectionEnd {
            id: pin,
            pin: Some(1),
        },
    ] {
        editor
            .sheet
            .add_virtual_label(end, "Sense", Point::new(20, -12))?;
    }
    let page = run(&mut editor, AnalysisRequest::DcTable)?;
    let node = row(table(&page)?, Category::Node, "Sense")?;
    assert!(node.wires.contains(&wire));
    assert!(node.pins.contains(&Point::new(44, 20)));
    close(node.value, 5.0);
    Ok(())
}

#[test]
fn rc_subtracts_complex_voltages_and_keeps_current_in_the_selected_basis() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::default()),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    let request = AnalysisRequest::AcTable {
        frequency: "1k".into(),
    };
    let wt = TAU * 1000.0 * 500.0 * 1e-6;
    let v = 5.0 / 1.0_f64.hypot(wt);
    let angle = -wt.atan().to_degrees();
    for basis in [AcBaseFunction::Cosine, AcBaseFunction::Sine] {
        let prepared = editor
            .prepare_analysis(request.clone())?
            .with_ac_base_function(basis);
        let page = editor.finish_analysis(&prepared, prepared.execute()?)?;
        let report = table(&page)?;
        assert_eq!(report.frequency, Some(1000.0));
        assert_eq!(report.basis, Some(basis));
        let current = row(report, Category::Current, "C1")?;
        close(current.value, TAU * 1000.0 * 1e-6 * v);
        close(
            current.phase.ok_or("Missing phase")?,
            angle + 90.0 + basis.cosine_offset(),
        );
        let delta = row(report, Category::Voltage, "R1")?;
        close(
            delta.value,
            v.mul_add(-angle.to_radians().cos(), 10.0)
                .hypot(v * angle.to_radians().sin()),
        );
        close(
            row(report, Category::Current, "R1")?.value,
            delta.value / 1000.0,
        );
        close(
            row(report, Category::Current, "V1")?.value,
            delta.value / 1000.0,
        );
        assert!(
            report
                .rows
                .iter()
                .filter(|r| r.value == 0.0)
                .all(|r| r.phase.is_none())
        );
        let tsv = editor.nodal_table_text(&page.id, &[Category::Voltage, Category::Current])?;
        assert!(tsv.contains("1000 Hz") && tsv.contains("RMS\tUnit\tPhase (deg)"));
        assert!(!tsv.contains("Nodal voltages"));
    }
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::AcTable {
                frequency: "0".into()
            })
            .is_err()
    );
    assert_eq!(
        table(&run(&mut editor, AnalysisRequest::Repeat)?)?.frequency,
        Some(1000.0)
    );
    Ok(())
}

#[test]
fn native_dc_readings_keep_source_polarity_and_distinct_duplicate_captions() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc"))?;
    let parts = editor.sheet.document().parts().to_vec();
    let source = parts.iter().find(|p| p.kind == "VS").ok_or("No source")?;
    editor.sheet.rename(source.id, "Bias");
    for r in parts.iter().filter(|p| p.kind == "R") {
        editor.sheet.rename(r.id, "Load");
    }
    let page = run(&mut editor, AnalysisRequest::DcTable)?;
    let report = table(&page)?;
    close(
        row(report, Category::Current, "Bias")?.value,
        -10.0 / (2.0 + 8.0),
    );
    close(row(report, Category::Voltage, "Bias")?.value, 10.0);
    let a = row(report, Category::Voltage, "Load")?;
    let b = row(report, Category::Voltage, "Load_2")?;
    assert_ne!(a.part, b.part);
    close(a.value.abs() + b.value.abs(), 10.0);
    close((a.value.abs() - b.value.abs()).abs(), 6.0);
    Ok(())
}

#[test]
fn native_ac_measures_the_actual_drive_and_passives() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rc.tsc"))?;
    let passive = |label: &str| {
        editor
            .sheet
            .document()
            .parts()
            .iter()
            .find(|p| p.label == label)
            .and_then(|p| p.value.parse::<f64>().ok())
            .ok_or("Missing passive")
    };
    let resistance = passive("R1")?;
    let wt = TAU * 200.0 * resistance * passive("C1")?;
    let page = run(
        &mut editor,
        AnalysisRequest::AcTable {
            frequency: "200".into(),
        },
    )?;
    let report = table(&page)?;
    let output = 2.0_f64.sqrt().recip() / 1.0_f64.hypot(wt);
    close(row(report, Category::Voltage, "C1")?.value, output);
    close(
        row(report, Category::Current, "R1")?.value,
        output * wt / resistance,
    );
    Ok(())
}

#[test]
fn stepped_rlc_uses_each_cases_resistance_and_measures_the_series_winding() -> Result<(), String> {
    use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind};
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc"))?;
    let id = editor.sheet.part_called("Source").ok_or("Missing source")?;
    let sine = GeneratorSignal {
        kind: GeneratorSignalKind::Sine,
        values: vec!["2".into(), "100000".into(), "0".into()],
    };
    editor
        .sheet
        .set_properties_with_signal(id, "Source".into(), "0".into(), Some(&sine))?;
    let elements: Vec<_> = editor
        .sheet
        .document()
        .parts()
        .iter()
        .filter(|p| matches!(p.kind.as_str(), "R" | "L" | "C"))
        .map(|p| p.id)
        .collect();
    assert_eq!(elements.len(), 3);
    let request = AnalysisRequest::AcTable {
        frequency: "0.1M".into(),
    };
    let pages = editor.prepare_analysis(request)?.execute_pages()?;
    assert_eq!(pages.len(), 3);
    let w = TAU * 100_000.0;
    for (page, r) in pages.iter().zip([100.0_f64, 600.0, 1100.0]) {
        let report = table(page)?;
        assert_eq!(report.frequency, Some(100_000.0));
        let current = std::f64::consts::SQRT_2 / r.hypot(w.mul_add(1e-3, -(1.0 / (w * 1e-9))));
        for id in &elements {
            let item = report
                .rows
                .iter()
                .find(|line| line.category == Category::Current && line.part == Some(*id))
                .ok_or_else(|| format!("Missing current for {id:?}: {report:?}"))?;
            close(item.value, current);
        }
    }
    Ok(())
}
