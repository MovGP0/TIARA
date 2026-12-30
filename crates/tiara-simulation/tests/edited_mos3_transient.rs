//! TIARA-klgf.66. Level 3 transient measurements through the Netlist Editor.
use tiara_simulation::{
    editable_netlist::{TransientRun, compile},
    simulator::Table,
};

const BOTH: [(&str, f64); 2] = [("NMOS", 1.), ("PMOS", -1.)];
const OXIDE: f64 = 3.9 * 8.854_187_818_8e-12;

fn run(deck: &str) -> Table {
    let TransientRun::Results(table) = compile(deck)
        .and_then(|program| program.transient(None))
        .unwrap_or_else(|err| panic!("{err:?}\n{deck}"))
    else {
        panic!("no transient results for {deck}");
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
fn stored_gate_bias_controls_mobility_and_current_through_the_drain_lead() {
    // Per finger W = 82 - 2 × 3 + 4 = 80 µm and L = 38 - 2 × 1 + 4 = 40 µm.
    // Both fingers stay saturated, so only Cgs loads the gate resistor.
    let cgs = 2. * (2. / 3.) * OXIDE * 80e-6 * 40e-6 / 25e-9;
    let tau = 1e3 * cgs;
    let retention = tau / (tau + 1e-9);
    let beta = 2. * 50e-6 * 80. / 40.;
    // Spice3f5 extends the zero-bias tangent of the body diode in reverse.
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let conductance = 2e-10 / vt + 1e-12;
    let drain_resistance = 1000_f64 / 2.;
    for (family, sign) in BOTH {
        let deck = format!(
            "Stored gate voltage
VD d 0 {supply}
VB bias 0 {bias}
RG bias g 1k
M1 d g 0 0 amp W=82u L=38u M=2 IC={supply},{gate},0
.model amp {family}(LEVEL=3 KP=50u THETA=.5 VTO={threshold} DELVT0={shift}
+ LD=1u XL=4u WD=3u XW=4u TOX=25n IS=100p RD=1k)
.tran 1n 12n UIC
.end",
            supply = sign * 5.,
            gate = sign * 3.,
            bias = sign * 1.25,
            threshold = sign * 0.75,
            shift = sign * 0.25,
        );
        let settled = deck.replace(" UIC", "");
        for (text, mut voltage) in [(deck.as_str(), 3_f64), (settled.as_str(), 1.25)] {
            let table = run(text);
            assert_eq!(table.rows.len(), 13);
            let gate = column(&table, "V(g)");
            let current = column(&table, "I(VD)");
            for row in &table.rows {
                close(row[gate], sign * voltage, 1e-10);
                let drive = voltage - 1.;
                let channel = 0.5 * beta * drive.powi(2) / 0.5_f64.mul_add(drive, 1.);
                // I = Ich + G (5 - I Rd), including the numerical shunt.
                let amps =
                    5_f64.mul_add(conductance, channel) / drain_resistance.mul_add(conductance, 1.);
                close(row[current], -sign * amps, 1e-12);
                voltage = retention.mul_add(voltage - 1.25, 1.25);
            }
        }
    }
}

fn drain_drive(family: &str, sign: f64, end: f64, rise: &str) -> String {
    // XL rescues a channel whose drawn L is smaller than twice LD.
    // With Leff = 2 µm, UO = 500 and 3 V overdrive, THETA makes
    // VMAX * Leff / mobility = 4 V. Pinch-off is 3 + 4 - 5 = 2 V.
    let start = sign * 4.;
    format!(
        "Level 3 drain drive
VG g 0 {start}
VD d 0 DC {start} PULSE({start} {} 1n {rise} 0 1u 2u)
Medge d g 0 0 amp W=11u L=1u
.model amp {family}(VTO={sign} UO=500 TOX=10n VMAX=25k THETA=1
+ LEVEL=3 LD=1u XL=3u WD=1u XW=1u)
.tran 1n 90n 0 1n
.end",
        end * sign
    )
}

#[test]
fn drain_ramp_integrates_mask_adjusted_meyer_charge_below_pinch_off() {
    let oxide = OXIDE * 10e-6 * 2e-6 / 10e-9;
    for (family, sign) in BOTH {
        let table = run(&drain_drive(family, sign, 0., "80n"));
        let gate = column(&table, "I(VG)");
        assert_eq!(table.rows.len(), 91);
        for row in &table.rows[..=41] {
            close(row[gate], 0., 1e-14);
        }
        // From 2 V down to 0 V, integrate Cgd = (2/3) Cox [1 - 4/(4 - v)²].
        // The fixed gate has no GS or GB displacement current.
        let charge = table
            .rows
            .windows(2)
            .map(|w| w[1][gate] * (w[1][0] - w[0][0]))
            .sum::<f64>();
        close(charge, -sign * oxide * (2. / 3.), 0.001 * oxide);
    }
}

#[test]
fn drain_jump_detects_activation_of_gate_drain_storage_on_the_right() {
    for (family, sign) in BOTH {
        let table = run(&drain_drive(family, sign, 2.5, "0"));
        let gate = column(&table, "I(VG)");
        assert!(table.rows.iter().all(|row| row[gate].abs() < 1e-14));

        let deck = drain_drive(family, sign, 1.5, "0");
        let Err(error) = compile(&deck).unwrap().transient(None) else {
            panic!("accepted a jump into the linear region for {family}");
        };
        assert_eq!(&deck[error.bytes], "Medge");
        assert!(error.message.contains("finite rise"), "{}", error.message);
    }
}
