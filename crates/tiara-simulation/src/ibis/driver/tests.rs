use super::*;
use crate::{
    dc_solver::{operating_point, transient},
    spice_netlist::Netlist,
};
use tiara_format_ports::Import;
use tiara_format_spice_library::Subcircuits;
use tiara_formats::ibis::{Corner, DeviceLibrary};

const LIBRARY: &str = include_str!("../../../../../tests/fixtures/IBIS/driver.ibs");
const IO: &str = include_str!("../../../../../tests/fixtures/IBIS/io.ibs");

fn netlist(
    tx: &Driver<'_>,
    data: &str,
    enable: impl std::fmt::Display,
    bias: f64,
) -> io::Result<Netlist> {
    let mut lines = vec![
        format!("Vlow LO 0 {:e}", tx.pulldown_reference),
        format!("Vhigh HI 0 {:e}", tx.pullup_reference),
        format!("Vdata DATA LO {data}"),
        format!("Vbias REF 0 {bias:e}"),
        "Rload SIG REF 50".into(),
    ];
    let deck = driver_deck(tx, "Tx")?;
    let ports = Subcircuits.import(&deck.encode()?)?.remove(0).terminals;
    for port in &ports {
        match port.as_str() {
            "EN" => lines.push(format!("Venable EN LO {enable}")),
            "GC" => lines.push(format!("Vgc GC 0 {:e}", tx.ground_reference)),
            "PC" => lines.push(format!("Vpc PC 0 {:e}", tx.power_reference)),
            "SIG" | "DATA" | "LO" | "HI" => (),
            _ => return Err(invalid("Unexpected driver terminal")),
        }
    }
    for line in deck.render().lines() {
        if line.starts_with(['.', '*']) {
            continue;
        }
        if let Some(tail) = line.strip_prefix('+') {
            lines
                .last_mut()
                .ok_or_else(|| invalid("Unexpected continuation"))?
                .push_str(tail);
        } else if !line.is_empty() {
            lines.push(line.into());
        }
    }
    Ok(Netlist {
        lines,
        ..Netlist::default()
    })
}

fn dc(tx: &Driver<'_>, data: &str, enable: u8, bias: f64) -> io::Result<f64> {
    let table = operating_point(&netlist(tx, data, enable, bias)?).map_err(io::Error::other)?;
    Ok(table
        .column("V(SIG)")
        .ok_or_else(|| invalid("Missing pin voltage"))?[0])
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-9, "{got} versus {want}");
}

#[test]
fn io_release_matches_receiver_clamps_and_recovers_both_rails() -> io::Result<()> {
    let source = DeviceLibrary::read(IO.as_bytes())?;
    for (corner, vcc, drive, package) in [
        (Corner::Typical, 3., 50., 10.),
        (Corner::Minimum, 2.7, 100., 5.),
        (Corner::Maximum, 3.3, 25., 15.),
    ] {
        let tx = source.driver("Demo", "1", None, corner)?;
        let rx = source.receiver("Demo", "1", None, corner)?;
        let divider = 50. / (50. + drive + package);
        close(dc(&tx, "1", 1, 0.)?, vcc * divider);
        close(dc(&tx, "0", 1, vcc)?, vcc * (1. - divider));
        // A 1 V overdrive appears across the 50-ohm source, package
        // resistance and 10-ohm diode above the selected clamp knee.
        for (bias, current) in [
            (-1.5, -1. / (60. + package)),
            (0., 0.),
            (vcc, 0.),
            (vcc + 1.5, 1. / (60. + package)),
        ] {
            let pin = (-50_f64).mul_add(current, bias);
            close(dc(&tx, "1", 0, bias)?, pin);
            close(
                crate::ibis::at_pin_voltage(&rx, pin)?.pin_current(),
                current,
            );
        }
    }
    Ok(())
}

#[test]
fn io_enable_switches_between_same_die_and_external_bias() -> io::Result<()> {
    let source = DeviceLibrary::read(IO.as_bytes())?;
    let tx = source.driver("Demo", "1", None, Corner::Typical)?;
    let gate = "PWL(0 1 12n 1 12.02n 0 15n 0 15.02n 1)";
    // Both endpoints use the same package and C_comp. Wait at least 2 ns
    // after each change, well above the largest RC = (10+50) ohms * 2 pF.
    for (data, bias, driven) in [("0", 3., 3. * 60. / 110.), ("1", 0., 3. * 50. / 110.)] {
        let deck = netlist(&tx, data, gate, bias)?;
        let result = transient(&deck, 20e-12, 18e-9).map_err(io::Error::other)?;
        let v = result
            .column("V(SIG)")
            .ok_or_else(|| invalid("Missing I/O signal"))?;
        for (index, want) in [(590, driven), (730, bias), (890, driven)] {
            assert!(
                (v[index] - want).abs() < 0.0001,
                "{index}: {} vs {want}",
                v[index]
            );
        }
    }
    Ok(())
}

#[test]
fn loaded_drive_and_high_z_at_every_corner() -> io::Result<()> {
    let source = DeviceLibrary::read(LIBRARY.as_bytes())?;
    for (corner, vcc, resistance) in [
        (Corner::Typical, 3., 50.),
        (Corner::Minimum, 2.7, 100.),
        (Corner::Maximum, 3.3, 25.),
    ] {
        let out = source.driver("Demo", "1", None, corner)?;
        let tri = source.driver("Demo", "2", None, corner)?;
        for tx in [&out, &tri] {
            close(dc(tx, "1", 0, 0.)?, vcc * 50. / (50. + resistance));
            close(dc(tx, "0", 0, vcc)?, vcc * resistance / (50. + resistance));
        }
        for data in ["0", "1"] {
            close(dc(&tri, data, 1, 1.25)?, 1.25);
            // Disabled drivers retain both clamps: each knee sees a
            // 10-ohm diode against the 50-ohm test source.
            close(dc(&tri, data, 1, -1.1)?, -0.5 - 0.6 / 6.);
            close(dc(&tri, data, 1, vcc + 1.1)?, vcc + 0.5 + 0.6 / 6.);
        }
    }
    Ok(())
}

#[test]
fn independent_clamp_rails_package_and_inverted_logic() -> io::Result<()> {
    let text=LIBRARY.replace("R_pkg 0 0 0","R_pkg 10 5 15")
        .replace("L_pkg 0 0 0","L_pkg 5n 4n 6n")
        .replace("C_pkg 0 0 0","C_pkg 1p 2p 3p")
        .replace("Non-Inverting","Inverting")
        .replace("Active-Low","Active-High")
        .replace("[Voltage Range] 3 2.7 3.3","[Pulldown Reference] 0.1 0.1 0.1\n[Pullup Reference] 3.1 3.1 3.1\n[GND Clamp Reference] 0 0 0\n[POWER Clamp Reference] 3 3 3");
    let source = DeviceLibrary::read(text.as_bytes())?;
    let tx = source.driver("Demo", "2", Some("TRI"), Corner::Typical)?;
    let deck = driver_deck(&tx, "Tri")?;
    assert_eq!(
        Subcircuits.import(&deck.encode()?)?[0].terminals,
        ["SIG", "LO", "HI", "DATA", "EN", "GC", "PC"]
    );
    assert!(deck.render().contains("Cpin SIG LO 1e-12"));
    assert!(deck.render().contains("Lpin NR NL 5e-9"));
    assert!(driver_deck(&tx, "T\n.end").is_err());
    close(dc(&tx, "0", 1, 0.1)?, 0.1 + 3. * 50. / 110.);
    close(dc(&tx, "1", 1, 3.1)?, 3.1 - 3. * 50. / 110.);
    close(dc(&tx, "0", 0, 4.2)?, 3.5 + 0.7 * 20. / 70.);
    Ok(())
}

#[test]
fn loaded_rise_and_fall_follow_the_two_specified_rates() -> io::Result<()> {
    let source = DeviceLibrary::read(LIBRARY.as_bytes())?;
    let tx = source.driver("Demo", "1", None, Corner::Typical)?;
    // Capacitors start empty. Allow 10 rising time constants to settle
    // before applying a falling edge to the normalized data terminal.
    for (input, load, tau) in [
        ("PWL(0 0 10n 0 10.01n 1)", 0., 1e-9),
        ("PWL(0 1 10n 1 10.01n 0)", 3., 2e-9),
    ] {
        let deck = netlist(&tx, input, 0, load)?;
        let h = 1e-11;
        let result = transient(&deck, h, 15e-9).map_err(io::Error::other)?;
        let v = result
            .column("V(SIG)")
            .ok_or_else(|| invalid("Missing waveform"))?;
        assert!(v.len() >= 1500);
        // Rdriver=Rload=50 ohms. The pin voltage is the midpoint
        // between the weighted 3 V source and the opposite rail.
        for (i, sample) in v.iter().skip(1000).enumerate() {
            let time = f64::from(u32::try_from(i).map_err(io::Error::other)?) * h;
            let expected = (load - 1.5_f64).mul_add((-time / tau).exp(), 1.5);
            assert!(
                (sample - expected).abs() < 0.004,
                "sample {i}, {sample} vs {expected}"
            );
        }
    }
    Ok(())
}

#[test]
fn current_limited_pullup_changes_the_weight_and_output_swing() -> io::Result<()> {
    let text = LIBRARY.replace("7 -140m -70m -280m", "1 -30m -15m -60m\n7 -30m -15m -60m");
    let source = DeviceLibrary::read(text.as_bytes())?;
    let tx = source.driver("Demo", "1", None, Corner::Typical)?;
    // At 30 mA saturation the loaded voltage obeys
    // (2 - w) * V / 50 = w * 30 mA, hence w = 2q/(1+q) for q = V / 1.5.
    // The remaining fractions (1-w) at q=20%,80% are 2/3 and 1/9.
    close(dc(&tx, "1", 0, 0.)?, 1.5);
    close(dc(&tx, "0.5", 0, 0.)?, 0.5);
    let actual = ramp::time_constant(&tx, true)?;
    close(actual / tx.rise_seconds, 6_f64.ln().recip());
    Ok(())
}

#[test]
fn refuse_extrapolated_or_nonmonotone_loaded_tables() -> io::Result<()> {
    for (replacement, reason) in [
        ("2 -40m -70m -280m", "cover the output rails"),
        (
            "1 -100m -15m -60m\n2 -20m -15m -60m\n7 -140m -70m -280m",
            "monotone",
        ),
    ] {
        let text = LIBRARY.replace("7 -140m -70m -280m", replacement);
        let source = DeviceLibrary::read(text.as_bytes())?;
        let tx = source.driver("Demo", "1", None, Corner::Typical)?;
        assert!(driver_deck(&tx, "Tx").is_err_and(|e| e.to_string().contains(reason)));
    }
    Ok(())
}

#[test]
fn calibration_removes_fixture_die_capacitance_once() -> io::Result<()> {
    let text = LIBRARY.replace("C_comp 0 0 0", "C_comp 20p 20p 20p");
    let source = DeviceLibrary::read(text.as_bytes())?;
    let tx = source.driver("Demo", "1", None, Corner::Typical)?;
    // Two cascaded first-order poles. The second pole is (50 || 50) Ω * 20 pF.
    let load = 25.0 * 20e-12;
    for (rise, target) in [(true, 1e-9 * 4_f64.ln()), (false, 2e-9 * 4_f64.ln())] {
        let tau = ramp::time_constant(&tx, rise)?;
        let crossing = |fraction: f64| {
            let (mut lo, mut hi) = (0., 12. * target);
            for _ in 0..50 {
                let t = f64::midpoint(lo, hi);
                let remaining =
                    tau.mul_add((-t / tau).exp(), -load * (-t / load).exp()) / (tau - load);
                if 1. - remaining > fraction {
                    hi = t;
                } else {
                    lo = t;
                }
            }
            lo
        };
        let duration = crossing(0.8) - crossing(0.2);
        assert!(
            (duration / target - 1.).abs() < 0.002,
            "{duration} vs {target}"
        );
    }
    let impossible = DeviceLibrary::read(text.replace("20p", "2n").as_bytes())?;
    assert!(driver_deck(&impossible.driver("Demo", "1", None, Corner::Typical)?, "D").is_err());
    Ok(())
}
