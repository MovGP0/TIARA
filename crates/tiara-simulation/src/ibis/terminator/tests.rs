use super::*;
use std::fmt::Write as _;
use tiara_circuit::spice_netlist::{Netlist, Spice, expand_transient_subcircuits};
use tiara_format_ports::Import;
use tiara_formats::ibis::{
    Corner::{Maximum, Minimum, Typical},
    DeviceLibrary,
};
use tiara_spice::Complex64 as C;

const SOURCE: &str = include_str!(concat!(env!("TIARA_TEST_FIXTURES"), "/IBIS/terminator.ibs"));

fn close(got: f64, expected: f64) {
    assert!((got - expected).abs() < 1e-10, "{got} vs {expected}");
}

fn applied(term: &Terminator<'_>, pin: f64) -> io::Result<Netlist> {
    let source = terminator_deck(term, "Test")?.render();
    let mut deck = format!("Terminator\n{source}\nV1 sig 0 DC {pin} AC 1\n");
    let mut nodes = String::from("sig 0");
    if term.uses_power() {
        let v = term
            .power_reference
            .ok_or_else(|| invalid("Missing power bias"))?;
        writeln!(deck, "V2 hi 0 DC {v} AC 0").map_err(io::Error::other)?;
        nodes.push_str(" hi");
    }
    if term.uses_ground_reference() {
        writeln!(deck, "V3 ref 0 DC {} AC 0", term.ground_reference).map_err(io::Error::other)?;
        nodes.push_str(" ref");
    }
    writeln!(deck, "X1 {nodes} Test\n.end").map_err(io::Error::other)?;
    let netlist = Spice.import(deck.as_bytes())?;
    expand_transient_subcircuits(&netlist)
        .map_err(io::Error::other)?
        .ok_or_else(|| invalid("Missing generated subcircuit"))
}

fn check_dc(deck: &Netlist, expected: f64) -> io::Result<()> {
    let op = crate::dc_solver::operating_point(deck).map_err(io::Error::other)?;
    close(
        -op.column("I(V1)")
            .ok_or_else(|| invalid("Missing source current"))?[0],
        expected,
    );
    Ok(())
}

fn check_ac(deck: &Netlist, frequency: f64, expected: C) -> io::Result<()> {
    let op = crate::ac_solver::ac_nodal(deck, frequency).map_err(io::Error::other)?;
    let re = op
        .column("Re(I(V1))")
        .ok_or_else(|| invalid("No real current"))?[0];
    let im = op
        .column("Im(I(V1))")
        .ok_or_else(|| invalid("No imaginary current"))?[0];
    let got = -C::new(re, im);
    assert!(
        (got - expected).norm() < expected.norm().mul_add(1e-8, 1e-11),
        "{frequency}: {got} vs {expected}"
    );
    Ok(())
}

#[test]
fn terminator_split_bias_and_series_rc_load_match_the_exported_deck() -> io::Result<()> {
    let source = DeviceLibrary::read(SOURCE.as_bytes())?;
    let term = source.terminator("Line", "1", None, Typical)?;
    let bias = terminator_at_pin_voltage(&term, 1.02)?;
    close(bias.die_voltage, 1.);
    close(bias.ground_current, 0.01);
    close(bias.rgnd_current, 0.01);
    close(bias.rpower_current, -0.01);
    close(bias.pin_current(), 0.01);
    assert!(terminator_at_pin_voltage(&term, 10.0).is_err());
    assert!(terminator_deck(&term, "X\n.end").is_err());
    let deck = applied(&term, 1.02)?;
    check_dc(&deck, 0.01)?;
    for hz in [1e4, 1e7, 1e9] {
        let s = C::new(0., std::f64::consts::TAU * hz);
        let y_rc = (s * 10e-12) / (C::ONE + s * (50. * 10e-12));
        let y_die = C::new(0.01 + 1. / 100. + 1. / 200., 0.) + s * 3e-12 + y_rc;
        let z_pin = C::new(2., 0.) + s * 1e-9;
        let expected = s * 2e-12 + y_die / (C::ONE + z_pin * y_die);
        check_ac(&deck, hz, expected)?;
    }
    Ok(())
}

#[test]
fn terminator_nonzero_references_drive_only_the_declared_branches() -> io::Result<()> {
    let source = SOURCE.replace("[GND Clamp]", "[GND Clamp Reference] 0.5 0.5 0.5\n[POWER Clamp Reference] 4 4 4\n[POWER Clamp]\n-1 20m 20m 20m\n4 -80m -80m -80m\n[GND Clamp]");
    let lib = DeviceLibrary::read(source.as_bytes())?;
    let term = lib.terminator("Line", "1", None, Typical)?;
    let bias = terminator_at_die_voltage(&term, 1.5)?;
    close(bias.ground_current, 0.01);
    close(bias.power_current, -0.05);
    close(bias.rgnd_current, 0.01);
    close(bias.rpower_current, -2.5 / 200.);
    let total = 0.01 - 0.05 + 0.01 - 2.5 / 200.;
    let pin = 2.0_f64.mul_add(total, 1.5);
    close(terminator_at_pin_voltage(&term, pin)?.die_voltage, 1.5);
    let text = terminator_deck(&term, "Test")?.render();
    assert!(text.contains(".SUBCKT Test SIG LO HI GREF"));
    assert!(text.contains("Cac NRC LO"));
    assert!(text.contains("Cdie NL LO"));
    check_dc(&applied(&term, pin)?, total)
}

#[test]
fn terminator_without_clamps_solves_bias_without_an_artificial_voltage_window() -> io::Result<()> {
    let text = SOURCE.replace("\r\n", "\n").replace(
        "[GND Clamp]\n-1 -10m -10m -10m\n0 0 0 0\n4 40m 40m 40m\n",
        "",
    );
    let source = DeviceLibrary::read(text.as_bytes())?;
    let term = source.terminator("Line", "1", None, Typical)?;
    for die in [-3.0, 0., 1., 4.5] {
        let total = die / 100. + (die - 3.) / 200.;
        let pin = 2.0_f64.mul_add(total, die);
        let bias = terminator_at_pin_voltage(&term, pin)?;
        close(bias.die_voltage, die);
        close(bias.pin_current(), total);
        check_dc(&applied(&term, pin)?, total)?;
    }
    Ok(())
}

fn check_pad(lib: &DeviceLibrary, component: &str, pins: &[&str]) -> io::Result<()> {
    for pin in pins {
        for corner in [Typical, Minimum, Maximum] {
            let term = lib.terminator(component, pin, Some("TERM"), corner)?;
            assert!(term.package_only());
            assert!(!term.uses_power());
            let bias = terminator_at_pin_voltage(&term, 1.25)?;
            close(bias.die_voltage, 1.25);
            close(bias.pin_current(), 0.0);
            let deck = applied(&term, 1.25)?;
            check_dc(&deck, 0.0)?;
            let hz = 1e7;
            check_ac(
                &deck,
                hz,
                C::new(
                    0.,
                    std::f64::consts::TAU * hz * term.parasitics().capacitance,
                ),
            )?;
        }
    }
    Ok(())
}

#[test]
fn terminator_package_only_has_no_invented_leakage_or_supply() -> io::Result<()> {
    check_pad(
        &DeviceLibrary::read(SOURCE.as_bytes())?,
        "Line",
        &["2", "3"],
    )
}

// Optional local TI SBAM018 reference. Never fetch vendor files in a test.
#[test]
fn terminator_original_ads1259_when_available() -> io::Result<()> {
    let Some(path) = std::env::var_os("TIARA_TEST_ADS1259") else {
        return Ok(());
    };
    let lib = DeviceLibrary::read(&std::fs::read(path)?)?;
    check_pad(&lib, "ADS1259", &["1", "2", "13", "16", "17", "18"])
}
