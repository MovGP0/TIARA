//! TIARA-klgf.65. Exercise Level 2 channel and charge history through edited decks.
use tiara_simulation::{
    editable_netlist::{TransientRun, compile},
    simulator::Table,
};

const OXIDE_PERMITTIVITY: f64 = 3.9 * 8.854_187_818_8e-12;

fn run(deck: &str) -> Table {
    let TransientRun::Results(table) = compile(deck)
        .and_then(|parsed| parsed.transient(None))
        .unwrap_or_else(|e| panic!("{e:?}\n{deck}"))
    else {
        panic!("missing transient results for {deck}");
    };
    table
}

fn column(table: &Table, name: &str) -> usize {
    table
        .columns
        .iter()
        .position(|c| c == name)
        .unwrap_or_else(|| panic!("missing {name} in {:?}", table.columns))
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual:e} expected {expected:e} within {tolerance:e}"
    );
}

#[test]
fn saved_gate_relaxes_through_intrinsic_capacitance_only_with_uic() {
    // Both parallel channels remain saturated. Each sees the default 100 nm
    // oxide over W * (L - 2 LD), with two thirds of it between gate and source.
    let cgs = 2. * (2. / 3.) * OXIDE_PERMITTIVITY * 100e-6 * 100e-6 / 100e-9;
    let tau = 1e3 * cgs;
    let retention = tau / (tau + 1e-9);
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        let deck = format!(
            "Saved bias\nVD d 0 {drain}\nVB bias 0 {bias}\nR1 bias g 1k\n\
             M1 d g 0 0 amp W=100u L=102u M=2 IC={drain},{gate},0\n\
             .model amp {family}(LEVEL=2 VTO={sign} KP=100u LD=1u LAMBDA=.1)\n\
             .tran 1n 8n UIC\n.end",
            drain = 3. * sign,
            bias = 1.25 * sign,
            gate = 2. * sign,
        );
        let table = run(&deck);
        let gate = column(&table, "V(g)");
        let current = column(&table, "I(VD)");
        assert_eq!(table.rows.len(), 9);
        let mut voltage = 2_f64;
        for row in &table.rows {
            close(row[gate], sign * voltage, 1e-10);
            // Level 2 shortens the conducting length by lambda * |VDS|.
            // Cgd vanishes in saturation, leaving the channel and bulk leakage.
            let remaining_length = 0.1_f64.mul_add(-3., 1.);
            let channel = 0.5 * 200e-6 * (voltage - 1.).powi(2) / remaining_length;
            let leakage = 3_f64.mul_add(1e-12, 2. * 1e-14);
            close(row[current], -sign * (channel + leakage), 1e-12);
            voltage = retention.mul_add(voltage - 1.25, 1.25);
        }
        let settled = run(&deck.replace(" UIC", ""));
        for row in &settled.rows {
            close(row[gate], sign * 1.25, 1e-10);
        }
    }
}

#[test]
fn velocity_limited_pinch_off_sets_the_meyer_gate_charge() {
    // VMAX * L / mobility = 2 V. With 1.5 V overdrive the physical
    // root of 2(1.5 - v) = v(1.5 - v/2) is v = 1 V. Above it Cgd is
    // zero. Below it, integrating 2 Cox / 3 * (1 - (2 - v)^-2) over
    // the final volt gives Cox / 3 coulombs at the fixed gate.
    let oxide = OXIDE_PERMITTIVITY * 100e-6 * 10e-6 / 10e-9;
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        let table = run(&format!(
            "Drain ramp\nVG g 0 {gate}\nVD d 0 DC {drain} PULSE({drain} 0 1n 80n 0 1u 2u)\n\
             M1 d g 0 0 amp W=100u L=10u\n\
             .model amp {family}(LEVEL=2 VTO={sign} TOX=10n UO=500 VMAX=10k)\n\
             .tran 1n 90n 0 1n\n.end",
            gate = 2.5 * sign,
            drain = 2. * sign,
        ));
        let gate = column(&table, "I(VG)");
        assert_eq!(table.rows.len(), 91);
        for row in &table.rows[..=41] {
            close(row[gate], 0., 1e-13);
        }
        let charge = table
            .rows
            .windows(2)
            .map(|w| w[1][gate] * (w[1][0] - w[0][0]))
            .sum::<f64>();
        close(charge, -sign * oxide / 3., 0.001 * oxide / 3.);
    }
}
