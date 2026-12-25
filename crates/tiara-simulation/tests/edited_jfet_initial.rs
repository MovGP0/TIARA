//! Physical charge and terminal constraints for saved JFET startup.
use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
use tiara_simulation::{
    analysis_request::{StartingPoint, TransientSettings},
    editable_netlist::{Diagnostic, TransientRun, compile},
    simulator::Table,
};

const MIRRORS: [(&str, f64); 2] = [("NJF", 1.), ("PJF", -1.)];

fn run(deck: &str, settings: Option<&TransientSettings>) -> Result<Table, Diagnostic> {
    let TransientRun::Results(table) = compile(deck)?.transient(settings)? else {
        panic!("missing transient");
    };
    Ok(table)
}

fn close(got: f64, expected: f64, tolerance: f64) {
    assert!(
        (got - expected).abs() < tolerance,
        "{got:e} vs {expected:e}"
    );
}

fn column(t: &Table, name: &str) -> Vec<f64> {
    t.column(name).unwrap_or_else(|| panic!("missing {name}"))
}

#[test]
fn signed_voltages_seed_both_gate_charges_in_physical_order() -> Result<(), Diagnostic> {
    for (family, sign) in MIRRORS {
        let deck = format!(
            "Junctions\nRg g 0 1k\nRd d 0 2k\nJ1 d g 0 amp 2 iC={}\n+ , {} M=3\n.model amp {family}(BETA=0 PB=1 CGS=2p CGD=1p IS=1e-24)\n.options GMIN=0\n.tran 1n 4n UIC\n.end",
            2. * sign,
            -sign
        );
        let t = run(&deck, None)?;
        let gate = column(&t, "V(g)");
        let drain = column(&t, "V(d)");
        close(gate[0], -sign, 1e-12);
        close(drain[0], 2. * sign, 1e-12);
        assert!(gate[1].abs() < gate[0].abs() && drain[1].abs() < drain[0].abs());
        // PB=1 V. Integrate C(V)=C0/sqrt(1-sign*V) for each gate junction.
        // The channel is disabled and reverse leakage is below 1e-22 A.
        let charge = |v: f64, c: f64| 2. * sign * c * (1. - sign.mul_add(-v, 1.).sqrt());
        for i in 1..t.rows.len() {
            let dt = t.rows[i][0] - t.rows[i - 1][0];
            let gs = |k: usize| charge(gate[k], 12e-12);
            let gd = |k: usize| charge(gate[k] - drain[k], 6e-12);
            let dgd = gd(i) - gd(i - 1);
            // Backward Euler evaluates resistor currents at the right endpoint.
            close(dgd, dt * drain[i] / 2e3, 1e-20);
            close(gs(i) - gs(i - 1) + dgd, -dt * gate[i] / 1e3, 1e-20);
        }
    }
    Ok(())
}

#[test]
fn initial_constraints_are_behind_both_lead_resistors() -> Result<(), Diagnostic> {
    for (family, sign) in MIRRORS {
        let deck = format!(
            "Leads\nVg g 0 {}\nVd d 0 {sign}\nJ1 d g 0 amp IC={},{}\n.model amp {family}(CGS=2p CGD=1p RS=1k RD=2k)\n.tran 1n 4n UIC\n.end",
            -sign,
            2. * sign,
            -3. * sign
        );
        let t = run(&deck, None)?;
        // At t=0 the intrinsic source is 2 V, drain 4 V for NJF.
        // KCL fixes both ideal source currents even with channel conduction.
        close(column(&t, "I(Vd)")[0], sign * (4. - 1.) / 2e3, 1e-12);
        close(column(&t, "I(Vg)")[0], -sign * (2. / 1e3 + 3. / 2e3), 1e-12);
    }
    Ok(())
}

#[test]
fn omitted_vgs_defaults_to_zero_and_inactive_storage_is_unconstrained() -> Result<(), Diagnostic> {
    let deck = "One junction\nVg g 0 -1\nRd d 0 1k\nJ1 d g 0 amp IC=2\n.model amp NJF(CGD=1p BETA=0)\n.tran 1n 4n UIC\n.end";
    let t = run(deck, None)?;
    // VGD = 0 - 2, so the externally fixed gate at -1 places the drain at +1.
    close(column(&t, "V(d)")[0], 1., 1e-12);
    Ok(())
}

#[test]
fn normal_bias_zero_and_saved_startup_remain_distinct() -> Result<(), Diagnostic> {
    let deck = "Three modes\nV1 x 0 -1\nRg x g 1k\nJ1 0 g 0 amp IC=0,-3\n.model amp NJF(CGS=1p IS=1e-24)\n.options GMIN=0\n";
    for (start, expected) in [
        (StartingPoint::CalculateOperatingPoint, -1.),
        (StartingPoint::ZeroInitialValues, 0.),
        (StartingPoint::UseInitialConditions, -3.),
    ] {
        let settings = TransientSettings {
            starting_point: start,
            end_display: "4n".into(),
            ..Default::default()
        };
        let t = run(&format!("{deck}.end"), Some(&settings))?;
        close(column(&t, "V(g)")[0], expected, 1e-12);
    }
    for (uic, expected) in [("", -1.), (" UIC", -3.)] {
        let t = run(&format!("{deck}.tran 1n 4n{uic}\n.end"), None)?;
        close(column(&t, "V(g)")[0], expected, 1e-12);
    }
    Ok(())
}

#[test]
fn matched_local_temperature_bias_stays_constant_for_every_method() -> Result<(), Diagnostic> {
    let deck = "Local\nV1 x 0 -1\nRg x g 1k\nJ1 0 g 0 amp TEMP=127 IC=0,-1\n.model amp NJF(CGS=2p CGD=1p PB=1 IS=1e-25 EG=0)\n.options TEMP=0 GMIN=0\n.end";
    for integration in [
        None,
        Some(TransientIntegration {
            method: TransientIntegrationMethod::Trapezoidal,
            order: 2,
        }),
        Some(TransientIntegration {
            method: TransientIntegrationMethod::Gear,
            order: 2,
        }),
    ] {
        let settings = TransientSettings {
            starting_point: StartingPoint::UseInitialConditions,
            integration,
            end_display: "10n".into(),
            ..Default::default()
        };
        let t = run(deck, Some(&settings))?;
        for v in column(&t, "V(g)") {
            close(v, -1., 1e-9);
        }
    }
    Ok(())
}

#[test]
fn invalid_inputs_and_contradictory_constraints_select_the_source() -> Result<(), Diagnostic> {
    for (option, token) in [
        ("IC=oops,-1", "oops"),
        ("IC=0,\n+ 1e999", "1e999"),
        ("ic=-1e308,1e308", "-1e308"),
        ("IC=1,2 ic=3", "ic"),
    ] {
        let deck = format!("µ circuit\nJ1 d g 0 amp {option}\n.model amp NJF(CGS=1p)\n.end");
        let err = compile(&deck).unwrap_err();
        assert_eq!(&deck[err.bytes], token);
    }
    let deck = "Conflict\nVg g 0 -1\nJbad 0 g 0 amp IC=0,-2\n.model amp NJF(CGS=1p)\n.tran 1n 4n UIC\n.end";
    let err = run(deck, None).unwrap_err();
    assert_eq!(&deck[err.bytes], "Jbad");
    assert!(err.message.contains("conflicts"), "{}", err.message);
    let ok = run(&deck.replace("IC=0,-2", "IC=0,-1"), None)?;
    close(column(&ok, "V(g)")[0], -1., 1e-12);
    Ok(())
}

#[test]
fn floating_gate_keeps_its_saved_charge_across_adaptive_retries_and_edges() -> Result<(), Diagnostic>
{
    // Expose the drain lead resistor explicitly, so both junction
    // voltages are observable even in the middle of the transient.
    let deck = "Floating gate\nV1 x 0 PULSE(0 2 1n 0 0 3n 20n)\nRd x d 1k\nJ1 d g 0 amp IC=0,-1\n.model amp NJF(BETA=0 PB=1 CGS=10p CGD=1p IS=1e-24)\n.options GMIN=0 CHGTOL=1e-17\n.tran 0 12n 0 10n UIC\n.end";
    let t = run(deck, None)?;
    let gate = column(&t, "V(g)");
    let drain = column(&t, "V(d)");
    let q0 = 2. * 11e-12 * (1. - 2_f64.sqrt());
    let mut rise = false;
    let mut fall = false;
    let mut refined = false;
    for (i, row) in t.rows.iter().enumerate() {
        let v = gate[i];
        let d = drain[i];
        assert!(v < 0. && v < d);
        let gs = 20e-12 * (1. - (1. - v).sqrt());
        let gd = 2e-12 * (1. - (1. - v + d).sqrt());
        close(gs + gd, q0, 1e-20);
        if (row[0] - 1e-9).abs() < 1e-20 {
            rise = true;
            close(v, -1., 1e-9);
            close(d, 0., 1e-9);
        }
        if (row[0] - 4e-9).abs() < 1e-20 {
            fall = true;
            assert!(d > 1.8 && v > -0.95);
        }
        if i > 0 && row[0] > 1e-9 && row[0] < 2e-9 && row[0] - t.rows[i - 1][0] < 1e-11 {
            refined = true;
        }
    }
    assert!(rise && fall && refined);
    assert!(drain.last().is_some_and(|d| d.abs() < 0.001));
    Ok(())
}

#[test]
fn gate_discharge_matches_the_continuous_depletion_solution() -> Result<(), Diagnostic> {
    for (family, sign) in MIRRORS {
        let deck = format!(
            "JFET gate discharge\nV1 bias 0 {}\nRg bias gate 1k\nJ1 0 gate 0 amp IC=0,{}\n.model amp {family}(CGS=1p IS=1e-24 PB=1)\n.options GMIN=0 CHGTOL=1e-17 TRTOL=1\n.tran 250p 5n 0 250p UIC\n.end",
            -sign,
            -3. * sign
        );
        let t = run(&deck, None)?;
        assert_eq!(t.rows.len(), 21);
        // For PB=1 V use u=sqrt(1-sign*Vg) and Q=sign*2*C*(1-u).
        // KCL gives 2*R*C*du/dt = 2-u². Initially u=2. The ratio
        // (u-sqrt(2))/(u+sqrt(2)) decays exponentially.
        let a = 2_f64.sqrt();
        let initial_ratio = (2. - a) / (2. + a);
        for (row, v) in t.rows.iter().zip(column(&t, "V(gate)")) {
            let ratio = initial_ratio * (-a * row[0] / (1e3 * 1e-12)).exp();
            let u = a * (1. + ratio) / (1. - ratio);
            close(v, sign * u.mul_add(-u, 1.), 5e-4);
        }
    }
    Ok(())
}
