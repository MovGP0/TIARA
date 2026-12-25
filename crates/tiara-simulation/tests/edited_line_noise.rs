//! Verify the noise spectra of matched lines against the available
//! source, cable and load noise powers. TIARA-klgf.31.7.11.
use tiara_simulation::editable_netlist::{Diagnostic, compile};

fn check(got: Option<f64>, want: f64) {
    assert!(
        got.is_some_and(|v| (v - want).abs() <= 2e-11 * want.abs()),
        "{got:?} expected {want:e}"
    );
}

#[test]
fn matched_cable_noise_uses_the_effective_length_and_each_physical_temperature()
-> Result<(), Diagnostic> {
    // The line and source resistance are at 7 C, the load is at 77 C.
    // Forward power transmission is exp(-2*loss). The cable replaces
    // the lost source noise at its own temperature.
    const KZ: f64 = 1.380_649e-23 * 50.;
    let ambient = KZ * 280.15;
    let load = KZ * 350.15;
    let output = (ambient + load).sqrt();
    for length in [1e-9, 1., 10., 20., 500.] {
        for (instance, declaration, ref_node) in [
            (
                "O1 a 0 b ref copper".to_owned(),
                format!("LTRA(R=5 L=250n G=2m C=100p LEN={length})"),
                "ref",
            ),
            (
                format!("Y1 a 0 b 0 copper LEN={length}"),
                "TXL(R=5 L=250n G=2m C=100p LENGTH=3)".to_owned(),
                "0",
            ),
        ] {
            let deck = format!(
                "Noise\nVin in 0 0\nRs in a 50\nVoff ref 0 3\n{instance}\nRL b {ref_node} 50 TEMP=77\n.model Copper {declaration}\n.options TEMP=7\n.noise V(b,{ref_node}) Vin LIN 3 1Meg 101Meg\n.end"
            );
            let run = compile(&deck)?.noise()?;
            assert_eq!(run.rows.len(), 3);
            assert_eq!(run.columns.len(), 8);
            let name = &instance[..2];
            let column = |dev: &str| {
                run.columns
                    .iter()
                    .position(|label| label == &format!("{dev} thermal [V/√Hz]"))
                    .unwrap_or_else(|| panic!("{dev} missing"))
            };
            let attenuation = -0.1_f64 * length;
            let gain = attenuation.exp() * 0.5;
            for (row, f) in run.rows.iter().zip([1e6_f64, 51e6, 101e6]) {
                check(row[0], f);
                check(row[1], output);
                check(row[2], output / gain);
                check(row[3], output * (f - 1e6).sqrt());
                check(row[4], gain);
                check(row[column("Rs")], ambient.sqrt() * attenuation.exp());
                check(
                    row[column(name)],
                    (-ambient * (2. * attenuation).exp_m1()).sqrt(),
                );
                check(row[column("RL")], load.sqrt());
            }
        }
    }
    Ok(())
}
