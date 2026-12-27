//! IBIS device models and input loading. Pin inductance is a short and both
//! capacitances are open at DC. The clamp tables were translated to absolute
//! die voltages by the IBIS mapper.
mod subcircuit;
pub use subcircuit::receiver_deck;
mod driver;
pub use driver::driver_deck;
mod terminator;
pub use terminator::{
    TerminatorBias, terminator_at_die_voltage, terminator_at_pin_voltage, terminator_deck,
};

use std::io;
use tiara_formats::ibis::{Receiver, Sample};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bias {
    pub pin_voltage: f64,
    pub die_voltage: f64,
    /// Currents are positive from the signal pin into the device.
    pub ground_current: f64,
    pub power_current: f64,
}

impl Bias {
    #[must_use]
    pub fn pin_current(self) -> f64 {
        self.ground_current + self.power_current
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

// Roundoff in a rail shift or series drop can move a measured endpoint
// a few representable values. Snap only at the scale of that operation.
fn coincident(a: f64, b: f64) -> bool {
    (a - b).abs() <= 4.0 * f64::EPSILON * a.abs().max(b.abs())
}

fn current(table: &[Sample], die: f64) -> io::Result<f64> {
    if table.is_empty() {
        return Ok(0.0);
    }
    if let Some(p) = table.first().filter(|p| coincident(die, p.die_voltage)) {
        return Ok(p.current);
    }
    if let Some(p) = table.last().filter(|p| coincident(die, p.die_voltage)) {
        return Ok(p.current);
    }
    let i = table.partition_point(|p| p.die_voltage < die);
    let Some(end) = table.get(i) else {
        return Err(invalid("Above measured IBIS clamp range."));
    };
    if end.die_voltage <= die {
        return Ok(end.current);
    }
    let start = i
        .checked_sub(1)
        .and_then(|j| table.get(j))
        .ok_or_else(|| invalid("Below measured IBIS clamp range."))?;
    let t = (die - start.die_voltage) / (end.die_voltage - start.die_voltage);
    Ok(t.mul_add(end.current - start.current, start.current))
}

/// # Errors
/// Requires a finite voltage in the common measured range of the clamps.
pub fn at_die_voltage(rx: &Receiver<'_>, die_voltage: f64) -> io::Result<Bias> {
    if !die_voltage.is_finite() {
        return Err(invalid("Invalid IBIS die voltage."));
    }
    let ground_current = current(rx.ground(), die_voltage)?;
    let power_current = current(rx.power(), die_voltage)?;
    let total = ground_current + power_current;
    let pin_voltage = rx.parasitics().resistance.mul_add(total, die_voltage);
    if !pin_voltage.is_finite() || !total.is_finite() {
        return Err(invalid("Non-finite IBIS bias."));
    }
    Ok(Bias {
        pin_voltage,
        die_voltage,
        ground_current,
        power_current,
    })
}

fn knots(ground: &[Sample], power: &[Sample]) -> Vec<f64> {
    let mut lo = f64::NEG_INFINITY;
    let mut hi = f64::INFINITY;
    for table in [ground, power] {
        if let (Some(a), Some(b)) = (table.first(), table.last()) {
            lo = lo.max(a.die_voltage);
            hi = hi.min(b.die_voltage);
        }
    }
    let mut points: Vec<_> = ground
        .iter()
        .chain(power)
        .map(|p| p.die_voltage)
        .filter(|&v| lo <= v && v <= hi)
        .collect();
    points.sort_by(f64::total_cmp);
    // Independent rail translations can round the same knee differently.
    points.dedup_by(|a, b| coincident(*a, *b));
    points
}

/// Solve Vpin = Vdie + Rpin * (Ignd + Ipower).
///
/// Within every interval of
/// the merged clamp grids the right hand side is affine. Search all such
/// intervals, including falling ones, and count shared endpoints only once.
///
/// # Errors
/// Returns an error if no unique operating point exists in the measured domain.
pub fn at_pin_voltage(rx: &Receiver<'_>, pin_voltage: f64) -> io::Result<Bias> {
    if !pin_voltage.is_finite() {
        return Err(invalid("Invalid IBIS pin voltage."));
    }
    if rx.parasitics().resistance == 0.0 {
        return at_die_voltage(rx, pin_voltage);
    }
    let die = solve_die(rx.ground(), rx.power(), pin_voltage, |die| {
        Ok(at_die_voltage(rx, die)?.pin_voltage)
    })?;
    at_die_voltage(rx, die)
}

fn solve_die(
    ground: &[Sample],
    power: &[Sample],
    pin_voltage: f64,
    voltage_at_pin: impl Fn(f64) -> io::Result<f64>,
) -> io::Result<f64> {
    let mut previous: Option<(f64, f64)> = None;
    let mut found = None;
    for die in knots(ground, power) {
        let pin = voltage_at_pin(die)?;
        let candidate = if coincident(pin, pin_voltage) {
            Some(die)
        } else if let Some((last_die, last_pin)) = previous
            && !coincident(last_pin, pin_voltage)
            && pin_voltage > last_pin.min(pin)
            && pin_voltage < last_pin.max(pin)
        {
            let span = pin - last_pin;
            if !span.is_finite() {
                return Err(invalid("IBIS voltage interval overflow."));
            }
            let t = (pin_voltage - last_pin) / span;
            Some(t.mul_add(die - last_die, last_die))
        } else {
            None
        };
        if let Some(point) = candidate
            && found.replace(point).is_some()
        {
            return Err(invalid(
                "Multiple IBIS operating points at this pin voltage.",
            ));
        }
        previous = Some((die, pin));
    }
    found.ok_or_else(|| invalid("No IBIS operating point in the measured clamp range."))
}

#[cfg(test)]
mod tests;
