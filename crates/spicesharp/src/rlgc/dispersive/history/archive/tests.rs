use super::{
    super::{History, Ports},
    PANELS,
};
use crate::Error;

// Sum the absolute residuals on individual blocks, before cancellation.
// Keep both sides of each pulse on the full timeline as the reference.
fn residual(history: &History, full: &History, time: f64) -> Result<f64, Error> {
    let mut estimate = 0.;
    for block in &history.archive.blocks {
        let start = block.first * PANELS;
        let end = start + block.count * PANELS;
        let mut exact = [0.; 2];
        full.convolve(&full.samples[start..=end], time, &mut exact)
            .ok_or(Error::NonFinite)?;
        let projected = block.evaluate(history.kernels, history.sign, time, history.delay);
        estimate += (exact[0] - projected[0])
            .abs()
            .max((exact[1] - projected[1]).abs());
    }
    Ok(estimate)
}

#[test]
fn irregular_history_matches_full_quadrature_on_both_limits() -> Result<(), Error> {
    let delay = 3.7e-9;
    for (a, b) in [
        (0., 1.3),
        (2.7, 0.),
        (0.5, 0.12),
        (0., 1200.),
        (1e-5, 1.1e-5),
    ] {
        let mut history = History::new(a, b, delay, [[0.25, 0.4], [-0.3, 0.]]);
        let mut full = history.clone();
        let mut time = 0.;
        let mut worst = 0_f64;
        let mut max_estimate = 0_f64;
        for i in 1..=2048 {
            let t = f64::from(i);
            time += 0.6_f64.mul_add(t.cos(), 1.) * delay / 12.;
            let (s, c) = (t / 8.).sin_cos();
            let point = history.prepare(time, [[s, c], [c - s, s + c]], "line")?;
            history.accept(point);
            full.samples.push(point);
            if i % 64 == 0 || i % 65 == 0 {
                let edge = history.prepare(time, [[1., -0.8], [-1., 0.1]], "line")?;
                history.accept(edge);
                // Supply the same right limit without retiring the reference.
                let last = full.samples.last_mut().ok_or(Error::NonFinite)?;
                last.right = edge.right;
                last.corner = true;
            }
            if i % 256 == 0 {
                let at = time + delay;
                let estimate = residual(&history, &full, at)?;
                max_estimate = max_estimate.max(estimate);
                for right in [false, true] {
                    let actual = history.trial(at, right).ok_or(Error::NonFinite)?.1;
                    let exact = full.trial(at, right).ok_or(Error::NonFinite)?.1;
                    for k in 0..2 {
                        let error = (actual[k] - exact[k]).abs();
                        assert!(error <= estimate + 5e-14, "{a} {b} {error} vs {estimate}");
                        worst = worst.max(error);
                    }
                }
            }
        }
        let blocks = history.archive.blocks.len();
        eprintln!(
            "rates {a} {b}, {blocks} blocks, {} samples, error {worst:e}, residual {max_estimate:e}",
            history.samples.len()
        );
        assert!(max_estimate < 1e-11 && worst < 1e-11);
        assert!(history.samples.len() < 80 && blocks < 48);
        assert!(history.archive.blocks.iter().any(|b| b.count >= 32));
    }
    Ok(())
}

// With unit reference impedance, a unit series source and load impose
// v+i = drive at the near port and v+i = 0 at the far port.
fn matched(line: &History, time: f64, drive: f64) -> Result<Ports, Error> {
    let (k, rhs) = line.trial(time, false).ok_or(Error::NonFinite)?;
    Ok(std::array::from_fn(|i| {
        let sum = if i == 0 { drive } else { 0. };
        let w = (sum - rhs[i]) / (1. + k);
        [sum - w, w]
    }))
}

#[test]
fn passive_pulse_preserves_net_energy_over_a_long_tail() -> Result<(), Error> {
    let mut projected = History::new(0.8, 0., 1., [[0.; 2]; 2]);
    let mut full = projected.clone();
    let mut work = [0.; 2];
    let mut last_power = [0.; 2];
    let dt = 0.125;
    for i in 1..=1024 {
        let time = f64::from(i) * dt;
        let drive = time.min(6. - time).clamp(0., 1.);
        for (index, line) in [&mut projected, &mut full].into_iter().enumerate() {
            let ports = matched(line, time, drive)?;
            let power = ports.iter().map(|[u, w]| u * w).sum::<f64>();
            work[index] = dt.mul_add(power.midpoint(last_power[index]), work[index]);
            last_power[index] = power;
            assert!(work[index] >= -1e-13);
            let point = line.prepare(time, ports, "line")?;
            if index == 0 {
                line.accept(point);
            } else {
                line.samples.push(point);
            }
        }
        assert!((work[0] - work[1]).abs() < 1e-11);
    }
    assert!(work[0] > 0. && work[0] < 6. / 4.);
    eprintln!("128 flights, integrated line work {work:?}");
    Ok(())
}
