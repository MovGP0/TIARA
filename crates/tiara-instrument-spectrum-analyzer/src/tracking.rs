use crate::{Analyzer, Connection, Port};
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
            points.push((frequency_hz, re.hypot(im)));
        }
        self.publish(&points, delta)
    }
}
