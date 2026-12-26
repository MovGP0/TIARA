//! Matched-load nominal units and frequency-dependent output compensation.
//! See the [DSG800 User Guide, pp. 2-4–2-5](https://download.rigol.com/en/Manual/RF%20Signal%20Generator/DSG800/DSG800_UserGuide_EN.pdf#page=38).

use super::{Deserialize, Segment, Serialize, matched};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    #[default]
    Dbm,
    Dbmv,
    Dbuv,
    Volts,
    Watts,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Point {
    pub frequency_hz: f64,
    pub correction_db: f64,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub unit: Unit,
    pub enabled: bool,
    pub rows: Vec<Point>,
}

impl Unit {
    /// Express the uncorrected carrier into 50 Ω in the selected unit.
    #[must_use]
    pub fn nominal(self, dbm: f64) -> f64 {
        match self {
            Self::Dbm => dbm,
            Self::Dbmv => 20.0 * (matched(dbm) * 1e3).log10(),
            Self::Dbuv => 20.0 * (matched(dbm) * 1e6).log10(),
            Self::Volts => matched(dbm),
            Self::Watts => 10.0_f64.powf((dbm - 30.0) / 10.0),
        }
    }
}

impl Settings {
    /// The displayed amplitude is independent of flatness calibration.
    #[must_use]
    pub fn nominal(&self, dbm: f64) -> f64 {
        self.unit.nominal(dbm)
    }

    /// # Errors
    /// Requires strictly increasing carrier frequencies and a nonempty
    /// list when enabled. Corrections can span the full output range.
    pub fn validate(&self) -> Result<(), String> {
        if self.rows.len() > usize::from(u16::MAX) || (self.enabled && self.rows.is_empty()) {
            return Err("Load a flatness list with 1–65535 points.".into());
        }
        let mut previous = 0.0;
        for (i, row) in self.rows.iter().enumerate() {
            if !(9e3..=1.5e9).contains(&row.frequency_hz)
                || row.frequency_hz <= previous
                || !(-130.0..=130.0).contains(&row.correction_db)
            {
                return Err(format!(
                    "Flatness point {} requires ascending frequencies in 9 kHz–1.5 GHz and a correction within ±130 dB.",
                    i + 1
                ));
            }
            previous = row.frequency_hz;
        }
        Ok(())
    }

    /// TIARA interpolates dB linearly over Hz and holds the nearest
    /// correction outside the list. Lookup uses the carrier before modulation.
    #[must_use]
    pub fn corrected(&self, frequency_hz: f64, level_dbm: f64) -> f64 {
        if !self.enabled || self.rows.is_empty() {
            return level_dbm;
        }
        let i = self
            .rows
            .partition_point(|p| p.frequency_hz <= frequency_hz);
        let left = self.rows[i.saturating_sub(1)];
        let correction = if i == 0 || i == self.rows.len() {
            left.correction_db
        } else {
            let right = self.rows[i];
            let fraction =
                (frequency_hz - left.frequency_hz) / (right.frequency_hz - left.frequency_hz);
            (right.correction_db - left.correction_db).mul_add(fraction, left.correction_db)
        };
        level_dbm + correction
    }

    pub(super) fn validate_output(
        &self,
        settings: &super::Settings,
        steps: &[Segment],
    ) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        let check = |hz: f64, nominal: f64| {
            if (-110.0..=20.0).contains(&self.corrected(hz, nominal)) {
                Ok(())
            } else {
                Err(format!(
                    "Flatness would put the RF output at {hz} Hz outside −110 to +20 dBm."
                ))
            }
        };
        if settings.sweep && !steps.is_empty() {
            return steps
                .iter()
                .try_for_each(|s| check(s.point.frequency_hz, s.point.level_dbm));
        }
        let start = settings.frequency_hz;
        check(start, settings.level_dbm)?;
        if settings.sweep {
            // A continuous ramp can reach an extremum at either end or
            // any calibration knot inside the swept frequency interval.
            let stop = settings.stop_hz;
            check(stop, settings.level_dbm)?;
            let interval = start.min(stop)..start.max(stop);
            for row in &self.rows {
                if interval.contains(&row.frequency_hz) {
                    check(row.frequency_hz, settings.level_dbm)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Point, Settings, Unit};
    use crate::{ChannelId, Generator, Manner, Port, Sequence, Settings as Carrier, Sweep};
    use tiara_circuit::spice_netlist::Netlist;
    use tiara_simulation::instrument::{CircuitId, DcCircuit, InstrumentId};

    fn source() -> Result<(Generator, DcCircuit), String> {
        let circuit = CircuitId(9);
        let id = ChannelId {
            instrument: InstrumentId {
                circuit,
                instance: 1,
            },
            channel: 1,
        };
        let mut source = Generator::new(
            circuit.connect(id, Port::Terminals([Some("in".into()), Some("0".into())]))?,
        )?;
        source.set_enabled(true, 0)?;
        let load = DcCircuit::new(
            circuit,
            Netlist {
                lines: vec!["Rload in 0 50".into()],
                ..Netlist::default()
            },
        );
        Ok((source, load))
    }

    fn voltage(device: &Generator, load: &mut DcCircuit, tick: u64) -> Result<f64, String> {
        Ok(load
            .apply(&device.drives(tick)?)?
            .terminal(device.connection().channel())
            .ok_or("Missing RF output")?
            .volts)
    }

    const fn row(frequency_hz: f64, correction_db: f64) -> Point {
        Point {
            frequency_hz,
            correction_db,
        }
    }

    fn close(value: f64, expected: f64) {
        assert!((value - expected).abs() < 1e-10, "{value} vs {expected}");
    }

    #[test]
    fn units_preserve_power_phase_and_nominal_level_on_a_matched_load() -> Result<(), String> {
        let (mut device, mut load) = source()?;
        let mut settings = Carrier::default();
        settings.level.rows = vec![row(1e6, 10.0)];
        let rms = (50.0_f64 * 1e-4).sqrt();
        for (index, (unit, nominal)) in [
            (Unit::Dbm, -10.0),
            (Unit::Dbmv, 20.0 * (rms / 1e-3).log10()),
            (Unit::Dbuv, 20.0 * (rms / 1e-6).log10()),
            (Unit::Volts, rms),
            (Unit::Watts, 1e-4),
        ]
        .into_iter()
        .enumerate()
        {
            let at = u64::try_from(index).map_err(|why| why.to_string())? * 1_000_000;
            settings.level.unit = unit;
            settings.level.enabled = false;
            device.configure(settings.clone(), at)?;
            let peak = voltage(&device, &mut load, at + 250_000)?;
            close(peak.powi(2) / 100.0, 1e-4);
            settings.level.enabled = true;
            device.configure(settings.clone(), at + 333_333)?;
            let trough = voltage(&device, &mut load, at + 750_000)?;
            close(trough, -(100.0_f64 * 1e-3).sqrt());
            close(device.settings().matched_rms_volts(), rms);
            close(
                device
                    .settings()
                    .level
                    .nominal(device.level_dbm(at + 750_000)?),
                nominal,
            );
        }
        Ok(())
    }

    #[test]
    fn corrections_follow_the_ramp_and_the_programmed_point_before_modulation() -> Result<(), String>
    {
        let (mut device, mut load) = source()?;
        let mut settings = Carrier {
            sweep: true,
            sweep_seconds: 1e-6,
            frequency_hz: 1.5e6,
            stop_hz: 2.5e6,
            level: Settings {
                enabled: true,
                rows: vec![row(1.5e6, 0.0), row(2.5e6, 20.0)],
                ..Settings::default()
            },
            ..Carrier::default()
        };
        device.configure(settings.clone(), 0)?;
        // Halfway through the ramp: 7/8 turn, −10 dBm nominal + 10 dB.
        close(
            voltage(&device, &mut load, 500_000)?,
            -(50.0_f64 * 1e-3).sqrt(),
        );
        settings.program = Some(Box::new(Sweep {
            manner: Manner::Both,
            down: false,
            triangle: false,
            sequence: Sequence::Step {
                points: 2,
                dwell_seconds: 0.02,
                stop_dbm: -20.0,
                logarithmic: false,
            },
        }));
        device.configure(settings, 0)?;
        // 2.5 MHz point, −20 dBm + 20 dB, quarter cycle into the dwell.
        let tick = 20_000_100_000;
        close(device.level_dbm(tick)?, -20.0);
        close(
            voltage(&device, &mut load, tick)?,
            (100.0_f64 * 1e-3).sqrt(),
        );
        Ok(())
    }

    #[test]
    fn interpolation_holds_endpoints_and_rejects_bad_lists_before_activation() -> Result<(), String>
    {
        let mut level = Settings {
            enabled: true,
            rows: vec![row(1e6, -10.0), row(2e6, 10.0)],
            ..Settings::default()
        };
        level.validate()?;
        for (hz, dbm) in [
            (9e3, -20.0),
            (1e6, -20.0),
            (1.25e6, -15.0),
            (2e6, 0.0),
            (1.5e9, 0.0),
        ] {
            close(level.corrected(hz, -10.0), dbm);
        }
        for rows in [
            vec![],
            vec![row(9e3, f64::INFINITY)],
            vec![row(f64::NAN, 1.0)],
            vec![row(8e3, 0.0)],
            vec![row(1.6e9, 0.0)],
            vec![row(9e3, -131.0)],
            vec![row(1e6, 0.0), row(1e6, 1.0)],
            vec![row(2e6, 0.0), row(1e6, 1.0)],
        ] {
            level.rows = rows;
            assert!(level.validate().is_err());
        }
        let (mut device, _) = source()?;
        let mut settings = Carrier {
            sweep: true,
            ..Carrier::default()
        };
        settings.level.rows = vec![row(1e6, 0.0), row(1.5e6, 31.0), row(2e6, 0.0)];
        device.configure(settings.clone(), 0)?;
        settings.level.enabled = true;
        assert!(device.configure(settings.clone(), 0).is_err());
        assert!(!device.settings().level.enabled);
        settings.program = Some(Box::new(Sweep {
            manner: Manner::Frequency,
            down: true,
            triangle: false,
            sequence: Sequence::Step {
                points: 2,
                dwell_seconds: 0.02,
                stop_dbm: -10.0,
                logarithmic: false,
            },
        }));
        settings.validate()?;
        settings.level.rows[2].correction_db = -101.0;
        assert!(settings.validate().is_err());
        Ok(())
    }
}
