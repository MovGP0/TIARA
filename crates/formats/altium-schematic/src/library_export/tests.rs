use super::{Warnings, Writer};
use crate::library::visit;
use std::io::Cursor;
use tiara_parts::{
    Component, Field, Terminal,
    drawing::{Artwork, Fill, Geometry, Graphic, Stroke},
};

fn pin(number: &str, name: &str, x: i32, angle: u16) -> Terminal {
    Terminal {
        number: number.into(),
        name: name.into(),
        position_nm: [x, 0],
        angle,
        length_nm: 1_270_000,
        name_size_nm: 1_270_000,
        number_size_nm: 1_270_000,
        electrical: "passive".into(),
        shape: "line".into(),
        hidden: false,
        unit: 1,
        style: 1,
        show_stack_numbers: false,
        functions: vec![],
        function: 0,
    }
}

fn sample(name: &str) -> Component {
    Component {
        name: name.into(),
        power: None,
        bonds: vec![],
        package_bonds: vec![],
        pins: vec![
            pin("A1", "Anode", -2_540_000, 0),
            pin("B2", "Cathode", 2_540_000, 180),
        ],
        artwork: Artwork {
            graphics: vec![Graphic {
                unit: 1,
                style: 1,
                geometry: Geometry::Rectangle {
                    start: [-1_270_000, 508_000],
                    end: [1_270_000, -508_000],
                },
                stroke: Stroke {
                    width_nm: 254_000,
                    pattern: "solid".into(),
                    color: Some([10, 20, 30, 255]),
                },
                fill: Fill::Color {
                    rgba: [1, 2, 3, 255],
                },
            }],
            ..Artwork::default()
        },
        fields: [("Reference", "U"), ("Value", name), ("Manufacturer", "Lab")]
            .into_iter()
            .map(|(key, value)| Field {
                name: key.into(),
                value: value.into(),
            })
            .collect(),
        body_styles: vec!["Standard".into()],
        simulation: None,
        include_in_bom: true,
        on_board: true,
        exclude_from_sim: false,
    }
}

fn encode(parts: &[Component], warnings: &mut Warnings) -> Result<Vec<u8>, String> {
    let mut writer = Writer::new(Cursor::new(Vec::new()))?;
    for part in parts {
        writer.add(part, warnings)?;
    }
    Ok(writer.finish()?.into_inner())
}

#[test]
fn binary_pins_and_names_round_trip_through_the_library_index() -> Result<(), String> {
    let mut other = sample("long/name-that-needs-a-distinct-storage-key-42");
    other.pins[0].name = "酸素".into();
    other.pins[1].position_nm[0] = 2_667_000;
    other.pins[1].shape = "inverted".into();
    other.fields[2].value = "Müller".into();
    let mut warnings = Warnings::new();
    let expected = [other, sample("Pair")];
    let bytes = encode(&expected, &mut warnings)?;
    assert!(warnings.iter().any(|w| w.contains("PinFrac")));
    assert!(warnings.iter().any(|w| w.contains("PinWideText")));
    let mut count = 0;
    visit(&bytes, &mut |part| {
        let source = &expected[count];
        assert_eq!(source.name, part.name);
        assert_eq!(part.pins.len(), source.pins.len());
        for (a, b) in part.pins.iter().zip(&source.pins) {
            assert_eq!(a.number, b.number);
            assert_eq!(a.name, b.name);
            assert_eq!(a.position_nm, b.position_nm);
            assert_eq!(a.angle, b.angle);
            assert_eq!(a.length_nm, b.length_nm);
            assert_eq!(a.shape, b.shape);
        }
        assert_eq!(part.field("Reference"), "U");
        assert_eq!(part.field("Value"), part.name);
        assert_eq!(part.field("Manufacturer"), source.field("Manufacturer"));
        assert_eq!(
            part.artwork.graphics[0].geometry,
            source.artwork.graphics[0].geometry
        );
        count += 1;
        Ok(())
    })?;
    assert_eq!(count, 2);
    Ok(())
}

#[test]
fn ambiguous_connections_and_conflicting_names_are_rejected() {
    let mut warnings = Warnings::new();
    let mut bad = sample("Bad");
    bad.pins[0].number = "B2".into();
    assert!(encode(&[bad], &mut warnings).is_err_and(|e| e.contains("Bad")));
    let mut stacked = sample("Stack");
    stacked.pins[0].position_nm = stacked.pins[1].position_nm;
    assert!(encode(&[stacked], &mut warnings).is_err());
    let mut hidden = sample("Hidden");
    hidden.pins[0].hidden = true;
    assert!(encode(&[hidden], &mut warnings).is_err());
    let mut off_grid = sample("Unrepresentable");
    off_grid.pins[0].position_nm[0] += 1;
    assert!(encode(&[off_grid], &mut warnings).is_err());
    assert!(encode(&[sample("X"), sample("x")], &mut warnings).is_err());
    assert!(encode(&[sample("X|LibRef2=injected")], &mut warnings).is_err());
}

#[test]
fn kicad_reads_the_generated_binary_pin_records() -> Result<(), String> {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let temp = tempfile::tempdir().map_err(|why| why.to_string())?;
    let source = temp.path().join("Pair.SchLib");
    let dest = temp.path().join("Pair.kicad_sym");
    let bytes = encode(&[sample("Pair")], &mut Warnings::new())?;
    std::fs::write(&source, bytes).map_err(|why| why.to_string())?;
    let result = std::process::Command::new(cli)
        .args(["sym", "upgrade", "--force", "--output"])
        .arg(&dest)
        .arg(&source)
        .output()
        .map_err(|why| why.to_string())?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let converted = std::fs::read_to_string(dest).map_err(|why| why.to_string())?;
    assert!(converted.contains("(symbol \"Pair\""));
    let pins = converted
        .split("(pin passive line")
        .skip(1)
        .collect::<Vec<_>>();
    assert_eq!(pins.len(), 2);
    for (number, name, pose) in [
        ("A1", "Anode", "-2.54 0 0"),
        ("B2", "Cathode", "2.54 0 180"),
    ] {
        assert!(
            pins.iter()
                .any(|pin| pin.contains(&format!("(number \"{number}\""))
                    && pin.contains(&format!("(name \"{name}\""))
                    && pin.contains(&format!("(at {pose})"))
                    && pin.contains("(length 1.27)"))
        );
    }
    Ok(())
}
