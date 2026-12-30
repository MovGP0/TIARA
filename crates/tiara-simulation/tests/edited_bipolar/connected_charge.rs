//! Edited decks must keep the original storage identities when the
//! companion builder expands capacitors and renumbers the voltage sources.
use super::{close, compile, forward_charge, run};
use tiara_simulation::editable_netlist::Diagnostic;

const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
const SHUNT: f64 = 300e-15;
const DT: f64 = 1e-12;

fn transport(v: f64) -> f64 {
    1e-16 * (v / VT).exp_m1()
}

fn bridge_change(old: f64, new: f64, diode: bool) -> f64 {
    let linear = 200e-15 * (new - old);
    if !diode {
        return linear;
    }
    // At V > VJ/2 the depletion capacitance is linear in V. Integrate
    // exactly at the midpoint and add the change in carrier charge.
    assert!(old > 0.5 && new > 0.5);
    let depletion = 100e-15 * 2_f64.sqrt() * (0.5 + old.midpoint(new));
    1e-9_f64.mul_add(
        transport(new) - transport(old),
        depletion.mul_add(new - old, linear),
    )
}

fn check_triangle(deck: &str, sign: f64, diode: bool) {
    let table = run(deck);
    let column = |name| {
        table
            .column(name)
            .unwrap_or_else(|| panic!("missing {name} in {:?}", table.columns))
            .into_iter()
            .map(|v| sign * v)
            .collect::<Vec<_>>()
    };
    let base = column("V(b)");
    let tap = column("V(x)");
    let feed = column("I(Vbias)");
    let load = column("I(Vload)");
    let bridge = |i: usize| base[i] - tap[i];
    let stored = |i: usize, rail| forward_charge(base[i], rail, 2.);
    close(table.rows[2][0], 2. * DT, 1e-25);
    close(column("V(c)")[2], 2., 1e-12);

    // Neither resistor can supply an impulse. The charge lost by the
    // transistor enters the bridge, with equal charge arriving at Cx.
    let transfer = bridge_change(bridge(1), bridge(2), diode);
    assert!(transfer > 1e-16, "{deck}");
    close(stored(1, 1.) - stored(2, 2.), transfer, 1e-25);
    close(SHUNT * (tap[2] - tap[1]), transfer, 1e-25);
    close(feed[2], (base[2] - 0.6) / 1000., 1e-13);
    close(load[2], (tap[2] - 0.05) / 2000., 1e-13);

    // Independent backward Euler balances at both free nodes. The
    // displacement currents must start at the redistributed charges.
    close(table.rows[3][0], 3. * DT, 1e-25);
    let conduction = if diode { transport(bridge(3)) } else { 0. };
    let crossing = conduction + bridge_change(bridge(2), bridge(3), diode) / DT;
    let base_dc = transport(base[3]) / 100. + transport(base[3] - 2.);
    close(
        -feed[3],
        base_dc + (stored(3, 2.) - stored(2, 2.)) / DT + crossing,
        1e-10,
    );
    close(crossing, load[3] + SHUNT * (tap[3] - tap[2]) / DT, 1e-10);
}

#[test]
fn connected_storage_survives_card_expansion_in_both_polarities() {
    for (family, sign, pins) in [("NPN", 1., "b x"), ("PNP", -1., "x b")] {
        for capacitors in [
            "Cbridge b x 200f\nCx 0 x 300f",
            "Cx x 0 300f\nCbridge x b 200f",
        ] {
            for diode in [false, true] {
                let extra = if diode {
                    format!("D1 {pins} clip\n.model clip D(IS=1e-16 CJO=100f VJ=1 M=.5 TT=1n)\n")
                } else {
                    String::new()
                };
                let deck = format!(
                    "Bridge charge
Vbias in 0 {}
Rb in b 1k
{capacitors}
{extra}Vload load 0 {}
Rx x load 2k
Vc c 0 DC {sign} PULSE({sign} {} 2p 0 0 10n 20n)
Q1 c b 0 amp
.model amp {family}(IS=1e-16 BF=100 BR=1 TF=1n XTF=2 VTF=1)
.options GMIN=0
.tran 1p 4p
.end",
                    0.6 * sign,
                    0.05 * sign,
                    2. * sign
                );
                check_triangle(&deck, sign, diode);
            }
        }
    }
}

#[test]
fn fixed_far_endpoint_rejects_the_impulse_from_a_collector_step() -> Result<(), Diagnostic> {
    let deck = "Clamped bridge
Vbias in 0 .6
Rb in b 1k
Cbridge x b 200f
Vclamp x 0 .05
Vc c 0 DC 1 PULSE(1 2 2p 0 0 10n 20n)
Q1 c b 0 amp
.model amp NPN(IS=1e-16 TF=1n XTF=2 VTF=1)
.tran 1p 4p
.end";
    // With no collector coupling the same topology admits a finite edge.
    let control = run(&deck.replace("XTF=2", "XTF=0"));
    close(control.rows[2][0], 2. * DT, 1e-25);
    let Err(problem) = compile(deck)?.transient(None) else {
        panic!("an impulse from Vclamp cannot be reported as a finite current");
    };
    let detail = problem.message.to_ascii_lowercase();
    assert!(
        detail.contains("charge") || detail.contains("impulse"),
        "{problem:?}"
    );
    Ok(())
}

#[test]
fn simultaneous_ramp_supplies_a_finite_displacement_current() {
    // The marker forces a right-limit reading at the start of the ramp.
    // An unrelated capacitor shifts temporary labels during the rebuild.
    let deck = "Right slope
Vbias in 0 .6
Rb in b 1k
Raux aux 0 1k
Caux aux 0 7p
Cbridge x b 200f
Vclamp x 0 DC .1 PWL(0 .1 2p .1 1.002n .3)
Vc c 0 1
Vmarker marker 0 DC 0 PULSE(0 1 2p 0 0 10n 20n)
Q1 c b 0 amp
.model amp NPN(IS=1e-16 TF=1n XTF=2 VTF=1)
.tran 1p 4p
.end";
    let table = run(deck);
    let base = table.column("V(b)").unwrap()[2];
    let h = 1e-6;
    let cb = (forward_charge(base + h, 1., 2.) - forward_charge(base - h, 1., 2.)) / (2. * h);
    let expected = -2e8 * cb * 200e-15 / (cb + 200e-15);
    close(table.column("I(Vclamp)").unwrap()[2], expected, 1e-12);
}
