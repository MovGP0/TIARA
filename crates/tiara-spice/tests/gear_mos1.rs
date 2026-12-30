//! Independent charge paths and current checks (TIARA-klgf.18.7.4).
use tiara_spice::{
    Channel, Circuit,
    Element::{Mos1, Voltage},
    Error,
    Integration::Gear,
    Mos1Capacitances, Mos1Model,
};

const BOTH: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];

fn fixture(model: &Mos1Model, gate: f64) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("D", "d", "0", Voltage(0.)),
        ("G", "g", "0", Voltage(gate)),
        ("S", "s", "0", Voltage(0.)),
        ("B", "b", "0", Voltage(0.)),
        ("M", "d", "s", Mos1("g", "b", *model)),
    ])
}

fn near(value: f64, want: f64) {
    assert!(
        (value - want).abs() < 2e-10_f64.mul_add(want.abs(), 1e-14),
        "{value:e} expected {want:e}"
    );
}

// On a uniform grid, h*dQ/dt is the sum of backward differences
// of order j divided by j. The first differences are the increments.
fn derivative(increments: &[f64], order: u8) -> f64 {
    let mut differences: Vec<_> = increments
        .iter()
        .rev()
        .take(usize::from(order))
        .copied()
        .collect();
    let mut sum = 0.;
    let mut divisor = 1.;
    while let Some(&first) = differences.first() {
        sum += first / divisor;
        differences = differences.windows(2).map(|p| p[0] - p[1]).collect();
        divisor += 1.;
    }
    sum
}

#[test]
fn meyer_loop_keeps_the_path_even_after_returning_to_the_initial_bias() -> Result<(), Error> {
    // Default W=L=100 um. At VDS=0 the oxide splits equally. At 4 V
    // both gate biases are saturated, with 2/3 on the source side only.
    let oxide = 3.9 / (1.256_637_061_27e-6 * 299_792_458_f64.powi(2)) * 1e-4 * 1e-4 / 1e-7;
    // Gate and drain levels, then endpoint-averaged GS and GD increments
    // in units of Cox. Start at (2,0). A closed bias loop does not imply
    // zero accumulated Meyer charge.
    let path = [
        (3., 0., 0.5, 0.5),
        (3., 4., 0., -1.),
        (2., 4., -2. / 3., 0.),
        (2., 0., 0., 1.),
    ];
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            vto: sign,
            tox: 1e-7,
            ..Mos1Model::default()
        };
        let c = fixture(&model, sign * 2.)?;
        for reverse in [false, true] {
            let (drain, source) = if reverse { ("S", "D") } else { ("D", "S") };
            for order in 2..=6 {
                let mut run = c.transient(Gear(order))?;
                let mut left = Vec::new();
                let mut right = Vec::new();
                for n in 1_u8..=12 {
                    let (gate_v, drain_v, gs, gd) = path[usize::from((n - 1) % 4)];
                    let bias = [("G", gate_v * sign), (drain, drain_v * sign), (source, 0.)];
                    let time = f64::from(n) * 1e-9;
                    let mut saved = run.clone();
                    assert!(run.step(time, &[("D", f64::NAN)]).is_err());
                    let p = run.step(time, &bias)?;
                    assert_eq!(p, saved.step(time, &bias)?);
                    // Subtract static conduction at the same terminal biases.
                    let dc = c.op_with(&bias)?;
                    left.push(gs);
                    right.push(gd);
                    let source_current = sign * oxide * derivative(&left, order) / 1e-9;
                    let drain_current = sign * oxide * derivative(&right, order) / 1e-9;
                    near(p.current(source)? - dc.current(source)?, source_current);
                    near(p.current(drain)? - dc.current(drain)?, drain_current);
                    near(-p.current("G")?, source_current + drain_current);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn unequal_steps_recover_bulk_and_overlap_currents_after_restart() -> Result<(), Error> {
    // Cgb = 30 nF/m * 100 um. Set MJ=0 for linear body capacitors.
    let caps = Mos1Capacitances {
        cgbo: 3e-8,
        cbs: Some(2e-12),
        cbd: Some(5e-12),
        mj: 0.,
        ..Mos1Capacitances::default()
    };
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            vto: sign,
            capacitances: caps,
            junction_shunt: 0.,
            saturation_current: 1e-24,
            ..Mos1Model::default()
        };
        let c = fixture(&model, 0.)?;
        for order in 2..=6 {
            let mut run = c.transient_with_ic(Gear(order), &[])?;
            let mut last = 0.;
            for (index, t) in [0.5, 1.1, 1.7, 2.4, 3., 3.6, 4.2, 4.8, 5.4, 6.]
                .into_iter()
                .enumerate()
            {
                if index == 3 {
                    run.restart();
                }
                let u = sign * t * t;
                let bias = [("G", -0.04 * u), ("B", -0.02 * u), ("D", 0.01 * u)];
                let p = run.step(t * 1e-9, &bias)?;
                let [drain, gate, source, body] = p.mos1_currents("M")?;
                let rate =
                    sign * if index == 0 || index == 3 {
                        last + t
                    } else {
                        2. * t
                    } / 1e-9;
                let overlap = -0.02 * 3e-12 * rate;
                let to_source = -0.02 * 2e-12 * rate;
                let to_drain = -0.03 * 5e-12 * rate;
                near(gate, overlap);
                near(source, -to_source);
                near(drain, -to_drain);
                near(body, to_source + to_drain - overlap);
                last = t;
            }
        }
    }
    Ok(())
}
