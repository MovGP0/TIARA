use std::io;
use tiara_artwork::{Artwork, Point as Mm, Primitive, PrimitivePolarity};
use tiara_format_pcb::{Board, Contact, Copper, Geometry, Layer, Pcb, Placement, Point};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_parts::{Footprint, Pad};

fn placement() -> Placement {
    Placement {
        origin: Point {
            x: 3_000_000,
            y: 2_000_000,
        },
        reference: "U1".into(),
        value: "Test \"quoted\"".into(),
        clearance: 200_000,
        mask_expansion: 100_000,
    }
}

fn footprint() -> Footprint {
    Footprint {
        name: "dual".into(),
        description: String::new(),
        tags: String::new(),
        layer: "F.Cu".into(),
        fields: vec![],
        models: vec![],
        pads: vec![
            Pad {
                number: "1".into(),
                kind: "thru_hole".into(),
                shape: "circle".into(),
                position_mm: [-1.0, 0.0],
                angle: 0.0,
                size_mm: [1.5, 1.5],
                drill_mm: Some([0.75; 2]),
                offset_mm: [0.0; 2],
                corner_radius_mm: None,
                has_shape_overrides: false,
                copper_faces: Vec::new(),
                layers: vec!["*.Cu".into(), "*.Mask".into()],
            },
            Pad {
                number: "2".into(),
                kind: "smd".into(),
                shape: "rect".into(),
                position_mm: [1.0, 0.0],
                angle: 90.0,
                size_mm: [2.0, 1.0],
                drill_mm: None,
                offset_mm: [0.0; 2],
                corner_radius_mm: None,
                has_shape_overrides: false,
                copper_faces: Vec::new(),
                layers: vec!["B.Cu".into(), "B.Mask".into()],
            },
        ],
    }
}

fn artwork(polarity: PrimitivePolarity) -> io::Result<Artwork> {
    Artwork::from_primitives(vec![
        Primitive::Stroke {
            start: Mm { x: 2.0, y: 2.0 },
            end: Mm { x: 5.0, y: 5.0 },
            width: 0.25,
            polarity,
        },
        Primitive::Region {
            points: vec![
                Mm { x: 5.0, y: 5.0 },
                Mm { x: 5.0, y: 6.0 },
                Mm { x: 6.0, y: 5.0 },
            ],
            polarity,
        },
    ])
    .ok_or_else(|| io::Error::other("Empty artwork"))
}

#[test]
fn export_and_recover_pad_and_copper_geometry() -> io::Result<()> {
    let element = placement().to_record(&footprint())?;
    assert_eq!(element.terminals[0].mask, 1_600_000);
    assert_eq!(
        element.terminals[1].geometry,
        Contact::Pad {
            from: Point {
                x: 1_000_000,
                y: -500_000
            },
            to: Point {
                x: 1_000_000,
                y: 500_000
            },
            solder: true
        }
    );
    let source = artwork(PrimitivePolarity::Dark)?;
    let copper = Copper { clearance: 400_000 };
    let board = Board {
        name: "Example".into(),
        width: 10_000_000,
        height: 8_000_000,
        grid: 127_000,
        elements: vec![element],
        component: copper.to_record(&source)?,
        solder: Layer::default(),
    };
    let mut bytes = Vec::new();
    Pcb.export(&board, &mut bytes)?;
    let file = Pcb.import(&bytes)?;
    assert!((file.header().mm(1)? - 10.0).abs() < 1e-10);
    let record = |tag: &str| {
        file.records()
            .iter()
            .find(|r| r.tag == tag)
            .ok_or_else(|| io::Error::other("Missing PCB record"))
    };
    let recovered = record("Element")?.element()?;
    assert_eq!(recovered, board.elements[0]);
    let pads = Geometry.to_model(&recovered)?;
    assert_eq!(placement().to_record(&pads)?, recovered);
    let layer = record("Layer")?.copper()?;
    assert_eq!(layer, board.component);
    assert_eq!(copper.to_model(&layer)?, source);
    Ok(())
}

#[test]
fn custom_land_geometry_is_never_silently_discarded() {
    let mut fp = footprint();
    fp.pads[0].offset_mm = [0.1, 0.0];
    assert!(placement().to_record(&fp).is_err());
    fp.pads[0].offset_mm = [0.0; 2];
    fp.pads[1].corner_radius_mm = Some(0.2);
    assert!(placement().to_record(&fp).is_err());
    fp.pads[1].corner_radius_mm = None;
    fp.pads[1].has_shape_overrides = true;
    assert!(placement().to_record(&fp).is_err());
}

#[test]
fn unsupported_conversions_fail_before_output() -> io::Result<()> {
    let mut fp = footprint();
    fp.pads[1].angle = 45.0;
    assert!(placement().to_record(&fp).is_err());
    fp.pads[1].angle = 0.0;
    fp.pads[0].drill_mm = Some([0.5, 0.6]);
    assert!(placement().to_record(&fp).is_err());
    assert!(
        Copper::default()
            .to_record(&artwork(PrimitivePolarity::Clear)?)
            .is_err()
    );
    let mut element = placement().to_record(&footprint())?;
    element.terminals[1].width = -1;
    let board = Board {
        name: "Invalid".into(),
        width: 100,
        height: 100,
        grid: 1,
        elements: vec![element],
        component: Layer::default(),
        solder: Layer::default(),
    };
    let mut out = Vec::new();
    assert!(Pcb.export(&board, &mut out).is_err());
    assert!(out.is_empty());
    Ok(())
}

#[test]
fn external_geda_msop() -> io::Result<()> {
    let Some(dir) = std::env::var_os("TIARA_GEDA_EXAMPLES") else {
        return Ok(());
    };
    let path = std::path::Path::new(&dir).join("doc/gs/fb-smt.pcb");
    if !path.exists() {
        return Ok(());
    }
    let file = Pcb.import(&std::fs::read(path)?)?;
    let package = file
        .records()
        .iter()
        .find(|r| r.tag == "Element" && r.fields.get(2).is_some_and(|s| s == "U1"))
        .ok_or_else(|| io::Error::other("Missing U1"))?
        .element()?;
    assert_eq!(package.description, "MSOP8");
    let fp = Geometry.to_model(&package)?;
    assert_eq!(fp.pads.len(), 8);
    assert_eq!(fp.layer, "B.Cu");
    assert_eq!(fp.pads[1].shape, "rect");
    assert!((26.0_f64.mul_add(0.0254, -fp.pads[1].position_mm[1])).abs() < 1e-9);
    Ok(())
}
