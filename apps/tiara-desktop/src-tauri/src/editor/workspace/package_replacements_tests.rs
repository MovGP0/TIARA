use super::{Libraries, Snapshot, TestResult, Workspace, fs, resistor_symbols};
use crate::editor::Edit;
use std::path::Path;
use tiara_circuit::{
    schematic_document::{FootprintChange, Point, Sheet},
    schematic_file,
};

#[path = "package_migration_tests.rs"]
mod migration;

const ORIGINAL: &str = "1/1 2/1 1/2 2/2 NC";
const REPLACEMENT: &str = "1/1 2/1 2/2 1/2 NC";

fn fixture(path: &Path, native: bool) -> TestResult {
    let mut sheet = Sheet::default();
    let mut symbols = resistor_symbols();
    for x in [10, 30] {
        let id =
            schematic_file::place_stock(&mut sheet, &mut symbols, "R", Point::new(x, 10), "1k")?;
        assert!(sheet.rename(id, "R1"));
    }
    if native {
        schematic_file::write(path, &mut sheet)?;
        let mut file = tiara_format_tsc::decode(&fs::read(path)?)?;
        let mut records = file.records.iter_mut().filter(|r| r.tag == 0x020a);
        for unit in 1_u32..=2 {
            let data = &mut records.next().ok_or("missing resistor")?.data;
            let name = b"TIARA_RESISTOR_R\0";
            let start = data
                .windows(name.len())
                .position(|s| s == name)
                .ok_or("missing module")?;
            // Stock 0x47 has no property indices or BOM strings before unit.
            let index = start + name.len() + 6 + 2 + 4 + 1;
            data[index..index + 4].copy_from_slice(&unit.to_le_bytes());
            if unit == 1 {
                let count = index + 5;
                data[count] = 1;
                data.splice(
                    count + 4..count + 4,
                    *b"\x153:3,2:1,1:2,5:5,4:4,\0\x12\x34\x56\x78",
                );
            }
            data.splice(start - 1..start + name.len(), *b"\x08OLD (R)\0");
        }
        fs::write(path, tiara_format_tsc::encode(&file)?)?;
    } else {
        let parts = sheet.document().parts();
        let data = serde_json::json!({
            "format":"TIARA macro", "version":14, "circuit":sheet.project_document(),
            "packageSelections":[
                {"path":[parts[0].id], "class":0x020a, "component":"R","footprint":"OLD","unit":1,
                    "permutations":[[["1","2"],["2","1"],["3","3"],["4","4"],["5","5"]]]},
                {"path":[parts[1].id], "class":0x020a, "component":"R","footprint":"OLD","unit":2}
            ]
        });
        fs::write(path, serde_json::to_vec(&data)?)?;
    }
    Ok(())
}

fn inspect(snapshot: &Snapshot, footprint: &str, second: [&str; 2]) {
    assert_eq!(snapshot.footprints.len(), 2);
    for (i, row) in snapshot.footprints.iter().enumerate() {
        assert_eq!(row.label, "R1");
        assert_eq!(row.swapped, i == 0);
        assert!(row.restriction.is_none());
        assert_eq!(row.footprint, footprint);
    }
    assert_eq!(snapshot.symbols[0].package_pads, [["2"], ["1"]]);
    assert_eq!(snapshot.symbols[1].package_pads, second.map(|s| [s]));
}

fn round_trip(native: bool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = dir
        .path()
        .join(if native { "units.tsc" } else { "units.tsm" });
    fixture(&path, native)?;
    let source = fs::read(&path)?;
    let database = dir.path().join("DATABASES");
    fs::create_dir(&database)?;
    let pdb = database.join("TINA.PDB");
    let install = |body: &str| fs::write(&pdb, format!("[Mixed]\nR={body}\n"));
    let valid = format!("OLD ({ORIGINAL}); LARGER ({REPLACEMENT})");
    install(&valid)?;
    let mut workspace = Workspace::default();
    workspace.active_mut().symbols = resistor_symbols();
    workspace.set_packages(Libraries::at("TINA", None, dir.path()));
    workspace.active_mut().open(&path)?;
    let first = workspace.snapshot();
    inspect(&first, "OLD", ["3", "4"]);
    // Only unit 2 was edited. Its linked unit carries the saved swap.
    let change = || Edit::Footprints {
        owner: first.interactive_owner.clone(),
        changes: vec![FootprintChange {
            id: first.footprints[1].id,
            previous: "OLD".into(),
            footprint: "LARGER".into(),
        }],
    };
    fs::remove_file(&pdb)?;
    assert!(workspace.edit_schematic(change(), false).is_err());
    for bad in [
        format!("LARGER ({REPLACEMENT})"),
        format!("OLD ({ORIGINAL})"),
        format!("OLD ({ORIGINAL}); LARGER (1/1 2/1 2/2 1/2)"),
        format!("OLD ({ORIGINAL}); LARGER (1/1 2/1 1/3 2/3 NC)"),
        format!("OLD ({ORIGINAL}); LARGER (2/1 1/1 2/2 1/2 NC)"),
        format!("{valid}; LARGER ({ORIGINAL})"),
    ] {
        install(&bad)?;
        assert!(workspace.edit_schematic(change(), false).is_err(), "{bad}");
        let after = workspace.snapshot();
        assert!(!after.can_undo && !after.modified);
        assert_eq!(first.parts, after.parts);
        assert_eq!(fs::read(&path)?, source);
    }
    install(&valid)?;
    let changed = workspace.edit_schematic(change(), false)?;
    inspect(&changed, "LARGER", ["4", "3"]);
    assert_eq!(first.wires, changed.wires);
    let undone = workspace.edit_schematic(Edit::Undo {}, false)?;
    assert!(undone.can_redo && !undone.can_undo);
    inspect(&undone, "OLD", ["3", "4"]);
    install(&format!("OLD ({ORIGINAL})"))?;
    assert!(workspace.edit_schematic(change(), false).is_err());
    assert!(workspace.snapshot().can_redo);
    install(&valid)?;
    inspect(
        &workspace.edit_schematic(Edit::Redo {}, false)?,
        "LARGER",
        ["4", "3"],
    );
    workspace.active_mut().save(&path)?;
    workspace.set_packages(Libraries::at("TINA", None, dir.path()));
    workspace.active_mut().open(&path)?;
    let reopened = workspace.snapshot();
    inspect(&reopened, "LARGER", ["4", "3"]);
    assert!(!reopened.modified);
    for (old, saved) in first.parts.iter().zip(&reopened.parts) {
        let previous = old
            .native_package_selection()
            .ok_or("missing old selection")?;
        let current = saved
            .native_package_selection()
            .ok_or("missing saved selection")?;
        assert_eq!(previous.permutations, current.permutations);
        assert_eq!(previous.id.unit, current.id.unit);
        assert_eq!(old.pins, saved.pins);
    }
    Ok(())
}

#[test]
fn tsc_checks_linked_replacements_and_reopens_swapped_pads() -> TestResult {
    round_trip(true)
}

#[test]
fn tsm_checks_linked_replacements_and_reopens_swapped_pads() -> TestResult {
    round_trip(false)
}
