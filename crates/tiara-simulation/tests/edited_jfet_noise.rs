use tiara_simulation::editable_netlist::{Diagnostic, compile};
const K4: f64 = 4. * 1.380_649e-23 * 300.15;

#[test]
fn common_source_thermal_budget_matches_loaded_channel_on_both_polarities() -> Result<(), Diagnostic>
{
    for (family, rail, gate) in [("NJF", 5, -1), ("PJF", -5, 1)] {
        let text = format!(
            "Amplifier\nVdd rail 0 {rail}\nVg g 0 {gate}\nRload rail out 10k\nJ1 out g 0 device\n.model device {family}(BETA=100u VTO=-2 CGD=1p)\n.noise V(out) Vg DEC 1 1 100Meg\n.end"
        );
        let p = compile(&text)?.noise()?;
        assert_eq!(
            &p.columns[5..],
            [
                "Rload thermal [V/√Hz]",
                "J1 channel [V/√Hz]",
                "J1 gate-source [V/√Hz]",
                "J1 gate-drain [V/√Hz]"
            ]
        );
        // Both sources are AC shorts. The output sees Rload, the GD
        // shunt and CGD. The grounded GS shot current has no path to out.
        // (5 - Vd)/10k = 100 µA + Is + Gmin*(Vd+1).
        // CGD is its zero-bias value. The gate is reverse-biased by Vd+1.
        let drain_bias = (4e-4_f64 - 1e-14 - 1e-12) / (1e-4 + 1e-12);
        let cgd = 1e-12 / (2. + drain_bias).sqrt();
        for r in p.rows {
            let omega = std::f64::consts::TAU * r[0].unwrap();
            let load = (1e-4_f64 + 1e-12).hypot(omega * cgd);
            let channel = K4 * 2e-4 * (2. / 3.);
            let shot = 2. * 1.602_176_634e-19 * 1e-14;
            let power = K4.mul_add(1e-4, channel + shot);
            assert!((r[1].unwrap() * load / power.sqrt() - 1.).abs() < 1e-10);
            assert!((r[6].unwrap() * load / channel.sqrt() - 1.).abs() < 1e-10);
            assert_eq!(r[7].unwrap().to_bits(), 0_f64.to_bits());
            assert!((r[8].unwrap() * load / shot.sqrt() - 1.).abs() < 1e-10);
        }
    }
    Ok(())
}

#[test]
fn nonphysical_local_conductivity_is_a_located_diagnostic() {
    let text = "Invalid model\nV1 x 0 0\nJbad x 0 0 part\n.model part NJF(B=5 PB=.01)\n.noise V(x) V1 LIN 1 1 1\n.end";
    let error = compile(text).and_then(|p| p.noise()).unwrap_err();
    assert_eq!(&text[error.bytes], "Jbad");
    assert!(error.message.contains("conductivity"));
}

#[test]
fn jfet_flicker_uses_channel_current_even_when_gate_leakage_is_large() -> Result<(), Diagnostic> {
    for (family, rail, gate) in [("NJF", 5, -1), ("PJF", -5, 1)] {
        for pins in ["out g 0", "0 g out"] {
            let text = format!(
                "Channel\nVdd rail 0 {rail}\nVg g 0 {gate}\nRload rail out 10k\nJ1 {pins} amp\n.model amp {family}(BETA=100u IS=1u KF=1e-15 AF=1.5)\n.noise V(out) Vg DEC 1 1 100\n.end"
            );
            let run = compile(&text)?.noise()?;
            assert_eq!(run.columns[7], "J1 flicker [V/√Hz]");
            for row in run.rows {
                // Channel current = 100 µA. The 1 µA coming through the gate
                // also crosses the load but does not belong to the channel.
                let hz = row[0].unwrap();
                let power = (row[7].unwrap() * (1e-4 + 1e-12)).powi(2);
                assert!((power * hz / 1e-21 - 1.).abs() < 1e-10);
            }
        }
    }
    Ok(())
}

#[test]
fn jfet_flicker_model_validates_values_and_turns_off_without_transport() -> Result<(), Diagnostic> {
    let deck = |fields: &str| {
        format!(
            "Off\nV1 x 0 -3\nR1 out 0 1k\nJ1 out x 0 m\n.model m NJF({fields})\n.noise V(out) V1 lin 1 1 1\n.end"
        )
    };
    for (fields, token) in [("AF=0", "0"), ("KF=-1p", "-1p"), ("KF=1p kf=2p", "kf")] {
        let text = deck(fields);
        let error = compile(&text).unwrap_err();
        assert_eq!(&text[error.bytes], token);
    }
    let off = compile(&deck("KF=1e-12"))?.noise()?;
    assert_eq!(off.columns[7], "J1 flicker [V/√Hz]");
    assert_eq!(off.rows[0][7], Some(0.));
    Ok(())
}
