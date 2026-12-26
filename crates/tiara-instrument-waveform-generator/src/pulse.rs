//! DG1000Z User's Guide pp. 2-12–2-13, 5-2.
//! An edge spans 10% to 90%, so a linear transition takes 1.25 edge times.
use super::{Channel, Mode, Shape};

impl Channel {
    /// Time between the two 50% crossings of a pulse.
    #[must_use]
    pub fn width_seconds(&self) -> f64 {
        self.duty_percent / (100. * self.frequency_hz)
    }

    pub(crate) fn validate_pulse(&self) -> Result<(), &'static str> {
        if [self.rise_seconds, self.fall_seconds]
            .iter()
            .any(|edge| !(10e-9..=625_000.).contains(edge))
        {
            return Err("Each pulse edge must be at least 10 ns and within the period range");
        }
        if self.shape != Shape::Pulse {
            return Ok(());
        }
        self.validate_width(self.width_seconds())
    }

    pub(crate) fn validate_width(&self, width: f64) -> Result<(), &'static str> {
        let period = self.frequency_hz.recip();
        // Width and duty conversions can move a boundary by a few ulps.
        let tolerance = 8. * f64::EPSILON;
        let duty = width * self.frequency_hz * 100.;
        if !(0.001 * (1. - tolerance)..=99.999 * (1. + tolerance)).contains(&duty) {
            return Err("Pulse duty must be 0.001–99.999%");
        }
        if width < 16e-9 * (1. - tolerance) || width + 32e-9 >= period * (1. - tolerance) {
            return Err(
                "Use a pulse width of at least 16 ns and leave more than 32 ns below the period",
            );
        }
        if self.rise_seconds.max(self.fall_seconds) > 0.625 * width * (1. + tolerance) {
            return Err("Each pulse edge must be at most 0.625 × the pulse width");
        }
        if self.offsets(width)[9] > period * (1. + tolerance) {
            return Err(
                "Pulse transitions overlap the next cycle. Shorten the edges or decrease duty",
            );
        }
        Ok(())
    }

    /// Transition thresholds at 0, 10, 50, 90, 100% and back again.
    /// The first edge begins at zero phase. The falling edge moves so
    /// changing either slope leaves the requested 50% width unchanged.
    pub(crate) fn pulse_offsets_at(&self, start: f64) -> [f64; 10] {
        let mut width = self.width_seconds();
        if self.mode == Mode::Modulation {
            let m = &self.modulation;
            width = m
                .width_deviation_seconds
                .mul_add(m.value(self, start.max(0.)), width);
        }
        self.offsets(width)
    }

    fn offsets(&self, width: f64) -> [f64; 10] {
        let rise = self.rise_seconds;
        let fall = self.fall_seconds;
        let middle = 0.625_f64.mul_add(rise, width);
        [
            0.,
            0.125 * rise,
            0.625 * rise,
            1.125 * rise,
            1.25 * rise,
            (-0.625_f64).mul_add(fall, middle),
            (-0.5_f64).mul_add(fall, middle),
            middle,
            0.5_f64.mul_add(fall, middle),
            0.625_f64.mul_add(fall, middle),
        ]
    }

    pub(crate) fn pulse(&self, elapsed: f64, phase: f64) -> f64 {
        let t = phase / self.frequency_hz;
        let shift = self.phase_degrees / 360.;
        let cycle = elapsed.mul_add(self.frequency_hz, shift - phase).round();
        let edges = self.pulse_offsets_at((cycle - shift) / self.frequency_hz);
        if t < edges[4] {
            (t / edges[4]).mul_add(2., -1.)
        } else {
            ((edges[7] - t) * 1.6 / self.fall_seconds).clamp(-1., 1.)
        }
    }

    pub(crate) fn insert_pulse_edges(&self, times: &mut Vec<f64>, duration: f64) {
        // A modulated preview spans up to 16 cycles and phase is within ±1 turn.
        for cycle in -1..=17 {
            let origin = (f64::from(cycle) - self.phase_degrees / 360.) / self.frequency_hz;
            let shifts = self.pulse_offsets_at(origin);
            times.extend(
                shifts
                    .iter()
                    .map(|offset| origin + offset)
                    .filter(|t| *t > 0. && *t < duration),
            );
        }
        times.sort_by(f64::total_cmp);
        times.dedup();
    }
}
