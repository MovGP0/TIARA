use super::{Fpl, Import, Request, Store, options, save, supported};
use crate::desktop::parts::{
    Asset, footprint_edit::wizard::manual_tests::axial, tests::fpl::example,
};
use std::fs;
use tiara_format_kicad_footprint::{author, generate};

type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn export_axial_to_new_group_and_preserve_every_imported_record() -> Test {
    let dir = tempfile::tempdir()?;
    let store = Store::new(dir.path().join("db"));
    let path = dir.path().join("Resistor.kicad_mod");
    fs::write(&path, author::footprint(&axial()?)?)?;
    let id = store.import(&path, None)?;
    let source = dir.path().join("Existing.fpl");
    example(&source)?;
    let bytes = fs::read(&source)?;
    let original = Fpl.import(&bytes)?;
    let library = store.import(&source, None)?;
    let preview = options(&store, id, 0)?;
    assert_eq!(preview.libraries.len(), 1);
    assert_eq!(preview.libraries[0].groups, ["Dual row"]);
    assert_eq!(preview.libraries[0].id, library);
    assert!(preview.warnings.iter().any(|w| w.contains("artwork")));
    assert_eq!(preview.footprint.pads.len(), 2);
    assert_eq!(preview.footprint.pads[0].number, "1");
    assert_eq!(preview.footprint.pads[1].number, "2");
    let mut request = Request {
        id,
        revision: 0,
        library_id: Some(library),
        name: String::new(),
        group: "Axial".into(),
        warnings: Vec::new(),
    };
    let output = dir.path().join("Copy.fpl");
    assert!(save(&store, &request, &output).is_err());
    assert!(!output.exists());
    request.warnings = preview.warnings;
    assert!(save(&store, &request, &source).is_err());
    save(&store, &request, &output)?;
    assert_eq!(bytes, fs::read(&source)?);
    let mut copy = Fpl.import(&fs::read(&output)?)?;
    assert_eq!(copy.footprints()?.len(), 6);
    let first = store.import(&output, None)?;
    let Asset::Footprint(reopened) = store.item(first + 5)?.asset else {
        return Err("Expected converted package".into());
    };
    assert_eq!(reopened.tags, "Axial\r\n");
    assert_eq!(reopened.pads, preview.footprint.pads);
    copy.records
        .drain(original.records.len() - 1..copy.records.len() - 1);
    assert_eq!(copy, original);
    let another = dir.path().join("Another.fpl");
    request.library_id = Some(first);
    assert!(save(&store, &request, &another).is_err());
    request.library_id = Some(library);
    fs::write(&source, b"changed externally")?;
    assert!(save(&store, &request, &another).is_err());
    assert!(!another.exists());
    Ok(())
}

#[test]
fn wizard_dip_opens_with_same_electrical_geometry_in_new_fpl() -> Test {
    let dir = tempfile::tempdir()?;
    let store = Store::new(dir.path().join("db"));
    let path = dir.path().join("DIP.kicad_mod");
    let spec = generate::Spec {
        name: "DIP-8".into(),
        unit: generate::Unit::Mil,
        family: generate::Family::Dip,
        height: 140.,
        body_width: 250.,
        body_length: 400.,
        mark: 40.,
        columns: 2,
        rows: 4,
        pitch_x: 300.,
        pitch_y: 100.,
        span_x: 0.,
        span_y: 0.,
        pad_width: 60.,
        pad_length: 60.,
        shape: generate::Shape::Round,
        drill_width: 30.,
        drill_length: 30.,
        numbering: generate::Numbering::Numeric,
        clockwise: false,
    };
    fs::write(&path, generate::footprint(&spec)?)?;
    let id = store.import(&path, None)?;
    let preview = options(&store, id, 0)?;
    assert!(preview.libraries.is_empty());
    let mut request = Request {
        id,
        revision: 1,
        library_id: None,
        name: "ICs".into(),
        group: "DIP".into(),
        warnings: preview.warnings,
    };
    let output = dir.path().join("New.fpl");
    assert!(save(&store, &request, &output).is_err());
    assert!(!output.exists());
    request.revision = 0;
    save(&store, &request, &output)?;
    let imported = store.import(&output, None)?;
    let Asset::Footprint(dip) = store.item(imported)?.asset else {
        return Err("Expected DIP".into());
    };
    assert_eq!(dip.pads, preview.footprint.pads);
    assert_eq!(dip.pads.len(), 8);
    let Asset::Footprint(original) = store.item(id)?.asset else {
        return Err("Expected KiCad package".into());
    };
    for (a, b) in dip.pads.iter().zip(&original.pads) {
        assert_eq!(a.number, b.number);
        for (x, y) in a.position_mm.iter().zip(b.position_mm) {
            assert!((x - y).abs() < 1e-8);
        }
        assert_eq!(a.drill_mm, Some([0.762; 2]));
        assert_eq!(a.size_mm, [1.524; 2]);
    }
    Ok(())
}

#[test]
fn no_lossy_reduction_of_electrical_or_mechanical_records() -> Test {
    for field in [
        r#"(fp_line (layer "B.Cu"))"#,
        r#"(fp_rect (layer "Edge.Cuts"))"#,
        "(net_tie_pad_groups)",
        "(zone)",
        "(at 10 20)",
        "(pad 1 smd rect (net 1))",
        "(pad 1 thru_hole circle (remove_unused_layers yes))",
        "(pad 2 smd rect (layers F.Cu) (layers B.Cu))",
    ] {
        let root = super::parse(
            format!("(footprint Example {field})").as_bytes(),
            "footprint",
        )?;
        assert!(supported::check(&root).is_err(), "{field}");
    }
    Ok(())
}
