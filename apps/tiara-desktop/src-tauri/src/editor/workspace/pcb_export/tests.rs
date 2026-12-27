use super::*;
use tiara_circuit::{
    schematic_document::{FootprintChange, Point, WireKind},
    schematic_file,
};

type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn export_uses_verified_catalogue_and_checks_the_same_tab_after_browsing() -> Test {
    let dir = tempfile::tempdir()?;
    let home = dir.path();
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    let owner = editor.interactive_owner();
    let mut changes = Vec::new();
    for x in [0, 10] {
        let id = schematic_file::place_stock(
            &mut editor.sheet,
            &mut editor.symbols,
            "R",
            Point::new(x, 0),
            "1k",
        )?;
        changes.push(FootprintChange {
            id,
            previous: String::new(),
            footprint: "R_0805".into(),
        });
    }
    editor.sheet.set_footprints(&changes)?;
    editor
        .sheet
        .draw_wire(Point::new(5, 0), Point::new(10, 0), WireKind::Wire);
    let component = editor
        .sheet
        .document()
        .footprints()
        .next()
        .ok_or("Missing resistor")?
        .component;
    workspace.set_packages(Libraries::at("PROTEL", Some(home), home));
    assert!(
        workspace
            .prepare_pcb(&owner)?
            .encode()
            .is_err_and(|e| e.contains("Cannot verify footprint"))
    );
    let folder = home.join("PROTEL.PCB");
    fs::create_dir(&folder)?;
    fs::write(
        folder.join("Tina.pdb"),
        format!("[Mixed]\n{component}=R_0805 (8@1 3@2)\n"),
    )?;
    let export = workspace.prepare_pcb(&owner)?;
    let output = export.encode()?;
    let net = std::str::from_utf8(&output.contents)?;
    assert!(
        net.contains("R1-3\r\n") && net.contains("R2-8\r\n"),
        "{net}"
    );
    let target = home.join("test.net");
    fs::write(&target, b"previous")?;
    let alias = home.join("open.tsm");
    fs::hard_link(&target, &alias)?;
    workspace.active_mut().path = Some(alias);
    assert!(
        export
            .write(&workspace, &output, &target, None)
            .is_err_and(|e| e.contains("open circuit"))
    );
    workspace.active_mut().path = None;
    assert!(
        export
            .write(&workspace, &output, &target.with_extension("tsm"), None)
            .is_err()
    );
    workspace.configure_pcb_library("ALTIUM");
    assert!(export.write(&workspace, &output, &target, None).is_err());
    workspace.set_packages(Libraries::at("PROTEL", Some(home), home));
    workspace.active_mut().sheet.rename(changes[0].id, "R9");
    assert!(export.write(&workspace, &output, &target, None).is_err());
    let export = workspace.prepare_pcb(&owner)?;
    let output = export.encode()?;
    workspace.new_document(false);
    assert!(export.write(&workspace, &output, &target, None).is_err());
    assert_eq!(fs::read(&target)?, b"previous");
    Ok(())
}

#[test]
fn second_save_failure_restores_previous_or_removes_new_component_list() -> Test {
    let dir = tempfile::tempdir()?;
    let cmp = dir.path().join("board.cmp");
    let destination = dir.path().join("unwritable.net");
    fs::create_dir(&destination)?;
    assert!(write_pair(&cmp, b"list", &destination, b"connections").is_err());
    assert!(!cmp.exists());
    fs::write(&cmp, b"original")?;
    assert!(write_pair(&cmp, b"list", &destination, b"connections").is_err());
    assert_eq!(fs::read(&cmp)?, b"original");
    Ok(())
}
