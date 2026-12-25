//! An ideal 1 mV clamp takes one Newton correction and one verification.
//! No simulator reference data are required for these bounds.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, TransientRun, compile};

fn deck(options: &str, analysis: &str) -> String {
    format!(
        "µ clamp\nV1 x 0 DC 1m AC 1\nDload x 0 pn\n.model pn D(IS=1u)\n.options GMIN=0 {options}\n{analysis}\n.end"
    )
}

fn device(text: &str, failure: &Diagnostic) {
    assert_eq!(&text[failure.bytes.clone()], "Dload", "{failure:?}");
    assert!(failure.message.contains("did not converge"), "{failure:?}");
}

#[test]
fn syntax_checks_bounds_duplicates_and_continuations() -> Result<(), Diagnostic> {
    for name in ["ITL1", "ITL2", "ITL4"] {
        for value in ["0", "-1", "1.5", "10.001k", "10001", "NaN", "1e999", ""] {
            let option = if value.is_empty() {
                name.into()
            } else {
                format!("{name}={value}")
            };
            let text = deck(&format!("\n+ {option}"), ".op");
            let e = compile(&text).unwrap_err();
            assert!(e.message.contains(name), "{e:?}");
            assert_eq!(&text[e.bytes], if value.is_empty() { name } else { value });
        }
        let lower = name.to_ascii_lowercase();
        let text = deck(&format!("{name}=1\n.options {lower}=2"), ".op");
        let e = compile(&text).unwrap_err();
        assert_eq!(&text[e.bytes], lower);
        assert!(e.message.contains("Duplicate"));
    }
    let it = compile(&deck("itl1=1\n+ ITL2=2e1, itl4=10k", ".op"))?
        .analyses
        .numerical
        .iterations;
    assert_eq!(
        [it.bias, it.sweep, it.step].map(|n| n.map(std::num::NonZeroU32::get)),
        [Some(1), Some(20), Some(10000)]
    );
    Ok(())
}

#[test]
fn bias_limit_applies_to_op_ac_and_noise_but_never_relaxes_convergence() -> Result<(), Diagnostic> {
    let cards = ".op\n.ac LIN 2 10 100\n.noise V(x) V1 LIN 2 10 100";
    let text = deck("ITL1=1 ITL2=200 ITL4=200", cards);
    device(&text, &compile(&text)?.dc_nodal_voltages().unwrap_err());
    device(&text, &compile(&text)?.ac_nodal_voltages(10.).unwrap_err());
    device(&text, &compile(&text)?.ac_transfer(None).unwrap_err());
    device(&text, &compile(&text)?.noise().unwrap_err());
    for options in ["ITL1=2 ITL2=1 ITL4=1", "ITL2=1 ITL4=1", ""] {
        let good = deck(options, cards);
        assert!((compile(&good)?.dc_nodal_voltages()?[0].volts - 1e-3).abs() < 1e-15);
        assert!((compile(&good)?.ac_nodal_voltages(10.)?[0].magnitude - 1.).abs() < 1e-12);
        compile(&good)?.ac_transfer(None)?;
        compile(&good)?.noise()?;
    }
    Ok(())
}

#[test]
fn dc_limit_is_independent_for_every_sample_and_rebuilt_model() -> Result<(), Diagnostic> {
    for sweep in [
        "V1 LIST 0 1m 1m",
        "TEMP LIST 20 30 30",
        "D pn(IS) LIST 1u 2u 2u",
        "TEMP 20 30 10 D pn(IS) LIST 1u 2u",
    ] {
        let text = deck("ITL1=2 ITL2=1", &format!(".dc {sweep}"));
        compile(&text)?.dc_nodal_voltages()?;
        let e = compile(&text)?.dc_transfer(None).unwrap_err();
        device(&text, &e);
        assert!(e.message.contains("DC sweep"), "{e:?}");
        if sweep.starts_with("TEMP") {
            device(&text, &compile(&text)?.temperature(None).unwrap_err());
        }
        let independent = text.replace("ITL1=2 ITL2=1", "ITL1=1 ITL2=2");
        device(
            &independent,
            &compile(&independent)?.dc_nodal_voltages().unwrap_err(),
        );
        let DcTransfer::Results(data) = compile(&independent)?.dc_transfer(None)? else {
            panic!()
        };
        let DcTransfer::Results(reference) =
            compile(&text.replace("ITL1=2 ITL2=1", ""))?.dc_transfer(None)?
        else {
            panic!()
        };
        assert_eq!(data.rows, reference.rows);
        if sweep.starts_with("V1") {
            let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
            for row in data.rows {
                assert!((row[1] - row[0]).abs() < 1e-15);
                assert!((1e-6_f64.mul_add((row[0] / vt).exp_m1(), row[2])).abs() < 1e-20);
            }
        }
    }
    Ok(())
}

fn trace(text: &str) -> Result<Vec<Vec<f64>>, Diagnostic> {
    let TransientRun::Results(table) = compile(text)?.transient(None)? else {
        panic!()
    };
    Ok(table.rows)
}

#[test]
fn bias_step_and_uic_failures_retain_the_original_reference() -> Result<(), Diagnostic> {
    // Extra storage ahead of Dload changes internal part positions at each step.
    let text =
        deck("ITL1=1 ITL4=2", ".tran 1u 4u").replace("Dload x", "R1 x z 1k\nC1 z 0 1n\nDload x");
    let e = trace(&text).unwrap_err();
    device(&text, &e);
    assert!(e.message.contains("bias (ITL1)"));
    let uic = text.replace("4u", "4u 0 1u UIC");
    let rows = trace(&uic)?;
    assert_eq!(rows.len(), 5);
    let step = text.replace("ITL1=1 ITL4=2", "ITL1=2 ITL4=1");
    let e = trace(&step).unwrap_err();
    device(&step, &e);
    assert!(e.message.contains("step (ITL4)"));
    let e = trace(&uic.replace("ITL4=2", "ITL4=1")).unwrap_err();
    device(&uic, &e);
    assert!(e.message.contains("initial conditions (ITL4)"));
    let good = text.replace("ITL1=1", "ITL1=2");
    assert_eq!(trace(&good)?, trace(&text.replace("ITL1=1 ITL4=2", ""))?);
    Ok(())
}

#[test]
fn step_limit_applies_at_a_source_discontinuity() -> Result<(), Diagnostic> {
    let text = deck("ITL4=1", ".tran 1n 4n").replace("DC 1m AC 1", "PULSE(0 1m 2n 0 0 4n 10n)");
    let e = trace(&text).unwrap_err();
    device(&text, &e);
    assert!(e.message.contains("edge (ITL4)"), "{e:?}");
    let rows = trace(&text.replace("ITL4=1", "ITL4=2"))?;
    for (row, expected) in rows.iter().zip([0., 0., 1e-3, 1e-3, 1e-3]) {
        assert!((row[1] - expected).abs() < 1e-15);
    }
    Ok(())
}

#[test]
fn limits_do_not_change_linear_or_zero_bias_outcomes() -> Result<(), Diagnostic> {
    for text in [
        deck("ITL1=1 ITL2=1 ITL4=1", ".dc V1 LIST 0 1m 2m\n.tran 1u 2u")
            .replace("Dload x 0 pn", "R1 x 0 1k"),
        deck("ITL1=1 ITL2=1 ITL4=1", ".dc V1 LIST 0 0\n.tran 1u 2u").replace("DC 1m", "DC 0"),
    ] {
        compile(&text)?.dc_nodal_voltages()?;
        compile(&text)?.dc_transfer(None)?;
        trace(&text)?;
    }
    Ok(())
}

#[test]
fn an_impossible_adaptive_trial_keeps_the_device_diagnostic() -> Result<(), Diagnostic> {
    let text = deck("ITL4=1", ".tran 0 4u 0 1u");
    for extra in ["", "R1 x z 1k\nC1 z 0 1n\n", "C1 x 0 1u\n"] {
        let source = text.replace("Dload x", &format!("{extra}Dload x"));
        let e = trace(&source).unwrap_err();
        device(&source, &e);
        assert!(e.message.contains("step (ITL4)"), "{e:?}");
    }
    let rows = trace(&text.replace("ITL4=1", "ITL4=2"))?;
    assert!(rows.len() > 1);
    assert!(rows.iter().all(|row| (row[1] - 1e-3).abs() < 1e-15));
    Ok(())
}

#[test]
fn rejected_newton_attempt_leaves_capacitor_charge_untouched() -> Result<(), Diagnostic> {
    // At 1 µs the first backward Euler trial would deposit 1 pC on 1 nF,
    // exceeding the 0.8 mV voltage limit. The true peak is only 0.75 mV
    // (area of the positive current triangle). The net injected charge is zero.
    let text = "Pulse\nI1 0 x PWL(0 0 1u 1u 2u -1u 3u 0)\nC1 x 0 1n\nDload x 0 pn\n.model pn D(IS=1e-18)\n.options GMIN=0 ITL4=1 VNTOL=800u\n.tran 0 128u 0 1u\n.end";
    let fixed = text.replace(".tran 0 128u 0 1u", ".tran 1u 3u");
    device(&fixed, &trace(&fixed).unwrap_err());
    let rows = trace(text)?;
    let peak = rows.iter().map(|r| r[1]).fold(0., f64::max);
    assert!((peak - 0.75e-3).abs() < 2e-6, "{peak:e}");
    assert!(rows.last().unwrap()[1].abs() < 2e-6);
    Ok(())
}

#[test]
fn one_newton_trial_does_not_limit_switch_state_changes() -> Result<(), Diagnostic> {
    // The switch starts open. Its control forces a second topology solve.
    let text = "Switch\nV1 x 0 2\nR1 x out 1k\nS1 out 0 x 0 sw OFF\n.model sw SW(VT=1 RON=1k ROFF=1G)\n.options ITL1=1 ITL2=1 ITL4=1\n.dc V1 LIST 2 4\n.tran 1u 2u\n.end";
    let out = compile(text)?
        .dc_nodal_voltages()?
        .into_iter()
        .find(|n| n.node == "out")
        .unwrap();
    assert!((out.volts - 1.).abs() < 1e-12);
    let DcTransfer::Results(data) = compile(text)?.dc_transfer(None)? else {
        panic!()
    };
    for (v, expected) in data.column("V(out)").unwrap().iter().zip([1., 2.]) {
        assert!((v - expected).abs() < 1e-12);
    }
    assert!(trace(text)?.iter().all(|row| (row[2] - 1.).abs() < 1e-12));
    Ok(())
}

#[test]
fn transistor_diagnostics_survive_transient_rebinding() -> Result<(), Diagnostic> {
    for (name, card) in [
        ("Qamp", "Qamp 0 x 0 amp\n.model amp NPN(IS=10f)"),
        ("Jgate", "Jgate 0 x 0 amp\n.model amp NJF(IS=10f)"),
        (
            "Mbody",
            "Mbody 0 0 0 x amp\n.model amp NMOS(LEVEL=1 IS=10f)",
        ),
    ] {
        let text = format!("µ\nV1 x 0 1m\n{card}\n.options ITL1=1\n.tran 1u 2u\n.end");
        let bad_step = text.replace("ITL1=1", "ITL4=1");
        for (deck, key) in [(&text, "ITL1"), (&bad_step, "ITL4")] {
            let e = trace(deck).unwrap_err();
            assert_eq!(&deck[e.bytes], name, "{}", e.message);
            assert!(e.message.contains(key), "{}", e.message);
        }
        trace(&text.replace("ITL1=1", "ITL1=2 ITL4=2"))?;
    }
    Ok(())
}
