//! Active tests run on the isolated meter network, never on a live time step.

use super::{Connection, Meter, Mode, Port, Reading, Settings};
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use tiara_simulation::{
    ac_solver::PortImpedance,
    instrument::{ChannelId, ImpedanceMethod, ImpedanceTest},
};

/// Simulated small-signal measurement, independent of generator settings.
const CAP_HZ: f64 = 1000.0;

impl Meter {
    /// Apply a solved diode-test voltage only to the fixture that requested it.
    ///
    /// # Errors
    /// Refuses other functions, invalid drops and foreign meter channels.
    pub fn observe_diode(
        &mut self,
        at_ps: u64,
        drops: &BTreeMap<ChannelId, Option<f64>>,
    ) -> Result<(), String> {
        if self.settings.mode != Mode::Diode {
            return Err("Choose diode test before applying a forward voltage".into());
        }
        if self.next_trigger().is_some_and(|next| at_ps >= next) {
            self.latest = match *drops
                .get(&self.connection.channel())
                .ok_or("Missing diode test")?
            {
                None => Reading::Open,
                Some(value) if value.is_finite() && value >= 0.0 => Reading::Value {
                    value,
                    unit: super::Unit::Volts,
                },
                _ => return Err("Invalid forward voltage".into()),
            };
            self.completed_reading();
            self.schedule_next(at_ps, at_ps);
        }
        Ok(())
    }

    /// Bind one force and one unloaded differential sense channel.
    ///
    /// # Errors
    /// Refuses missing leads, reused or foreign channels and two-wire modes.
    pub fn kelvin(
        force: Connection,
        sense: Connection,
        settings: Settings,
    ) -> Result<Self, String> {
        if settings.mode != Mode::Kelvin
            || force.channel().instrument != sense.channel().instrument
            || force.channel() == sense.channel()
        {
            return Err("Use two distinct channels on one four-wire meter".into());
        }
        for connection in [&force, &sense] {
            if !matches!(connection.port(), Port::Terminals([Some(_), Some(_)])) {
                return Err("Connect both force leads and both sense leads".into());
            }
        }
        Self::with_leads(force, Some(sense), settings)
    }

    /// # Errors
    /// Only passive tests can excite an isolated, unpowered network.
    pub fn request(&self) -> Result<ImpedanceTest, String> {
        let (method, frequency_hz) = match self.settings.mode {
            Mode::Resistance | Mode::Continuity => (ImpedanceMethod::TwoWire, None),
            Mode::Kelvin => (
                ImpedanceMethod::Kelvin {
                    sense: self.sense.clone().ok_or("Missing Kelvin sense leads")?,
                },
                None,
            ),
            Mode::Capacitance => (ImpedanceMethod::Capacitance, Some(CAP_HZ)),
            _ => return Err("Select a passive measurement before testing a network".into()),
        };
        Ok(ImpedanceTest {
            connection: self.connection.clone(),
            method,
            frequency_hz,
        })
    }

    /// # Errors
    /// Like measurement, but only when the isolated bridge clock reaches
    /// this meter's trigger time.
    pub fn observe_test(
        &mut self,
        at_ps: u64,
        results: &BTreeMap<ChannelId, PortImpedance>,
    ) -> Result<(), String> {
        if self.next_trigger().is_some_and(|next| at_ps >= next) {
            self.measurement(&self.request()?, results)?;
            self.schedule_next(at_ps, at_ps);
        }
        Ok(())
    }

    /// # Errors
    /// Rejects stale channels, wrong test frequencies and incompatible results.
    pub fn measurement(
        &mut self,
        request: &ImpedanceTest,
        results: &BTreeMap<ChannelId, PortImpedance>,
    ) -> Result<Reading, String> {
        if *request != self.request()? {
            return Err("The multimeter test request changed".into());
        }
        let mode = self.settings.mode;
        let reading = |value| Reading::Value {
            value,
            unit: mode.unit(),
        };
        self.latest = match results
            .get(&self.connection.channel())
            .ok_or("Missing passive test result")?
        {
            PortImpedance::Open => Reading::Open,
            PortImpedance::Short if mode == Mode::Capacitance => {
                return Err("CAP cannot measure shorted leads".into());
            }
            PortImpedance::Short => reading(0.0),
            PortImpedance::Finite { admittance, .. } if mode == Mode::Capacitance => {
                let farads = admittance.imaginary / (TAU * CAP_HZ);
                if admittance.real != 0.0 || !farads.is_finite() || farads <= 0.0 {
                    return Err("CAP requires an ideal capacitive network".into());
                }
                reading(farads)
            }
            PortImpedance::Finite { impedance, .. } => {
                if impedance.imaginary != 0.0
                    || !impedance.real.is_finite()
                    || (mode != Mode::Kelvin && impedance.real < 0.0)
                {
                    return Err("Invalid DC resistance".into());
                }
                reading(impedance.real)
            }
        };
        Ok(self.completed_reading())
    }
}
