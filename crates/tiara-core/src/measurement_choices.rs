//! Which measurements a curve can be asked for.
//!
//! What can be measured depends on what was measured: a curve against time can
//! be asked for its ripple, one against frequency for its margins, and one
//! against a swept level for almost nothing. The list is rebuilt from the
//! curve every time rather than kept, so it cannot go stale — and a curve of a
//! kind nobody thought of leaves it empty rather than wrong.

use crate::range_axis_units::AxisUnit;

/// What a curve against time can be asked for.
///
/// Part of Ghidra function `FUN_01304f20` at `0x01304F20`.
pub const TIME_MEASUREMENTS: [&str; 5] = [
    "Average",
    "Absolute Ripple",
    "Relative Ripple",
    "YMIN",
    "YMAX",
];

/// What a curve against a swept level can be asked for.
///
/// Part of Ghidra function `FUN_01304f20` at `0x01304F20`.
///
/// The shortest of the three, and the only one with no ripple: a curve whose
/// horizontal axis is itself a level has nothing to ripple against.
pub const LEVEL_MEASUREMENTS: [&str; 3] = ["Average", "YMIN", "YMAX"];

/// What a curve against frequency can be asked for.
///
/// Part of Ghidra function `FUN_01304f20` at `0x01304F20`.
///
/// The longest, and the only one offering the two margins or anything about
/// the horizontal axis — a frequency response is the only kind of curve where
/// where something happens is as interesting as what happens.
pub const FREQUENCY_MEASUREMENTS: [&str; 9] = [
    "Average",
    "Gain margin",
    "Phase margin",
    "Absolute Ripple",
    "Relative Ripple",
    "YMIN",
    "YMAX",
    "XMIN",
    "XMAX",
];

/// Implements part of Ghidra function `FUN_01304f20` at `0x01304F20`.
///
/// What a curve of one kind can be asked for, in the order offered.
///
/// The kinds are the same three the range labels are chosen from — see
/// [`AxisUnit`], recovered separately at `0x01306720` — and the two agree
/// about which is which: the kind that is labelled in seconds is the one that
/// offers ripple, and the kind labelled in hertz is the one that offers gain
/// and phase margins. Neither function knows about the other.
#[must_use]
pub const fn measurements_for(unit: AxisUnit) -> &'static [&'static str] {
    match unit {
        AxisUnit::Time => &TIME_MEASUREMENTS,
        AxisUnit::Level => &LEVEL_MEASUREMENTS,
        AxisUnit::Frequency => &FREQUENCY_MEASUREMENTS,
    }
}

/// What filling the list needs of the window around it.
///
/// Part of Ghidra function `FUN_01304f20` at `0x01304F20`.
pub trait MeasurementListHost {
    /// Whether the measurement column is being offered at all.
    fn measurements_offered(&mut self) -> bool;

    /// Which kind the curve in question is.
    fn curve_kind(&mut self) -> i32;

    /// Empties the list.
    fn clear(&mut self);

    /// Readies the curve for the parameter being asked about.
    fn prepare_curve(&mut self);

    /// Offers one more measurement.
    fn add(&mut self, measurement: &str);

    /// Which measurement the curve is already set to.
    fn chosen_measurement(&mut self) -> i32;

    /// Marks that one as chosen.
    fn choose(&mut self, measurement: i32);
}

/// Implements Ghidra function `FUN_01304f20` at `0x01304F20`.
///
/// Fills the measurement list for whichever curve is being looked at.
///
/// The list is emptied first and filled second, so a kind that matches none of
/// the three leaves it empty rather than leaving the last curve's choices in
/// it — which is the safe way round, because an offer that cannot be honoured
/// is worse than no offer.
///
/// What was already chosen is read back and set again at the end, after the
/// list has been rebuilt. It is read as a number rather than as a name, so
/// what survives a rebuild is the *position* in the list: a curve moving from
/// a kind with nine measurements to one with three keeps its number and lands
/// on whatever now sits there, or on nothing.
pub fn fill_measurements<Host: MeasurementListHost>(host: &mut Host) {
    if !host.measurements_offered() {
        return;
    }

    let unit = AxisUnit::from_mode(host.curve_kind());
    host.clear();
    host.prepare_curve();
    if let Some(unit) = unit {
        for measurement in measurements_for(unit) {
            host.add(measurement);
        }
    }
    let chosen = host.chosen_measurement();
    host.choose(chosen);
}

#[cfg(test)]
#[path = "measurement_choices_tests.rs"]
mod measurement_choices_tests;
