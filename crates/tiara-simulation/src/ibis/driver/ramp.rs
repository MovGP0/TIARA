//! IBIS 4.0 `[Ramp]` specifies the loaded slew. Fit one
//! first-order switching weight per direction to the fixture's middle
//! 60% swing. The fixture contains `C_comp` and excludes the package.
use crate::ibis::{current, invalid};
use std::io;
use tiara_formats::ibis::{Driver, IvTable};

#[derive(Clone, Copy)]
struct Point {
    voltage: f64,
    before: f64,
    after: f64,
}

fn fixture(tx: &Driver<'_>, rise: bool) -> io::Result<Vec<Point>> {
    let low = tx.pulldown_reference;
    let high = tx.pullup_reference;
    let load = if rise { low } else { high };
    let mut knots = vec![low, high];
    for kind in IvTable::ALL {
        let table = tx.table(kind);
        if let (Some(first), Some(last)) = (table.first(), table.last())
            && (first.die_voltage > low || last.die_voltage < high)
        {
            return Err(invalid(
                "IBIS drive and clamp tables must cover the output rails.",
            ));
        }
        knots.extend(
            table
                .iter()
                .map(|p| p.die_voltage)
                .filter(|v| *v > low && *v < high),
        );
    }
    knots.sort_by(f64::total_cmp);
    knots.dedup_by(|a, b| super::super::coincident(*a, *b));
    let mut points = Vec::new();
    for voltage in knots {
        let common = current(tx.ground(), voltage)?
            + current(tx.power(), voltage)?
            + (voltage - load) / tx.load_ohms;
        let down = common + current(tx.table(IvTable::Pulldown), voltage)?;
        let up = common + current(tx.table(IvTable::Pullup), voltage)?;
        let (before, after) = if rise { (down, up) } else { (up, down) };
        points.push(Point {
            voltage,
            before,
            after,
        });
    }
    if points.len() < 2
        || points
            .iter()
            .any(|p| !p.before.is_finite() || !p.after.is_finite())
        || points
            .windows(2)
            .any(|p| p[1].before <= p[0].before || p[1].after <= p[0].after)
    {
        return Err(invalid("Cannot resolve a monotone loaded IBIS ramp."));
    }
    Ok(points)
}

// A backward Euler companion adds a nonnegative conductance. The loaded
// current is affine between merged knots, so each step needs one lookup.
fn root(points: &[Point], weight: f64, conductance: f64, previous: f64) -> io::Result<f64> {
    let balance = |p: &Point| {
        let current = weight.mul_add(p.after - p.before, p.before);
        conductance.mul_add(p.voltage - previous, current)
    };
    let i = points.partition_point(|p| balance(p) < 0.0);
    if i == 0 && balance(&points[0]) == 0.0 {
        return Ok(points[0].voltage);
    }
    if i == 0 || i >= points.len() {
        return Err(invalid(
            "Loaded IBIS ramp has no operating point within the rails.",
        ));
    }
    let lo = &points[i - 1];
    let hi = &points[i];
    let a = balance(lo);
    let b = balance(hi);
    let value = (-a / (b - a)).mul_add(hi.voltage - lo.voltage, lo.voltage);
    if !value.is_finite() {
        return Err(invalid("Non-finite loaded IBIS ramp voltage."));
    }
    Ok(value)
}

fn normalized_time(points: &[Point], voltage: f64) -> io::Result<f64> {
    let i = points
        .partition_point(|p| p.voltage < voltage)
        .clamp(1, points.len() - 1);
    let lo = &points[i - 1];
    let hi = &points[i];
    let fraction = (voltage - lo.voltage) / (hi.voltage - lo.voltage);
    let before = fraction.mul_add(hi.before - lo.before, lo.before);
    let after = fraction.mul_add(hi.after - lo.after, lo.after);
    let weight = before / (before - after);
    if !(0.0..1.0).contains(&weight) {
        return Err(invalid("IBIS ramp has no switching weight."));
    }
    Ok(-(-weight).ln_1p())
}

struct Edge<'a> {
    points: &'a [Point],
    start: f64,
    swing: f64,
    seconds: f64,
    capacitance: f64,
}

impl Edge<'_> {
    // Bound calibration work even for inconsistent or ill-conditioned data.
    // Once the middle 60% has taken the entire target interval, a later
    // crossing cannot change the comparison.
    fn slower_than_target(&self, tau: f64) -> io::Result<bool> {
        const STEPS: u32 = 1024;
        let h = self.seconds / f64::from(STEPS);
        let g = self.capacitance / h;
        let mut voltage = self.start;
        let mut first = None;
        for step in 1..=STEPS * 12 {
            let time = f64::from(step) * h;
            let weight = if tau == 0.0 {
                1.0
            } else {
                -(-time / tau).exp_m1()
            };
            let next = root(self.points, weight, g, voltage)?;
            let previous = (voltage - self.start) / self.swing;
            let fraction = (next - self.start) / self.swing;
            let crossing = |level: f64| time - h * (fraction - level) / (fraction - previous);
            if first.is_none() && fraction >= 0.2 {
                first = Some(crossing(0.2));
            }
            if let Some(t20) = first {
                if fraction >= 0.8 {
                    return Ok(crossing(0.8) - t20 > self.seconds);
                }
                if time - t20 > self.seconds {
                    return Ok(true);
                }
            }
            voltage = next;
        }
        Err(invalid("Cannot resolve the IBIS 20–80 percent transition."))
    }
}

pub(super) fn time_constant(tx: &Driver<'_>, rise: bool) -> io::Result<f64> {
    let points = fixture(tx, rise)?;
    let start = root(&points, 0.0, 0.0, 0.0)?;
    let end = root(&points, 1.0, 0.0, 0.0)?;
    let swing = end - start;
    let (dv, dt) = if rise {
        (tx.rise_volts, tx.rise_seconds)
    } else {
        (tx.fall_volts, tx.fall_seconds)
    };
    // Use the stated slope with the actual I-V endpoints of this load.
    let seconds = 0.6 * swing.abs() / dv * dt;
    if !seconds.is_finite() || seconds <= 0.0 || (swing > 0.0) != rise {
        return Err(invalid(
            "The IBIS drive data has no valid loaded voltage swing.",
        ));
    }
    let lower = normalized_time(&points, 0.2_f64.mul_add(swing, start))?;
    let upper = normalized_time(&points, 0.8_f64.mul_add(swing, start))?;
    let mut slow = seconds / (upper - lower);
    if !slow.is_finite() || slow <= 0.0 {
        return Err(invalid("Unrepresentable IBIS switching rate."));
    }
    if tx.die_capacitance == 0.0 {
        return Ok(slow);
    }
    let edge = Edge {
        points: &points,
        start,
        swing,
        seconds,
        capacitance: tx.die_capacitance,
    };
    if edge.slower_than_target(0.0)? {
        return Err(invalid(
            "IBIS C_comp and the specified load cannot reach the requested ramp rate.",
        ));
    }
    let mut fast = 0.0;
    slow *= 2.0;
    if !edge.slower_than_target(slow)? {
        return Err(invalid("Cannot bracket the IBIS switching rate."));
    }
    for _ in 0..24 {
        let mid = f64::midpoint(fast, slow);
        if edge.slower_than_target(mid)? {
            slow = mid;
        } else {
            fast = mid;
        }
    }
    Ok(f64::midpoint(fast, slow))
}
