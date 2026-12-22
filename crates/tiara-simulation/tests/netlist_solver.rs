//! A model refusal must survive conversion and the solver boundary.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tiara_circuit::device_catalogue::Catalogue;
use tiara_circuit::schematic_document::{Id, Pin, Point, Sheet, WireKind};
use tiara_circuit::spice_netlist::{Analysis, node_at, of};
use tiara_circuit::symbol_library::SymbolLibrary;
use tiara_simulation::simulator::Simulator;

#[test]
fn a_plain_diode_model_is_not_silently_replaced_by_default_parameters() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(-3, 0), Point::new(-3, -2), WireKind::Wire);
    sheet.draw_wire(Point::new(3, 0), Point::new(3, 2), WireKind::Wire);
    sheet.place_pinned_with_value(
        "D",
        Point::default(),
        vec![
            Pin::new("A", Point::new(-3, 0)),
            Pin::new("K", Point::new(3, 0)),
        ],
        "VENDOR_MODEL",
    );
    let netlist = of(sheet.document(), "Unresolved diode");
    assert!(
        netlist
            .wanting
            .iter()
            .any(|why| why.contains("D1") && why.contains("VENDOR_MODEL")),
        "{:?}",
        netlist.wanting
    );
    assert!(
        tiara_simulation::dc_solver::operating_point(&netlist)
            .unwrap_err()
            .to_string()
            .contains("VENDOR_MODEL")
    );
}

#[test]
fn installed_catalogue_diode_obeys_polarity_and_the_series_resistor() {
    let Some((installation, simulator)) = installed_models() else {
        return;
    };
    let (mut sheet, pins) = place_catalogue(&installation, "MBRM120L").unwrap();
    let anode = pins["A"];
    let cathode = pins["C"];
    let supply = Point::new(100, 100);
    sheet.draw_wire(supply, supply.moved(3, 0), WireKind::Wire);
    sheet.place("GND", cathode);
    let source = element(&mut sheet, "V", supply, cathode, "1");
    element(&mut sheet, "R", supply, anode, "1k");
    let anode = format!("V({})", node_at(sheet.document(), anode).unwrap());

    let forward = solve_catalogue(&simulator, &sheet).unwrap();
    let voltage = forward.column(&anode).unwrap()[0];
    let current = -forward.column("I(V1)").unwrap()[0];
    assert!((0.0..1.0).contains(&voltage));
    assert!((current - (1.0 - voltage) / 1000.0).abs() < 1e-10);

    sheet.set_value(source, "-1");
    let reverse = solve_catalogue(&simulator, &sheet).unwrap();
    let reverse_current = reverse.column("I(V1)").unwrap()[0];
    assert!(reverse_current.abs() < current / 100.0);
}

#[test]
fn installed_catalogue_bjt_uses_the_base_terminal_to_control_collector_current() {
    let Some((installation, simulator)) = installed_models() else {
        return;
    };
    let (mut sheet, pins) = place_catalogue(&installation, "QMJ15001").unwrap();
    let collector = pins["C"];
    let emitter = pins["E"];
    let supply = Point::new(100, 100);
    let bias = Point::new(100, 120);
    sheet.draw_wire(supply, supply.moved(3, 0), WireKind::Wire);
    sheet.draw_wire(bias, bias.moved(3, 0), WireKind::Wire);
    sheet.place("GND", emitter);
    element(&mut sheet, "V", supply, emitter, "5");
    let base_drive = element(&mut sheet, "V", bias, emitter, "0.8");
    element(&mut sheet, "R", supply, collector, "1k");
    element(&mut sheet, "R", bias, pins["B"], "10k");
    let output = format!("V({})", node_at(sheet.document(), collector).unwrap());

    let on = solve_catalogue(&simulator, &sheet).unwrap();
    let collector_voltage = on.column(&output).unwrap()[0];
    let supply_current = on.column("I(V1)").unwrap()[0];
    assert!((0.0..4.0).contains(&collector_voltage));
    assert!((supply_current + (5.0 - collector_voltage) / 1000.0).abs() < 1e-10);

    sheet.set_value(base_drive, "0");
    let off = solve_catalogue(&simulator, &sheet).unwrap();
    assert!((off.column(&output).unwrap()[0] - 5.0).abs() < 1e-5);
}

#[test]
fn installed_catalogue_switch_obeys_enable_with_reordered_symbol_pins() {
    let Some((installation, simulator)) = installed_models() else {
        return;
    };
    let (mut sheet, pins) = place_catalogue(&installation, "HEF4016").unwrap();
    let ground = pins["VSS"];
    sheet.place("GND", ground);
    element(&mut sheet, "V", pins["Y"], ground, "2");
    element(&mut sheet, "V", pins["VDD"], ground, "5");
    let enable = element(&mut sheet, "V", pins["E"], ground, "5");
    element(&mut sheet, "R", pins["Z"], ground, "10k");
    let output = format!("V({})", node_at(sheet.document(), pins["Z"]).unwrap());

    let on = solve_catalogue(&simulator, &sheet)
        .unwrap()
        .column(&output)
        .unwrap()[0];
    sheet.set_value(enable, "0");
    let off = solve_catalogue(&simulator, &sheet)
        .unwrap()
        .column(&output)
        .unwrap()[0];
    // The device enables the path from Y to Z at logic high. The resistor
    // returns Z to ground through the simulated off-state leakage.
    assert!(on > 0.5 && on <= 2.0, "on = {on}");
    assert!(off.abs() < 0.005, "off = {off}");
}

fn installed_models() -> Option<(PathBuf, Simulator)> {
    Some((
        std::env::var_os("TIARA_TINA_HOME")?.into(),
        Simulator::found()?,
    ))
}

fn place_catalogue(
    installation: &Path,
    name: &str,
) -> Result<(Sheet, BTreeMap<String, Point>), String> {
    let catalogue = Catalogue::read_installation(installation);
    let identity = catalogue
        .find(name)
        .ok_or_else(|| format!("Missing installed catalogue entry {name}"))?
        .identity();
    let mut symbols = SymbolLibrary::at(Some(installation.to_path_buf()));
    let drawing = symbols
        .drawing_of(&identity.symbol)
        .ok_or_else(|| format!("Missing installed symbol for {name}"))?;
    let mut sheet = Sheet::default();
    let mut endpoints = BTreeMap::new();
    for pin in &drawing.pins {
        let (dx, dy) = pin.facing.step();
        let far = pin.offset.moved(3 * i32::from(dx), 3 * i32::from(dy));
        sheet.draw_wire(pin.offset, far, WireKind::Wire);
        endpoints.insert(pin.name.clone(), far);
    }
    sheet.place_catalogue(identity, Point::default(), drawing.pins);
    Ok((sheet, endpoints))
}

fn element(sheet: &mut Sheet, kind: &str, from: Point, to: Point, value: &str) -> Id {
    sheet.place_pinned_with_value(
        kind,
        Point::default(),
        vec![Pin::new("1", from), Pin::new("2", to)],
        value,
    )
}

fn solve_catalogue(
    simulator: &Simulator,
    sheet: &Sheet,
) -> Result<tiara_simulation::simulator::Table, String> {
    let deck = of(sheet.document(), "Catalogue fixture").asking_for(Analysis::OperatingPoint);
    if !deck.wanting.is_empty() {
        return Err(deck.wanting.join("\n"));
    }
    simulator.run(&deck).map_err(|why| why.to_string())
}
