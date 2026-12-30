//! Windings keep their branch rows during integration. The inductor order
//! survives capacitor expansion, but the per-solve device labels change.
use super::{Circuit, Error, Part, StepHistory, TransientHistory, bound::Mode};

impl Circuit {
    pub(super) fn bind_windings<'a>(
        &self,
        model: tiara_spice::Circuit<'a>,
        mode: Mode,
    ) -> Result<tiara_spice::Circuit<'a>, Error> {
        // Fixed-storage solves replace coils with their specified currents.
        if matches!(mode, Mode::Edge) {
            return Ok(model);
        }
        Ok(model.with_couplings(&self.couplings)?)
    }

    pub(super) fn winding_offsets<'s>(
        &self,
        parts: &[Part],
        labels: &'s [String],
        history: &TransientHistory,
        mode: Mode,
    ) -> Result<Vec<(&'s str, f64)>, Error> {
        let Mode::Step(step) = mode else {
            return Ok(Vec::new());
        };
        if self.couplings.is_empty() {
            return Ok(Vec::new());
        }
        let held: Vec<_> = self
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| matches!(part, Part::Inductor { .. }))
            .map(|(index, _)| step.held(history, index))
            .collect();
        let currents: Vec<_> = held.iter().map(|state| state.value).collect();
        let flux = self.couplings.fluxes(&currents)?;
        let names = parts
            .iter()
            .zip(labels)
            .filter(|(p, _)| matches!(p, Part::Inductor { .. }))
            .map(|(_, name)| name.as_str());
        // V = slope*(flux_new - flux_history) - V_previous (trapezoid).
        // Gear weights have already been applied to each branch current.
        Ok(names
            .zip(flux)
            .zip(held)
            .map(|((name, q), state)| {
                let previous = if matches!(step.history, StepHistory::Trapezoidal) {
                    state.conjugate
                } else {
                    0.
                };
                (name, -step.interval.recip().mul_add(q, previous))
            })
            .collect())
    }
}
