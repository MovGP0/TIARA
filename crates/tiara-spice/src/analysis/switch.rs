//! Settle each candidate topology before re-evaluating the switch controls.
use super::{C, Circuit, Drive, Element, Error, nonlinear::Stamps};
use crate::{SwitchControl, SwitchStates};
use std::collections::BTreeSet;

impl<'a> Circuit<'a> {
    fn changes(
        &self,
        x: &[C],
        accepted: &SwitchStates,
        trial: &SwitchStates,
    ) -> Result<Vec<(&'a str, bool)>, Error> {
        let mut changes = Vec::new();
        for device in &self.devices {
            let Element::Switch(sw) = device.element else {
                continue;
            };
            let control = match sw.control {
                SwitchControl::Voltage(p, n) => x[self.nodes[p]].re - x[self.nodes[n]].re,
                SwitchControl::Current(name) => x[self.branches[name]].re,
            };
            if !control.is_finite() {
                return Err(Error::NonFinite);
            }
            let next = sw.model.next(control, accepted.0[device.name]);
            if next != trial.0[device.name] {
                changes.push((device.name, next));
            }
        }
        Ok(changes)
    }

    pub(super) fn iterate(&self, drive: &Drive<'_>) -> Result<(Vec<C>, Stamps<'a>), Error> {
        let accepted = drive.switches.unwrap_or(&self.initial_switches);
        if accepted.0.is_empty() {
            return self.iterate_fixed(drive, accepted);
        }
        if let Some(crossing) = drive.crossing {
            let (x, mut stamps) = self.iterate_fixed(drive, accepted)?;
            crossing.store(
                !self.changes(&x, accepted, accepted)?.is_empty(),
                std::sync::atomic::Ordering::Relaxed,
            );
            stamps.switches.clone_from(accepted);
            return Ok((x, stamps));
        }
        let bias = Drive::default();
        let evaluation = if drive.ac { &bias } else { drive };
        let mut last = "";
        // Simultaneous updates settle independent banks in one pass. If a
        // symmetric latch cycles, retry with one change at a time in name order.
        for serial in [false, true] {
            let mut trial = accepted.clone();
            let mut seen = BTreeSet::new();
            for _ in 0..150 {
                if !seen.insert(trial.0.values().copied().collect::<Vec<_>>()) {
                    break;
                }
                let (x, stamps) = self.iterate_fixed(evaluation, &trial)?;
                let mut changes = self.changes(&x, accepted, &trial)?;
                if changes.is_empty() {
                    let (result, mut final_stamps) = if drive.ac {
                        self.iterate_fixed(drive, &trial)?
                    } else {
                        (x, stamps)
                    };
                    final_stamps.switches = trial;
                    return Ok((result, final_stamps));
                }
                if serial {
                    changes.sort_unstable();
                    changes.truncate(1);
                }
                for (name, on) in changes {
                    last = name;
                    trial.0.insert(name.into(), on);
                }
            }
        }
        Err(Error::NoConvergence(last.into()))
    }
}
