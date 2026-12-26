use crate::{Analyzer, Bin, Connection, Port, Trace};
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::{
    ac_solver::{ImpedanceNetwork, ac_sweep_at},
    instrument::{NodalCurrents, NodalPoint, PointReading},
};

fn terminals(connection: &Connection) -> Result<(&str, &str), String> {
    match connection.port() {
        Port::Terminals([Some(hi), Some(lo)]) if hi != lo => Ok((hi, lo)),
        _ => Err("Connect both tracking ports to distinct terminals".into()),
    }
}

impl Analyzer {
    /// Sweep a calibrated 50 ohm source into a passive network terminated by
    /// the configured receiver. The supplied deck remains unchanged.
    ///
    /// # Errors
    /// Refuses powered devices, invalid ports and failed AC solutions.
    pub fn tracking(&mut self, netlist: &Netlist, source: &Connection) -> Result<(), String> {
        let id = self.connection.channel();
        if !self.settings.tracking
            || id.instrument != source.channel().instrument
            || id == source.channel()
        {
            return Err("Enable tracking and bind a separate output on this analyzer".into());
        }
        let (hi, lo) = terminals(source)?;
        let (a, b) = terminals(&self.connection)?;
        let settings = self.settings;
        ImpedanceNetwork::for_active_meter(netlist, settings.start_hz)
            .map_err(|why| why.to_string())?;
        let mut deck = netlist.clone();
        let rms = (50.0 * 10.0_f64.powf((settings.tracking_dbm - 30.0) / 10.0)).sqrt();
        deck.lines.extend([
            format!("Rtg {hi} {lo} 50"),
            format!("Itg {lo} {hi} AC {}", 2.0 * rms / 50.0),
            format!("Rrx {a} {b} {}", settings.impedance_ohms),
        ]);
        let span = settings.stop_hz - settings.start_hz;
        let delta = span / 255.0;
        let grid = (0..=255)
            .map(|i| f64::from(i).mul_add(delta, settings.start_hz))
            .collect::<Vec<_>>();
        let table = ac_sweep_at(&deck, &grid).map_err(|why| why.to_string())?;
        let currents = NodalCurrents::new();
        let mut points = Vec::with_capacity(grid.len());
        for row in &table.rows {
            let point = NodalPoint::new(
                id.instrument.circuit,
                &table.columns,
                std::slice::from_ref(row),
                &currents,
            )?;
            let PointReading::AcVolts {
                frequency_hz,
                rms: (re, im),
            } = point.read(&self.connection)?
            else {
                return Err("Missing tracking receiver phasor".into());
            };
            // The AC network is linear. Scale each phasor by the incident
            // voltage ratio at this frequency. Readout offset is display only.
            let fraction = (frequency_hz - settings.start_hz) / span;
            let scale = if settings.power_sweep {
                10.0_f64.powf(fraction * settings.power_range_db / 20.0)
            } else {
                1.0
            };
            points.push((frequency_hz, re.hypot(im) * scale));
        }
        self.publish(&points, delta)
    }
}

impl Analyzer {
    /// Capture the uncorrected through sweep. Moving a lead clears live
    /// acquisition, but the same analyzer keeps its calibration.
    ///
    /// # Errors
    /// Rejects missing or incomplete sweeps without replacing a good reference.
    pub fn store_reference(&mut self) -> Result<(), String> {
        let raw = self.tracking_trace()?;
        for bin in &raw.bins {
            reference_level(bin)?;
        }
        self.reference = Some(raw.bins.clone());
        if self.normalize {
            self.clear_statistics();
        }
        Ok(())
    }

    fn tracking_trace(&self) -> Result<&Trace, String> {
        self.trace()
            .filter(|_| self.settings.tracking)
            .ok_or_else(|| "Acquire a tracking sweep first".into())
    }

    #[must_use]
    pub const fn has_reference(&self) -> bool {
        self.reference.is_some()
    }

    #[must_use]
    pub const fn normalizing(&self) -> bool {
        self.normalize
    }

    /// # Errors
    /// Enabling normalization requires a compatible stored through sweep.
    pub fn normalize(&mut self, enable: bool) -> Result<(), String> {
        if enable {
            self.normalized_trace()?;
        }
        if self.normalize != enable {
            self.clear_statistics();
        }
        self.normalize = enable;
        Ok(())
    }

    /// Return relative dB values without modifying the absolute trace, hold
    /// history or video filter. Recheck the grid after every acquisition.
    ///
    /// # Errors
    /// Requires one finite reference level at each measured frequency.
    pub fn normalized_trace(&self) -> Result<Trace, String> {
        self.normalize_trace(self.tracking_trace()?)
    }

    pub(super) fn normalize_trace(&self, trace: &Trace) -> Result<Trace, String> {
        let reference = self
            .reference
            .as_ref()
            .ok_or("Store a tracking reference first")?;
        if trace.bins.len() != reference.len() {
            return Err("Tracking reference grid has a different length".into());
        }
        let mut bins = Vec::with_capacity(reference.len());
        for (bin, through) in trace.bins.iter().zip(reference) {
            if bin.frequency_hz.total_cmp(&through.frequency_hz).is_ne() {
                return Err(format!(
                    "Tracking reference grid differs at {} Hz",
                    bin.frequency_hz
                ));
            }
            let level = reference_level(through)?;
            bins.push(Bin {
                frequency_hz: bin.frequency_hz,
                dbm: bin.dbm.map(|dbm| dbm - level),
            });
        }
        Trace::from_bins(bins, trace.resolution_hz, self.settings.markers_hz)
    }
}

fn reference_level(bin: &Bin) -> Result<f64, String> {
    bin.dbm.filter(|v| v.is_finite()).ok_or_else(|| {
        format!(
            "Missing tracking reference level at {} Hz",
            bin.frequency_hz
        )
    })
}
