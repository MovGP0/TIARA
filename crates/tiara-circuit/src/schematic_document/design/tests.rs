use super::*;
use crate::schematic_document::{Point, Rotation};

fn circuit(parts: &[(&str, &str, &str)]) -> Sheet {
    let mut sheet = Sheet::default();
    for &(kind, name, value) in parts {
        let id = sheet.place_as(kind, Point::default(), Rotation::default(), false, name);
        sheet.set_value(id, value);
    }
    Sheet::holding(sheet.project_document())
}

#[test]
fn design_tool_preview_and_undo() -> Result<(), String> {
    let mut sheet = circuit(&[("R", "R1", "1k"), ("R", "R2", "1k"), ("V", "V1", "10")]);
    let before = sheet.project_document();
    let design = DesignProcedure {
        code: "R2:=R1*Vout/(V1-Vout)\nR2=[1k]".into(),
        inputs: vec![DesignInput {
            name: "Vout".into(),
            value: "2".into(),
            min: "200m".into(),
            max: "V1-200m".into(),
        }],
        ..DesignProcedure::default()
    };
    let preview = sheet.apply_design(design, true)?;
    assert_eq!(preview.changes[0].value, "250");
    assert!(preview.code.contains("R2=[250"));
    sheet.undo();
    assert!(before.same_contents(sheet.document()));
    Ok(())
}

#[test]
fn design_tool_amplifier_recalculates_display_lines_and_multiple_outputs() -> Result<(), String> {
    // TINA 16 Quick Start pp. 193-194. Check the non-ideal feedback ratio
    // independently by solving for closed-loop gain from the new parts.
    let mut sheet = circuit(&[
        ("R", "Rg", "500"),
        ("R", "Rf", "5k"),
        ("V", "Vref", "0"),
        ("V", "V1", "5"),
    ]);
    let mut design=DesignProcedure {
        inputs:[("Gain","-1","-1000","-1"),("Vout_DC","3","200m","V1-200m"),("Aol","80","60","140"),("Rscale","1k","10","10M")]
            .into_iter().map(|(name,value,min,max)|DesignInput{name:name.into(),value:value.into(),min:min.into(),max:max.into()}).collect(),
        code:"A:=10^(Aol/20)\nRg:=Rscale\nRf:=-Gain*Rg\nRf=[10k]\nRf:=Rf*(A+1)/(A+Gain)\nRf=[10.011k]\nVref:=Vout_DC/(1+Rf/Rg)\nVref=[227.0455m]".into(),
        ..DesignProcedure::default()
    };
    for (gain, dc) in [(-1.0, 3.0), (-10.0, 2.5)] {
        design.inputs[0].value = gain.to_string();
        design.inputs[1].value = dc.to_string();
        let preview = sheet.apply_design(design.clone(), true)?;
        assert_eq!(preview.changes.len(), 3);
        let values = preview
            .changes
            .iter()
            .map(|c| c.value.parse::<f64>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|why| why.to_string())?;
        let ratio = values[1] / values[0];
        assert!((gain + ratio * 10_000.0 / (10_001.0 + ratio)).abs() < 1e-10);
        assert!(values[2].mul_add(-(1.0 + ratio), dc).abs() < 1e-10);
        if gain > -2.0 {
            assert!(preview.code.contains("Rf=[1.0002"));
            assert!(preview.code.contains("Vref=[1.499"));
        }
        design.code = preview.code;
    }
    Ok(())
}

#[test]
fn design_tool_refuses_bad_runs_atomically() {
    let mut sheet = circuit(&[
        ("R", "R1", "10"),
        ("R", "R2", "50"),
        ("R", "R3", "R1*3"),
        ("R", "r4", "2"),
        ("R", "R4", "3"),
        ("V", "V1", "SIN(0 1 1k)"),
    ]);
    let id = sheet.document().parts[1].id;
    sheet.select(id, false);
    sheet.set_selection_locked(true);
    let before = sheet.project_document();
    for statement in [
        "R2:=1",
        "R3:=4",
        "R4:=5",
        "V1:=1",
        "R1:=1/0",
        "R1:=-1",
        "R1:=2invalid",
        "x:=sqrt(-1)",
        "R1:=missing",
        "run()",
        &format!("R1:={}1", "-".repeat(512)),
    ] {
        let design = DesignProcedure {
            code: format!("R1:=7\n{statement}"),
            ..DesignProcedure::default()
        };
        assert!(
            sheet
                .apply_design(design, true)
                .is_err_and(|e| e.contains("Line 2")),
            "{statement}"
        );
        assert!(before.same_contents(sheet.document()));
    }
}

#[test]
fn design_tool_checks_limits_and_duplicate_inputs_before_execution() {
    let mut sheet = circuit(&[("R", "R1", "1k")]);
    let input = DesignInput {
        name: "Resistance".into(),
        value: "1M".into(),
        min: "1m".into(),
        max: "R1*10".into(),
    };
    let mut design = DesignProcedure {
        code: "R1:=Resistance".into(),
        inputs: vec![input.clone()],
        ..DesignProcedure::default()
    };
    assert!(
        sheet
            .apply_design(design.clone(), true)
            .is_err_and(|why| why.contains("maximum"))
    );
    design.inputs.push(input);
    assert!(
        sheet
            .apply_design(design, true)
            .is_err_and(|why| why.contains("Duplicate"))
    );
    assert_eq!(sheet.document().parts[0].value, "1k");
}

#[test]
fn formatted_previews_keep_raw_values_and_recalculate_annotations() -> Result<(), String> {
    let mut sheet = circuit(&[("R", "R1", "1k"), ("V", "V1", "10")]);
    let design = DesignProcedure {
        code: "R1:=10/3\nR1=[stale]\nV1:=R1*3\nV1=".into(),
        ..DesignProcedure::default()
    };
    let format = NumericalFormat {
        notation: 1,
        angle: 0,
        complex: 0,
        imaginary: 0,
        precision: 2,
    };
    let preview = sheet.apply_design_formatted(design.clone(), true, Some(format))?;
    assert_eq!(preview.code, "R1:=10/3\nR1=[3.33]\nV1:=R1*3\nV1=[10.00]");
    let raw = (10.0_f64 / 3.0).to_string();
    assert_eq!(sheet.document().parts[0].value, raw);
    assert_eq!(sheet.document().parts[1].value, "10");
    let json = serde_json::to_value(&preview.changes[0]).map_err(|why| why.to_string())?;
    assert_eq!(
        json,
        serde_json::json!({
            "label": "R1", "previous": "1k", "value": raw,
            "displayPrevious": "1000.00", "displayValue": "3.33"
        })
    );
    sheet.undo();
    let legacy = sheet.apply_design(design, true)?;
    let json = serde_json::to_value(&legacy.changes[0]).map_err(|why| why.to_string())?;
    assert_eq!(
        json,
        serde_json::json!({"label":"R1", "previous":"1k", "value":raw})
    );
    Ok(())
}

#[test]
fn interpreter_edits_only_named_components_in_a_single_undo() -> Result<(), String> {
    let mut sheet = circuit(&[("R", "R1", "1k"), ("R", "R2", "2k"), ("V", "V1", "1")]);
    let design = DesignProcedure {
        title: "Keep me".into(),
        code: "R1:=7\nR1=[7]".into(),
        ..DesignProcedure::default()
    };
    sheet.apply_design(design.clone(), false)?;
    let before = sheet.project_document();
    let mut sheet = Sheet::holding(before.clone());
    let mut assignments = BTreeMap::from([
        ("local".into(), (1.0, 3.0)),
        ("v1r".into(), (7.0, 0.0)),
        ("r1".into(), (1000.0, 0.0)),
    ]);
    assert!(sheet.apply_interpreter_values(&assignments)?.is_empty());
    assert!(!sheet.can_undo());
    assignments.insert("r2".into(), (2.125, 0.0));
    assignments.insert("v1".into(), (-1.75, 0.0));
    let changes = sheet.apply_interpreter_values(&assignments)?;
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0].previous, "2k");
    assert_eq!(changes[0].value, "2.125");
    assert_eq!(changes[1].label, "V1");
    assert_eq!(sheet.document().parts[0].value, "1k");
    assert_eq!(sheet.document().parts[1].value, "2.125");
    assert_eq!(sheet.document().parts[2].value, "-1.75");
    assert_eq!(sheet.document().design_procedure()?, Some(design));
    sheet.undo();
    assert!(!sheet.can_undo());
    assert!(before.same_contents(sheet.document()));
    Ok(())
}

#[test]
fn interpreter_rejects_bad_component_batches_without_partial_edits() {
    let mut sheet = circuit(&[
        ("R", "R1", "1k"),
        ("R", "R2", "1k"),
        ("R", "R3", "R1*2"),
        ("R", "R4", "1k"),
        ("R", "r4", "2k"),
        ("R", "R5", "1k"),
        ("V", "V1", "SIN(0 1 1k)"),
        ("D", "D1", "1"),
    ]);
    sheet.select(sheet.document().parts[5].id, false);
    sheet.set_selection_locked(true);
    let before = sheet.project_document();
    let mut sheet = Sheet::holding(before.clone());
    for (name, value) in [
        ("r2", (0.0, 0.0)),
        ("r2", (-1.0, 0.0)),
        ("r2", (f64::INFINITY, 0.0)),
        ("r2", (f64::NAN, 0.0)),
        ("r2", (1.0, 1.0)),
        ("r3", (2.0, 0.0)),
        ("r4", (3.0, 0.0)),
        ("r5", (4.0, 0.0)),
        ("v1", (1.0, 0.0)),
        ("d1", (1.0, 0.0)),
    ] {
        let batch = BTreeMap::from([("r1".into(), (7.0, 0.0)), (name.into(), value)]);
        assert!(
            sheet.apply_interpreter_values(&batch).is_err(),
            "{name}: {value:?}"
        );
        assert!(before.same_contents(sheet.document()));
        assert!(!sheet.can_undo());
    }
}
