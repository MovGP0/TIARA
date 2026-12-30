use super::*;
use crate::editor::Edit;
use tiara_circuit::{schematic_document::design::DesignInput, spice_netlist};

fn divider() -> DesignProcedure {
    DesignProcedure {
        title: "Set output".into(),
        inputs: vec![DesignInput {
            name: "Vout".into(),
            value: "2".into(),
            min: "200m".into(),
            max: "V1-200m".into(),
        }],
        code: "R2:=R1*Vout/(V1-Vout)\nR2=".into(),
    }
}

#[test]
fn design_tool_preview_run_solve_undo_and_save() -> Result<(), Box<dyn std::error::Error>> {
    let mut editor = Editor::default();
    let before = editor.example();
    let dialog = editor.open_design_tool()?;
    assert_eq!(dialog.procedure, DesignProcedure::default());
    let preview = editor.preview_design_tool(&dialog.owner, divider())?;
    assert_eq!(preview.changes[0].value, "250");
    assert_eq!(editor.snapshot().parts, before.parts);
    assert!(!editor.snapshot().can_undo);
    let after = editor.apply_design_tool(&dialog.owner, divider(), true)?;
    assert!(after.can_undo);
    assert!(
        editor
            .apply_design_tool(&dialog.owner, divider(), true)
            .is_err()
    );
    let netlist = spice_netlist::of(editor.sheet.document(), "Divider");
    let dc =
        tiara_simulation::dc_solver::operating_point(&netlist).map_err(|why| why.to_string())?;
    assert!(dc.rows.iter().flatten().any(|v| (v - 2.0).abs() < 1e-10));
    let path = tempfile::tempdir()?;
    let file = path.path().join("design.tsm");
    editor.save(&file)?;
    let undone = editor.edit(Edit::Undo {})?;
    assert_eq!(undone.parts, before.parts);
    assert!(!undone.can_undo);
    assert_eq!(
        editor.open_design_tool()?.procedure,
        DesignProcedure::default()
    );
    assert_eq!(editor.open(&file)?.parts, after.parts);
    assert_eq!(editor.open_design_tool()?.procedure.code, preview.code);
    Ok(())
}

#[test]
fn design_tool_rejects_stale_session_and_save_without_run_only_stores_code() -> Result<(), String> {
    let mut editor = Editor::default();
    let before = editor.example();
    let session = editor.open_design_tool()?;
    let accepted = editor.apply_design_tool(&session.owner, divider(), false)?;
    assert_eq!(accepted.parts, before.parts);
    let reopened = editor.open_design_tool()?;
    assert_eq!(reopened.procedure, divider());
    editor.edit(Edit::Undo {})?;
    assert!(
        editor
            .preview_design_tool(&reopened.owner, divider())
            .is_err()
    );
    assert!(
        editor
            .apply_design_tool(&reopened.owner, divider(), true)
            .is_err()
    );
    let owner = editor.open_design_tool()?.owner;
    let id = before.parts[0].id;
    editor.sheet.create_group("Power", None)?;
    let group = editor.sheet.document().groups()[0].id;
    editor.sheet.assign_group(&[id], Some(group))?;
    editor.sheet.focus_group(Some(group))?;
    assert!(editor.apply_design_tool(&owner, divider(), true).is_err());
    let owner = editor.open_design_tool()?.owner;
    assert!(
        editor
            .preview_design_tool(&owner, divider())
            .is_err_and(|e| e.contains("focused group"))
    );
    assert!(editor.apply_design_tool(&owner, divider(), true).is_err());
    assert_eq!(editor.snapshot().parts, before.parts);
    Ok(())
}
