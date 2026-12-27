//! Exercise the real catalogue resolver, source wiring and MOS1 body effect.
use std::path::Path;
use tiara_circuit::device_catalogue::{Catalogue, folder_in};
use tiara_circuit::schematic_document::{Pin, Point, Sheet, WireKind};
use tiara_circuit::spice_netlist::{Netlist, node_at};
use tiara_circuit::symbol_library::SymbolLibrary;
use tiara_simulation::dc_solver::operating_point;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn biased_current(model: &str, sign: f64, separate_bulk: bool) -> Result<f64> {
    let root = Path::new(env!("TIARA_TEST_FIXTURES")).join("catalogue-mos");
    let catalogue = Catalogue::read_folder(&folder_in(&root));
    let entry = catalogue.find(model).ok_or("Missing synthetic MOSFET")?;
    let mut sheet = Sheet::default();
    let ground = Point::new(0, 0);
    let source = Point::new(0, 10);
    let gate = Point::new(0, 20);
    let drain = Point::new(0, 30);
    for point in [ground, source, gate, drain] {
        sheet.draw_wire(point, point.moved(4, 0), WireKind::Wire);
    }
    sheet.place("GND", ground);
    let mut pins = vec![
        Pin::new("S", source),
        Pin::new("D", drain),
        Pin::new("G", gate),
    ];
    if separate_bulk {
        pins.push(Pin::new("B", ground));
    }
    sheet.place_catalogue(entry.identity(), ground, pins);
    for (node, volts) in [(drain, 5.), (gate, 3.), (source, 1.)] {
        sheet.place_pinned_with_value(
            "V",
            ground,
            vec![
                Pin::new("1", node.moved(4, 0)),
                Pin::new("2", ground.moved(4, 0)),
            ],
            (sign * volts).to_string(),
        );
    }
    let deck = Netlist::with_catalogue(sheet.document(), "Body bias", &root);
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let table = operating_point(&deck)?;
    let drain_current = table.column("I(V1)").ok_or("Missing drain supply branch")?[0];
    Ok(-sign * drain_current)
}

#[test]
fn three_terminal_body_follows_the_offset_source_for_both_polarities() -> Result<()> {
    // |VGS|=2 V, |VDS|=4 V. Both devices are saturated. With equal
    // default W/L, only the four-terminal control has 1 V reverse body bias.
    for (model, sign) in [("TESTN", 1.), ("TESTP", -1.)] {
        let tied = biased_current(model, sign, false)?;
        let grounded = biased_current(&format!("{model}4"), sign, true)?;
        let expected = |bias: f64| {
            let shift = 0.6 * ((0.64 + bias).sqrt() - 0.64_f64.sqrt());
            0.5 * 200e-6 * (1. - shift).powi(2)
        };
        assert!(
            (tied - expected(0.)).abs() < 1e-9,
            "{model} source-tied: {tied}"
        );
        assert!(
            (grounded - expected(1.)).abs() < 1e-9,
            "{model} grounded: {grounded}"
        );
        assert!(grounded < 0.6 * tied);
    }
    Ok(())
}

#[test]
fn installed_bss83_uses_source_node_from_the_native_symbol() -> Result<()> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let root = Path::new(&home);
    let catalogue = Catalogue::read_folder(&folder_in(root));
    let entry = catalogue.find("BSS83").ok_or("Missing installed BSS83")?;
    let mut symbols = SymbolLibrary::at(Some(root.to_owned()));
    let pins = symbols.pins_of(&entry.symbol);
    assert_eq!(pins.len(), 3);
    let mut sheet = Sheet::default();
    for pin in &pins {
        let (x, y) = pin.facing.step();
        sheet.draw_wire(
            pin.offset,
            pin.offset.moved(3 * i32::from(x), 3 * i32::from(y)),
            WireKind::Wire,
        );
    }
    sheet.place_catalogue(entry.identity(), Point::default(), pins.clone());
    let node = |key: &str| {
        pins.iter()
            .find(|pin| pin.name.eq_ignore_ascii_case(key))
            .and_then(|pin| node_at(sheet.document(), pin.offset))
            .ok_or_else(|| format!("Missing BSS83 pin {key}"))
    };
    let (d, g, s) = (node("D")?, node("G")?, node("S")?);
    assert_ne!(s, "0");
    assert!(s != d && s != g && d != g);
    let deck = Netlist::with_catalogue(sheet.document(), "Installed MOSFET", root);
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let ending = format!(" {d} {g} {s} {s} {}", entry.name);
    assert!(
        deck.lines
            .iter()
            .any(|line| line.starts_with('M') && line.ends_with(&ending))
    );
    Ok(())
}
