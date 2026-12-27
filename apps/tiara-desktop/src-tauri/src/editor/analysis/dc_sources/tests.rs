use crate::editor::{NodalProbeTarget, NodalVoltageReading};
use crate::{AnalysisRequest, AnalysisRun, Editor};
use std::path::Path;
use tiara_circuit::schematic_document::{PasteLabels, Point};
use tiara_simulation::simulator::Table;

fn dividers() -> Result<Editor, String> {
    let mut editor = Editor::default();
    editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc"))?;
    editor.sheet.select_all();
    editor.sheet.copy_selection();
    editor
        .sheet
        .paste_selection_with_labels(Point::new(100, 0), PasteLabels::Preserve)?;
    let sources: Vec<_> = editor
        .sheet
        .document()
        .parts()
        .iter()
        .filter(|part| part.kind == "VS")
        .map(|part| part.id)
        .collect();
    let [first, second] = sources.as_slice() else {
        return Err("Missing source pair".into());
    };
    // V2 intentionally collides with the solver ordinal of the other branch.
    editor.sheet.rename(*first, "V2");
    editor.sheet.rename(*second, "Bias");
    editor.sheet.set_value(*second, "-5");
    Ok(editor)
}

fn check_currents(editor: &Editor, page: &AnalysisRun) -> Result<(), String> {
    for (name, bias) in [("V2", 10.0), ("Bias", -5.0)] {
        let expected = -bias / (2.0 + 8.0);
        let caption = format!("I({name})");
        let index = page
            .table
            .columns
            .iter()
            .position(|column| column == &caption)
            .ok_or_else(|| format!("Missing {caption} in {:?}", page.table.columns))?;
        assert!((page.table.rows[0][index] - expected).abs() < 1e-10);
        let source = editor
            .sheet
            .document()
            .parts()
            .iter()
            .find(|part| part.label == name)
            .ok_or("Missing source")?;
        let pins = source.joins();
        let [a, b] = pins.as_slice() else {
            return Err("Missing source pins".into());
        };
        let target = NodalProbeTarget {
            result_id: page.id.clone(),
            part: Some(source.id),
            at: Point::new(a.x.midpoint(b.x), a.y.midpoint(b.y)),
            wire: None,
        };
        assert!(matches!(
            editor.probe_nodal_voltage(&target)?,
            Some(NodalVoltageReading::DcMeter { meter, unit: "A", value })
                if meter == name && (value - expected).abs() < 1e-10
        ));
    }
    Ok(())
}

#[test]
fn operating_point_names_and_probes_follow_renamed_source_polarity() -> Result<(), String> {
    let mut editor = dividers()?;
    let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let page = editor.finish_analysis(&prepared, prepared.execute()?)?;
    assert_eq!(page.engine, "Built-in solver");
    check_currents(&editor, &page)?;
    let source = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "V2")
        .ok_or("Missing first source")?;
    for at in source.joins() {
        let target = NodalProbeTarget {
            result_id: page.id.clone(),
            part: Some(source.id),
            at,
            wire: None,
        };
        assert!(matches!(
            editor.probe_nodal_voltage(&target)?,
            Some(NodalVoltageReading::Dc { .. })
        ));
    }
    Ok(())
}

#[test]
fn external_operating_point_uses_named_columns_in_backend_order() -> Result<(), String> {
    let mut editor = dividers()?;
    let mut prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    prepared.netlist.lines.push("X1 1 0 CUSTOM".into());
    let run = prepared.execute_with_fallback(|_, _| {
        Ok(Table {
            columns: vec!["i(v_bias)".into(), "V(1)".into(), "I(V2)".into()],
            rows: vec![vec![5.0 / 10.0, 10.0, -10.0 / 10.0]],
        })
    })?;
    let page = editor.finish_analysis(&prepared, run)?;
    assert_eq!(page.engine, "External simulator");
    assert_eq!(page.table.columns, ["I(Bias)", "V(1)", "I(V2)"]);
    check_currents(&editor, &page)
}

#[test]
fn repeated_captions_reserve_other_measured_branches() -> Result<(), String> {
    let mut editor = dividers()?;
    for label in ["V2", "Bias"] {
        let id = editor.sheet.part_called(label).ok_or("Missing source")?;
        editor.sheet.rename(id, "L1");
    }
    let mut prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    // The inductor current must retain the solver's I(L1) column. The
    // visible source names differ from the V_L1 and V_L1_2 solver cards.
    // Operating-point inductor currents are optional external samples.
    prepared.netlist.lines.push("L1 99 0 1m".into());
    prepared.netlist.lines.push("X1 1 0 CUSTOM".into());
    let run = prepared.execute_with_fallback(|_, _| {
        Ok(Table {
            columns: vec!["I(V_L1)".into(), "I(L1)".into(), "I(V_L1_2)".into()],
            rows: vec![vec![-1.0, 0.0, 0.5]],
        })
    })?;
    let page = editor.finish_analysis(&prepared, run)?;
    let sample = |name| -> Result<f64, String> {
        let index = page
            .table
            .columns
            .iter()
            .position(|column| column == name)
            .ok_or_else(|| format!("Missing {name} in {:?}", page.table.columns))?;
        Ok(page.table.rows[0][index])
    };
    assert!(sample("I(L1)")?.abs() < 1e-10);
    assert!((sample("I(L1_2)")? + 10.0 / (2.0 + 8.0)).abs() < 1e-10);
    assert!((sample("I(L1_3)")? - 5.0 / (2.0 + 8.0)).abs() < 1e-10);
    Ok(())
}
