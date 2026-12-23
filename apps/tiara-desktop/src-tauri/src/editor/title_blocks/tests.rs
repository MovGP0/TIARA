use super::super::{Edit, Editor, editor_tests::test_file};
use super::*;
use tiara_circuit::{
    page_setup::{PageSetup, Paper},
    schematic_document::Point,
    schematic_file,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn template() -> Vec<String> {
    "VER=1.2\nFont0=Arial,9,clBlack\nRect0=1,0,0,50,12\nText0=0,0,0,Part\nField0=0,T,4,4,12\nField1=0,S,30,4,8".lines().map(str::to_owned).collect()
}

#[test]
fn title_block_session_rejects_stale_or_invalid_requests_without_mutation() -> TestResult {
    let mut editor = Editor::default();
    let page = PageSetup::default();
    let owner = editor.interactive_owner();
    assert!(editor.title_source("wrong", None, page).is_err());
    let source = editor.title_source(&owner, None, page)?;
    editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::default(),
    })?;
    assert!(editor.begin_title(source, Some(template())).is_err());
    let source = editor.title_source(&owner, None, page)?;
    let draft = editor.begin_title(source, Some(template()))?;
    let token = &draft.token;
    let values = &draft.block.values;
    assert!(editor.commit_title(&owner, token, page, &[], 0).is_err());
    assert!(editor.commit_title(&owner, token, page, values, 5).is_err());
    assert!(
        editor
            .commit_title(&owner, token, page, &["A".repeat(13), String::new()], 0)
            .is_err()
    );
    assert!(
        editor
            .commit_title(
                &owner,
                token,
                PageSetup {
                    paper: Paper::A5,
                    ..page
                },
                values,
                0
            )
            .is_err()
    );
    assert!(editor.snapshot().title_blocks.is_empty());
    editor.discard_title(token);
    assert!(editor.commit_title(&owner, token, page, values, 0).is_err());
    let source = editor.title_source(&owner, None, page)?;
    let draft = editor.begin_title(source, Some(template()))?;
    editor.example();
    assert!(
        editor
            .commit_title(&owner, &draft.token, page, values, 0)
            .is_err()
    );
    Ok(())
}

#[test]
fn title_block_round_trip_reopens_for_editing_and_tracks_history() -> TestResult {
    for native in [true, false] {
        let mut editor = Editor::default();
        let file = test_file(if native {
            "title-block.tsc"
        } else {
            "title-block.tsm"
        })?;
        if native {
            let mut original = Sheet::default();
            original.place("R", Point::default());
            schematic_file::write(&file, &mut original)?;
            editor.open(&file)?;
        } else {
            editor.example();
        }
        let page = PageSetup::default();
        let owner = editor.interactive_owner();
        let source = editor.title_source(&owner, None, page)?;
        let draft = editor.begin_title(source, Some(template()))?;
        assert_eq!(draft.block.values, ["", "A4"]);
        let values = ["Model α".into(), "A4".into()];
        let added = editor.commit_title(&owner, &draft.token, page, &values, 4)?;
        let block = &added.title_blocks[0];
        assert_eq!(added.selected, [block.id]);
        let (left, top, w, h) = page.printable();
        assert!((block.x - ((f64::from(left + w) - 50.0) * 6.0 / 8.0)).abs() < 1e-6);
        assert!((block.y - ((f64::from(top + h) - 12.0) * 6.0 / 8.0)).abs() < 1e-6);
        assert!((block.width - (50.0 * 6.0 / 8.0)).abs() < 1e-6);
        assert!(
            editor
                .commit_title(&owner, &draft.token, page, &values, 4)
                .is_err()
        );
        assert!(editor.edit(Edit::Undo {})?.title_blocks.is_empty());
        assert_eq!(editor.edit(Edit::Redo {})?.title_blocks[0].values, values);
        let moved = editor.edit(Edit::DragTitleBlock {
            id: block.id,
            from: [block.x, block.y],
            dx: -1,
            dy: 2,
            selected: added.selected,
        })?;
        assert_eq!(moved.title_blocks[0].alignment, 0);
        editor.save(&file)?;
        let again = editor.open(&file)?;
        let owner = editor.interactive_owner();
        let target = &again.title_blocks[0];
        assert_eq!(target.values, values);
        assert!((target.x - (block.x - 1.0)).abs() < 1e-6);
        let source = editor.title_source(&owner, Some(target.id), page)?;
        let edit = editor.begin_title(source, None)?;
        let changed = ["Second".into(), "A3".into()];
        let updated = editor.commit_title(&owner, &edit.token, page, &changed, 1)?;
        assert_eq!(updated.title_blocks.len(), 1);
        assert_eq!(updated.title_blocks[0].values, changed);
        assert_eq!(editor.edit(Edit::Undo {})?.title_blocks[0].values, values);
        std::fs::remove_file(file)?;
    }
    Ok(())
}

#[test]
fn existing_title_block_templates_project_without_an_installation() -> TestResult {
    let root = std::path::Path::new(env!("TIARA_EXAMPLES"));
    for name in [
        "IBIS/Impedance matching of TMS320C6748.TSC",
        "PCB/Christmas tree with XMC/Christmas tree with XMC.TSC",
        "PCB/Differential pair/High-speed USB signal connection.TSC",
        "PCB/Bus routing/Ethernet cable tester transmitter.TSC",
        "PCB/Bus routing/Ethernet cable tester receiver.TSC",
        "PCB/Copy Macro/stereo microphone preamplifier.TSC",
        "MEAS/Characteristic/BJT PNP IC(VCE,IB) Output Characteristics.TSC",
        "MEAS/Digital/FPGA circuits/TC-01030900 Pseudo Random Generator.TSC",
        "MEAS/Digital/FPGA circuits/TC-01030900 8-bit Pseudo Random Generator.TSC",
    ] {
        let document = schematic_file::read(&root.join(name))?;
        let blocks = project(&document);
        let block = blocks
            .first()
            .ok_or_else(|| format!("Missing title block in {name}"))?;
        assert!(block.error.is_none(), "{name}: {:?}", block.error);
        assert!(block.values.iter().any(|value| !value.is_empty()), "{name}");
    }
    Ok(())
}

#[test]
fn existing_oversized_values_survive_an_unrelated_change() -> TestResult {
    let mut editor = Editor::default();
    let page = PageSetup::default();
    let root = std::path::Path::new(env!("TIARA_EXAMPLES"));
    let snapshot =
        editor.open(&root.join("Texas Instruments/SMPS/TPS40057/TPS40057_STARTUP.tsc"))?;
    let owner = editor.interactive_owner();
    let block = &snapshot.title_blocks[0];
    let source = editor.title_source(&owner, Some(block.id), page)?;
    let draft = editor.begin_title(source, None)?;
    let mut values = draft.block.values;
    assert!(values[3].len() > usize::from(draft.block.layout.fields[3].limit));
    values[0] = "New title".into();
    let result = editor.commit_title(&owner, &draft.token, page, &values, 0)?;
    assert_eq!(result.title_blocks[0].values, values);

    let invalid = editor
        .open(&root.join("Infineon/Products/ICL8002/Average/ICL8002G_B3_Avg_Startup_Tran.TSC"))?;
    let block = &invalid.title_blocks[0];
    assert!(block.error.as_ref().is_some_and(|e| e.contains("NUL")));
    let source = editor.title_source(&editor.interactive_owner(), Some(block.id), page)?;
    assert!(editor.begin_title(source, None).is_err());
    Ok(())
}
