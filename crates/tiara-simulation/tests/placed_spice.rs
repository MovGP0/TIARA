//! Exercise the public placement -> electrical netlist -> solver boundary.
use tiara_circuit::macro_interface::{Interface, PinBinding, Source};
use tiara_circuit::schematic_document::{Document, Pin, Point, Sheet, WireKind};
use tiara_circuit::spice_netlist::{Netlist, node_at, of};
use tiara_simulation::dc_solver::operating_point;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn divider(body: Option<&str>, header: &str) -> Result<Document> {
    let source = Source::Spice {
        link: None,
        library: "never-open.lib".into(),
        model: "Divider".into(),
        defaults: "high=3k low=1k".into(),
        embedded: body.map(|cards| {
            format!(".SUBCKT Divider {header} PARAMS: high=3k low=1k\n{cards}\n.ends Divider")
                .into()
        }),
    };
    Ok(Document::default().with_macro_interface(Interface {
        name: "Passive".into(),
        source,
        terminals: ["TOP", "TAP", "RET"].map(str::to_owned).to_vec(),
        pins: [("Out", 1), ("Minus", 2), ("Plus", 0)]
            .map(|(name, terminal)| PinBinding {
                name: name.into(),
                terminal,
            })
            .to_vec(),
        library: None,
        device: None,
        layout: None,
    })?)
}

const fn at(row: i32) -> Point {
    Point::new(0, row * 10)
}

fn connect(sheet: &mut Sheet, kind: &str, from: i32, to: i32, value: &str) {
    sheet.place_pinned_with_value(
        kind,
        at(0),
        vec![Pin::new("1", at(from)), Pin::new("2", at(to))],
        value,
    );
}

fn circuit(macro_body: &Document, coupled: bool) -> Result<Sheet> {
    let mut sheet = Sheet::default();
    for row in 0..=4 {
        sheet.draw_wire(at(row), at(row).moved(4, 0), WireKind::Wire);
    }
    sheet.place_pinned("GND", at(0), vec![Pin::new("1", at(0))]);
    for (tap, ret) in [(2, 0), (3, if coupled { 4 } else { 0 })] {
        let pins = vec![
            Pin::new("Out", at(tap)),
            Pin::new("Minus", at(ret)),
            Pin::new("Plus", at(1)),
        ];
        sheet.place_macro(macro_body.clone(), pins, at(0))?;
    }
    connect(&mut sheet, "V", 1, 0, "12");
    if coupled {
        connect(&mut sheet, "V", 4, 0, "4");
        connect(&mut sheet, "R", 2, 3, "1k");
    }
    Ok(sheet)
}

fn check(sheet: &Sheet, expected: [f64; 2], supply: f64) -> Result<Netlist> {
    let netlist = of(sheet.document(), "Permuted dividers");
    assert!(netlist.wanting.is_empty(), "{:?}", netlist.wanting);
    let result = operating_point(&netlist)?;
    for (row, want) in [2, 3].into_iter().zip(expected) {
        let node = node_at(sheet.document(), at(row)).ok_or("missing tap")?;
        assert!(
            (result.column(&format!("V({node})")).ok_or("no voltage")?[0] - want).abs() < 1e-10
        );
    }
    assert!((result.column("I(V1)").ok_or("no source current")?[0] + supply).abs() < 1e-12);
    Ok(netlist)
}

#[test]
fn reordered_terminals_defaults_and_two_private_midpoints() -> Result<()> {
    let body = divider(
        Some("R1 top MID 1k\nR2 mid tap 2k\nR3 TAP RET {LoW}"),
        "TOP TAP RET",
    )?;
    let sheet = circuit(&body, false)?;
    let netlist = check(&sheet, [3., 3.], 0.006)?;
    assert_eq!(netlist.lines.len(), 7);
    let mids: Vec<_> = netlist
        .lines
        .iter()
        .filter(|s| s.contains("_R1 "))
        .filter_map(|s| s.split_whitespace().nth(2))
        .collect();
    assert_eq!(mids.len(), 2);
    assert_ne!(mids[0], mids[1]);
    // KCL with a 4 V second return and a 1k bridge gives
    // 7a - 3b = 12 and 7b - 3a = 24.
    let coupled = circuit(&body, true)?;
    check(&coupled, [3.9, 5.1], 0.005)?;
    let direct = divider(Some("R1 TOP TAP {high}\nR2 TAP RET {low}"), "TOP TAP RET")?;
    check(&circuit(&direct, true)?, [3.9, 5.1], 0.005)?;
    Ok(())
}

#[test]
fn grounded_optional_supply_is_not_a_visual_pin() -> Result<()> {
    let body = divider(
        Some("R1 TOP TAP {high}\nR2 TAP VSS {low}"),
        "TOP TAP RET OPTIONAL: VSS=0",
    )?;
    check(&circuit(&body, false)?, [3., 3.], 0.006)?;
    Ok(())
}

#[test]
fn unresolved_sources_and_unsafe_bodies_cannot_silently_run() -> Result<()> {
    for (cards, header, why) in [
        (None, "TOP TAP RET", "Linked SPICE"),
        (Some("R1 TOP TAP 2"), "TOP RET TAP", "saved declaration"),
        (
            Some("R1 TOP TAP 2"),
            "TOP TAP RET OPTIONAL: VDD=$G_DPWR",
            "VDD",
        ),
        (
            Some("R1 TOP TAP 1k\n.include other.lib"),
            "TOP TAP RET",
            ".include",
        ),
        (Some("R1 TOP TAP {typo}"), "TOP TAP RET", "typo"),
        (
            Some("R1 TOP TAP 2\nr1 TAP RET 2"),
            "TOP TAP RET",
            "Duplicate",
        ),
        (Some("X1 TOP TAP Unknown"), "TOP TAP RET", "X1"),
        (Some("B1 TAP RET I=sin(time)"), "TOP TAP RET", "pwl"),
    ] {
        let sheet = circuit(&divider(cards, header)?, false)?;
        let netlist = of(sheet.document(), "Invalid");
        assert_eq!(netlist.lines, ["V1 1 0 12"]);
        assert_eq!(netlist.wanting.len(), 2);
        assert!(
            netlist.wanting.iter().all(|w| w.contains(why)),
            "{:?}",
            netlist.wanting
        );
        assert!(operating_point(&netlist).is_err());
    }
    Ok(())
}
