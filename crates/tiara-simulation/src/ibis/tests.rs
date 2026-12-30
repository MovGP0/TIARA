use super::*;
use Corner::{Maximum, Minimum, Typical};
use tiara_formats::ibis::{Corner, DeviceLibrary};

const INPUT: &str = "[IBIS Ver] 4.0
[Component] Demo
[Package]
R_pkg 0.5 0.75 0.25
L_pkg 4n 3n 5n
C_pkg 2p 1p 3p
[Pin] signal_name model_name R_pin L_pin C_pin
1 RX M 2 NA NA
2 RX M
3 RX M 0 0 0
[Model] M
Model_type Input
C_comp 4p 3p 5p
[Voltage Range] 3 2 4
[GND Clamp Reference] 0.2 0.2 0.2
[POWER Clamp Reference] 3.3 3.3 3.3
[GND Clamp]
-1 -50m -40m -60m
-0.5 -10m -8m -12m
0 0 0 0
5 0 0 0
[POWER Clamp]
-1 40m 32m 48m
-0.5 8m 6.4m 9.6m
0 0 0 0
5 0 0 0
[End]
";

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-12, "got {got}, expected {want}");
}

#[test]
fn pin_drop_and_rail_signs_hold_across_corners() -> io::Result<()> {
    let source = DeviceLibrary::read(INPUT.as_bytes())?;
    for (corner, factor) in [(Typical, 1.), (Minimum, 0.8), (Maximum, 1.2)] {
        let rx = source.receiver("Demo", "1", None, corner)?;
        for (die, ground, power) in [
            (-0.8, -0.05, 0.0),
            (-0.55, -0.030, 0.0),
            (-0.3, -0.01, 0.0),
            (0.2, 0.0, 0.0),
            (1.2, 0.0, 0.0),
            (3.3, 0.0, 0.0),
            (3.8, 0.0, 0.008),
            (4.0, 0.0, 0.0208),
            (4.3, 0.0, 0.04),
        ] {
            let at_die = at_die_voltage(&rx, die)?;
            close(at_die.ground_current, ground * factor);
            close(at_die.power_current, power * factor);
            let external = f64::mul_add(2.0 * (ground + power), factor, die);
            close(at_die.pin_voltage, external);
            let solved = at_pin_voltage(&rx, external)?;
            close(solved.die_voltage, die);
            close(solved.pin_current(), (ground + power) * factor);
        }
    }
    let package = source.receiver("Demo", "2", None, Typical)?;
    close(at_pin_voltage(&package, -0.565)?.die_voltage, -0.55);
    close(at_pin_voltage(&package, 4.0104)?.die_voltage, 4.0);
    let ideal = source.receiver("Demo", "3", None, Typical)?;
    close(at_pin_voltage(&ideal, -0.55)?.pin_current(), -0.03);
    for v in [-1.0, 4.5, f64::NAN, f64::INFINITY] {
        assert!(at_die_voltage(&package, v).is_err());
        assert!(at_pin_voltage(&package, v).is_err());
    }
    Ok(())
}

#[test]
fn both_currents_contribute_with_independent_breakpoints() -> io::Result<()> {
    let text = INPUT
        .replace(
            "0 0 0 0\n5 0 0 0\n[POWER Clamp]",
            "0 0 0 0\n5 5m 5m 5m\n[POWER Clamp]",
        )
        .replace("5 0 0 0\n[End]", "5 -10m -10m -10m\n[End]");
    let source = DeviceLibrary::read(text.as_bytes())?;
    let rx = source.receiver("Demo", "1", None, Typical)?;
    let bias = at_pin_voltage(&rx, 2.0f64.mul_add(0.001 - 0.0042, 1.2))?;
    close(bias.die_voltage, 1.2);
    close(bias.ground_current, 0.001);
    close(bias.power_current, -0.0042);
    Ok(())
}

#[test]
fn multiple_roots_and_flat_intervals_are_ambiguous() -> io::Result<()> {
    for peak in ["1", "0.25"] {
        let text = INPUT.replace("-10m -8m -12m", &format!("{peak} 0 0"));
        let source = DeviceLibrary::read(text.as_bytes())?;
        let rx = source.receiver("Demo", "1", None, Typical)?;
        assert!(at_pin_voltage(&rx, 0.2).is_err_and(|e| e.to_string().contains("Multiple")));
    }
    Ok(())
}

#[test]
fn repository_receivers_solve_within_the_measured_domain() -> io::Result<()> {
    let mut count = 0;
    for name in ["buffer", "monitor", "matrix"] {
        let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
            .join("IBIS")
            .join(format!("{name}.ibs"));
        let lib = DeviceLibrary::read(&std::fs::read(path)?)?;
        for c in &lib.library().components {
            for pin in &c.pins {
                for m in &lib.library().models {
                    let choice = Some(m.name.as_str());
                    if m.model_type != "Input"
                        || lib
                            .library()
                            .select_pin(&c.name, &pin.name, choice, Typical)
                            .is_err()
                    {
                        continue;
                    }
                    for corner in [Typical, Minimum, Maximum] {
                        let rx = lib.receiver(&c.name, &pin.name, choice, corner)?;
                        check_receiver_deck(&rx, name)?;
                        let volts = f64::midpoint(rx.ground_reference, rx.power_reference);
                        let bias = at_pin_voltage(&rx, volts)?;
                        close(
                            bias.pin_current()
                                .mul_add(rx.parasitics().resistance, bias.die_voltage),
                            volts,
                        );
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(count, (32 + 13 + 32) * 3);
    Ok(())
}

#[test]
fn roundoff_near_measured_boundaries_does_not_duplicate_a_root() -> io::Result<()> {
    let source = DeviceLibrary::read(INPUT.as_bytes())?;
    let rx = source.receiver("Demo", "1", None, Minimum)?;
    close(
        at_pin_voltage(&rx, -0.880_000_000_000_000_1)?.die_voltage,
        -0.8,
    );
    assert!(at_pin_voltage(&rx, -0.880_000_000_1).is_err());
    let text = INPUT.replace(
        "0 0 0 0\n5 0 0 0\n[End]",
        "0 0 0 0\n3.1 0 0 0\n5 0 0 0\n[End]",
    );
    let source = DeviceLibrary::read(text.as_bytes())?;
    let rx = source.receiver("Demo", "1", None, Typical)?;
    close(at_pin_voltage(&rx, 0.2)?.die_voltage, 0.2);
    let disjoint = INPUT.replace("3.3 3.3 3.3", "30 30 30");
    let source = DeviceLibrary::read(disjoint.as_bytes())?;
    assert!(
        source
            .receiver("Demo", "1", None, Typical)
            .is_err_and(|e| e.to_string().contains("common voltage"))
    );
    Ok(())
}

#[test]
fn subcircuit_exposes_only_the_required_rails_and_no_vendor_syntax() -> io::Result<()> {
    use tiara_format_ports::Import;
    use tiara_format_spice_library::Subcircuits;

    let source = DeviceLibrary::read(INPUT.replace("Demo", "untrusted;*").as_bytes())?;
    let rx = source.receiver("untrusted;*", "1", None, Typical)?;
    for invalid in [
        "",
        "9invalid",
        "M 1",
        ".end",
        "A\n.include bad",
        "m;bad",
        "a\tb",
        &"x".repeat(65),
    ] {
        assert!(receiver_deck(&rx, invalid).is_err());
    }
    let deck = receiver_deck(&rx, "Load_1")?;
    let bytes = deck.encode()?;
    let interfaces = Subcircuits.import(&bytes)?;
    assert_eq!(interfaces.len(), 1);
    let entry = &interfaces[0];
    assert_eq!(entry.name, "Load_1");
    assert_eq!(entry.terminals, ["SIG", "LO", "HI"]);
    assert!(entry.optional_terminals.is_empty());
    assert!(entry.defaults.is_empty());
    let text = deck.render();
    assert!(!text.contains("untrusted"));
    assert!(text.contains("Rpin SIG NR 2e0"));
    assert!(text.contains("Lpin NR NL 4e-9"));
    assert!(text.contains("Cpin SIG LO 2e-12"));
    assert!(text.contains("Cdie NL LO 4e-12"));
    assert!(text.contains("Bgnd NL LO I=pwl(v(NL,LO)"));
    assert!(text.contains("Bpwr NL HI I=pwl(v(HI,NL)"));
    assert_eq!(tiara_format_spice::decode(&bytes)?.render(), text);

    let ideal = source.receiver("untrusted;*", "3", None, Typical)?;
    let ideal_deck = receiver_deck(&ideal, "Ideal")?.render();
    assert!(!ideal_deck.contains("pin "));
    assert!(ideal_deck.contains("Cdie SIG LO"));
    assert!(ideal_deck.contains("Bpwr SIG HI I=pwl(v(HI,SIG)"));
    Ok(())
}

fn check_receiver_deck(rx: &Receiver<'_>, library: &str) -> io::Result<()> {
    use tiara_format_ports::Import;
    use tiara_format_spice_library::Subcircuits;
    let deck = receiver_deck(rx, "Receiver")?;
    let bytes = deck.encode()?;
    let interfaces = Subcircuits.import(&bytes)?;
    assert_eq!(interfaces.len(), 1);
    let pins = &interfaces[0].terminals;
    if library == "buffer" {
        assert_eq!(pins, &["SIG", "LO"]);
    } else {
        assert_eq!(pins, &["SIG", "LO", "HI"]);
    }
    check_placed(rx, &deck.render(), pins)
}

// Verify the public draft and generic SPICE export paths at both clamps
// and at mid-supply against the independent single-receiver knot solver.
fn check_placed(rx: &Receiver<'_>, source: &str, terminals: &[String]) -> io::Result<()> {
    use tiara_circuit::macro_interface::{Interface, PinBinding, Source};
    use tiara_circuit::schematic_document::{Document, Pin, Point, Sheet, WireKind};
    use tiara_circuit::spice_netlist::{Spice, of};
    use tiara_format_ports::{Export, Import};

    let interface = Interface {
        name: "Test".into(),
        source: Source::Spice {
            link: None,
            library: "input.ibs".into(),
            model: "Receiver".into(),
            defaults: String::new(),
            embedded: Some(source.into()),
        },
        terminals: terminals.to_vec(),
        pins: terminals
            .iter()
            .enumerate()
            .map(|(terminal, name)| PinBinding {
                name: name.clone(),
                terminal,
            })
            .collect(),
        layout: None,
        library: None,
        device: None,
    };
    let body = Document::default()
        .with_macro_interface(interface)
        .map_err(io::Error::other)?;
    let mut sheet = Sheet::default();
    let ground = Point::new(0, 0);
    sheet.draw_wire(ground, ground.moved(4, 0), WireKind::Wire);
    sheet.place_pinned("GND", ground, vec![Pin::new("0", ground)]);
    let low = rx.ground_reference;
    let high = rx.power_reference;
    let mut signal = None;
    let mut pins = Vec::new();
    for ((name, y), value) in terminals.iter().zip([10, 20, 30]).zip([0., low, high]) {
        let at = Point::new(0, y);
        sheet.draw_wire(at, at.moved(4, 0), WireKind::Wire);
        pins.push(Pin::new(name, at));
        let id = sheet.place_pinned_with_value(
            "V",
            ground,
            vec![Pin::new("+", at), Pin::new("-", ground)],
            format!("DC {value:e} AC 0"),
        );
        if name == "SIG" {
            signal = Some(id);
        }
    }
    sheet
        .place_macro(body, pins, ground)
        .map_err(io::Error::other)?;
    let signal = signal.ok_or_else(|| invalid("No signal terminal"))?;
    for voltage in [low - 0.5, low, f64::midpoint(low, high), high, high + 0.5] {
        sheet.set_value(signal, format!("{voltage:e}"));
        let netlist = of(sheet.document(), "Receiver");
        let mut bytes = Vec::new();
        Spice.export(&netlist, &mut bytes)?;
        let reopened = Spice.import(&bytes)?;
        let result = crate::dc_solver::operating_point(&reopened);
        let reference = at_pin_voltage(rx, voltage);
        match (reference, result) {
            (Ok(want), Ok(table)) => {
                let got = -table
                    .column("I(V1)")
                    .ok_or_else(|| invalid("No signal source"))?[0];
                assert!(
                    (got - want.pin_current()).abs() < 1e-10,
                    "{} {voltage}: {got} vs {}",
                    rx.selected.model.name,
                    want.pin_current()
                );
            }
            (Err(_), Err(why)) if why.to_string().contains("outside measured") => {}
            (expected, actual) => panic!(
                "{} {voltage}: {expected:?} vs {actual:?}",
                rx.selected.model.name
            ),
        }
    }
    // A non-symmetric rail fraction avoids table knees at half-supply.
    let pin = (high - low).mul_add(0.461_351_9, low);
    sheet.set_value(signal, format!("DC {pin:e} AC 1"));
    let mut bytes = Vec::new();
    Spice.export(&of(sheet.document(), "AC input load"), &mut bytes)?;
    check_ac(rx, &Spice.import(&bytes)?, pin)
}

// Resolve the derivative independently in absolute die-voltage coordinates.
// The PWL solver sees only exported, rail-relative circuit elements.
fn differential(table: &[Sample], die: f64) -> io::Result<f64> {
    if table.is_empty() {
        return Ok(0.);
    }
    let segment = table
        .windows(2)
        .find(|p| p[0].die_voltage < die && die < p[1].die_voltage)
        .ok_or_else(|| invalid("AC reference must be strictly inside a measured segment"))?;
    Ok((segment[1].current - segment[0].current)
        / (segment[1].die_voltage - segment[0].die_voltage))
}

fn check_ac(rx: &Receiver<'_>, deck: &crate::spice_netlist::Netlist, pin: f64) -> io::Result<()> {
    use tiara_spice::Complex64 as C;
    let die = at_pin_voltage(rx, pin)?.die_voltage;
    let g = differential(rx.ground(), die)? + differential(rx.power(), die)?;
    let package = rx.parasitics();
    for frequency in [1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10] {
        let s = C::new(0., std::f64::consts::TAU * frequency);
        let y = C::new(g, 0.) + s * rx.die_capacitance;
        let z = C::new(package.resistance, 0.) + s * package.inductance;
        let expected = s * package.capacitance + y / (C::ONE + z * y);
        let table = crate::ac_solver::ac_nodal(deck, frequency).map_err(io::Error::other)?;
        let current = |name| {
            table
                .column(name)
                .map(|values| values[0])
                .ok_or_else(|| invalid("Missing AC source current"))
        };
        let actual = -C::new(current("Re(I(V1))")?, current("Im(I(V1))")?);
        assert!(
            (actual - expected).norm() < expected.norm().mul_add(1e-8, 1e-11),
            "{} at {frequency} Hz: {actual} instead of {expected}",
            rx.selected.model.name
        );
    }
    Ok(())
}
