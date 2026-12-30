//! Independent port currents, positive into the line. The two wave
//! equations remain finite at DC and integer half wavelengths.
use super::{C, Circuit, Device, Drive, Element, StampTarget, nonlinear::Stamps};
use crate::TransmissionLine;

fn propagation(angle: f64) -> C {
    // Preserve exact half-wave resonances. A rounded sin(π) must not
    // manufacture a unique solution to a singular open-ended line.
    let half = angle / std::f64::consts::PI;
    let nearest = half.round();
    if nearest.abs() < 1e12 && (half - nearest).abs() <= 2. * f64::EPSILON * half.abs() {
        return if nearest % 2. == 0. { C::ONE } else { -C::ONE };
    }
    C::from_polar(1., -angle)
}

impl<'a> Circuit<'a> {
    fn differential_capacitance(&self, index: usize, stamps: &Stamps<'_>) -> f64 {
        let d = &self.devices[index];
        match d.element {
            Element::Capacitor(c) => c,
            Element::Diode(_) => stamps.diodes[d.name].capacitance,
            _ => 0.,
        }
    }

    pub(super) fn storage_currents(
        &self,
        drive: &Drive<'_>,
        x: &[C],
        currents: &mut std::collections::BTreeMap<&'a str, C>,
        stamps: &Stamps<'_>,
    ) -> Result<std::collections::BTreeMap<&'a str, [C; 2]>, Error> {
        let mut history = std::collections::BTreeMap::new();
        if drive.diffusion.is_empty()
            && self
                .dispersion
                .as_ref()
                .is_none_or(|b| b.diffusion.is_empty())
        {
            return Ok(history);
        }
        // A capacitive branch includes the same charge correction as
        // its KCL row. The line itself always carries the point current.
        for device in &self.devices {
            let name = device.name;
            let Some(incident) = drive
                .diffusion
                .get(name)
                .or_else(|| self.dispersion.as_ref()?.diffusion.get(name))
            else {
                continue;
            };
            if let Some(past) = incident.past_integral {
                history.insert(name, past.map(C::from));
            }
            for balance in &incident.balances {
                balance.report(self, drive.s.re, x, currents, |i| {
                    self.differential_capacitance(i, stamps)
                })?;
            }
        }
        Ok(history)
    }

    pub(super) fn stamp_distributed(
        &self,
        m: &mut dyn StampTarget,
        device: &Device<'_>,
        far: [&str; 2],
        model: crate::Rlgc,
        drive: &Drive<'_>,
        stamps: &Stamps<'_>,
    ) -> Result<(), Error> {
        let Device { name, p, n, .. } = *device;
        // A scheduled edge solve can have zero slope. Its incoming waves
        // distinguish it from the ordinary zero-frequency bias problem.
        let (rows, rhs) = if let Some(incident) = drive
            .dispersion
            .get(name)
            .or_else(|| self.dispersion.as_ref()?.inputs.get(name))
        {
            incident.rows()
        } else if let Some(diff) = drive
            .diffusion
            .get(name)
            .or_else(|| self.dispersion.as_ref()?.diffusion.get(name))
        {
            for balance in &diff.balances {
                balance.stamp(self, m, drive.s.re, |i| {
                    self.differential_capacitance(i, stamps)
                })?;
            }
            (diff.rows, diff.rhs)
        } else if drive.hold_storage
            && let Some(lumped) = model.lumped()
        {
            lumped.held(drive.history(name))?
        } else if drive.s.re > 0.
            && let Some(lumped) = model.lumped()
        {
            lumped.step(drive.s.re, drive.history(name))?
        } else if drive.s.re > 0.
            || drive.waves.contains_key(name)
            || self.line_inputs.contains_key(name)
        {
            let (line, gain) = model
                .distortionless(far)
                .ok_or_else(|| Error::InvalidValue(name.into()))?;
            if !drive.waves.contains_key(name) && !self.line_inputs.contains_key(name) {
                return Err(Error::InvalidValue(format!(
                    "{name} needs distributed line history"
                )));
            }
            self.stamp_line(m, device, line, gain, drive);
            return Ok(());
        } else {
            (model.rows(drive.s.im)?, [C::ZERO; 2])
        };
        let ports = [[p, n], far.map(|node| self.nodes[node])];
        let first = self.branches[name];
        for (i, [positive, negative]) in ports.into_iter().enumerate() {
            m.add(positive, first + i, C::ONE);
            m.add(negative, first + i, -C::ONE);
        }
        for (i, row) in rows.into_iter().enumerate() {
            m.source(first + i, rhs[i]);
            for (j, [positive, negative]) in ports.into_iter().enumerate() {
                m.add(first + i, positive, row[2 * j]);
                m.add(first + i, negative, -row[2 * j]);
                m.add(first + i, first + j, row[2 * j + 1]);
            }
        }
        Ok(())
    }

    pub(super) fn stamp_line(
        &self,
        m: &mut dyn StampTarget,
        d: &Device<'_>,
        line: TransmissionLine<'_>,
        gain: f64,
        drive: &Drive<'_>,
    ) {
        let first = self.branches[d.name];
        let ports = [[d.p, d.n], line.far.map(|n| self.nodes[n])];
        let transfer = propagation(drive.s.im * line.delay);
        for (i, [p, n]) in ports.into_iter().enumerate() {
            let row = first + i;
            m.branch(p, n, row);
            m.add(row, row, (-line.impedance).into());
            if let Some(incoming) = drive
                .waves
                .get(d.name)
                .or_else(|| self.line_inputs.get(d.name))
            {
                m.source(row, (gain * incoming[i]).into());
                continue;
            }
            // V_i - Z I_i = exp(-jω TD) (V_j + Z I_j).
            let [a, b] = ports[1 - i];
            m.add(row, a, -transfer);
            m.add(row, b, transfer);
            m.add(row, first + 1 - i, -transfer * line.impedance);
        }
    }
}

use super::{BTreeMap, Error, Point};
use crate::LineHistory;

impl<'a> Circuit<'a> {
    fn line_devices(&self) -> impl Iterator<Item = (&'a str, [&'a str; 2], TransmissionLine<'a>)> {
        self.devices.iter().filter_map(|d| {
            let (line, _) = d.element.wave_line()?;
            Some((d.name, [self.labels[d.p], self.labels[d.n]], line))
        })
    }

    pub(super) fn line_history(
        &self,
        bias: Option<&Point<'_, f64>>,
        time: f64,
    ) -> Result<BTreeMap<&'a str, LineHistory>, Error> {
        self.line_devices()
            .map(|(name, near, line)| {
                if time > 0. {
                    return Err(Error::InvalidValue(format!(
                        "{name} needs a line history checkpoint"
                    )));
                }
                let initial = if let Some(point) = bias {
                    point.outgoing_waves(name, near, line)?
                } else {
                    [0.; 2]
                };
                Ok((name, LineHistory::new(line.delay, initial)?))
            })
            .collect()
    }

    pub(crate) fn launches(
        &self,
        point: &Point<'_, f64>,
        time: f64,
    ) -> Result<Vec<(&'a str, [f64; 2])>, Error> {
        self.line_devices()
            .map(|(name, near, line)| {
                if !(time + line.delay).is_finite() || time + line.delay <= time {
                    return Err(Error::InvalidValue(name.into()));
                }
                Ok((name, point.outgoing_waves(name, near, line)?))
            })
            .collect()
    }
}
