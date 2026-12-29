//! Causal histories for uniform lines with a finite wavefront speed.
pub mod external;
mod history;
mod kernels;
use crate::{Circuit, Complex64 as C, Element, Error, Point, Rlgc};
use history::{History, Ports, Sample};

#[derive(Debug, Clone, Copy)]
pub struct Model {
    delay: f64,
    z: f64,
    a: f64,
    b: f64,
}

impl Rlgc {
    pub(crate) fn dispersion(self) -> Option<Model> {
        if self.inductance <= 0.
            || self.capacitance <= 0.
            || self.distortionless(["", ""]).is_some()
        {
            return None;
        }
        let z = self.inductance.sqrt() / self.capacitance.sqrt();
        let delay =
            (self.inductance * self.length).sqrt() * (self.capacitance * self.length).sqrt();
        let a = self.resistance * self.length / z;
        let b = self.conductance * self.length * z;
        if !delay.is_normal()
            || !z.is_normal()
            || !a.is_finite()
            || !b.is_finite()
            || (self.resistance > 0. && a == 0.)
            || (self.conductance > 0. && b == 0.)
        {
            return None;
        }
        Some(Model { delay, z, a, b })
    }
}

#[derive(Clone, Debug)]
pub struct Line<'a> {
    name: &'a str,
    ports: [[&'a str; 2]; 2],
    model: Model,
    history: History,
}

#[derive(Debug)]
pub struct Incident {
    voltage: f64,
    current: f64,
    rhs: [f64; 2],
}

impl Incident {
    pub(crate) fn rows(&self) -> ([[C; 4]; 2], [C; 2]) {
        let v = self.voltage.into();
        let i = self.current.into();
        (
            [[v, i, C::ZERO, C::ZERO], [C::ZERO, C::ZERO, v, i]],
            self.rhs.map(C::from),
        )
    }
}

impl<'a> Circuit<'a> {
    pub(crate) fn dispersive_lines(
        &self,
        bias: Option<&Point<'_, f64>>,
        time: f64,
    ) -> Result<Vec<Line<'a>>, Error> {
        let mut lines = Vec::new();
        for d in &self.devices {
            let Element::DistributedLine(far, model) = d.element else {
                continue;
            };
            let Some(model) = model.dispersion() else {
                continue;
            };
            if time > 0. {
                return Err(Error::InvalidValue(format!(
                    "{} needs a history checkpoint",
                    d.name
                )));
            }
            let ports = [[self.labels[d.p], self.labels[d.n]], far];
            let base = bias.map_or(Ok([[0.; 2]; 2]), |p| model.values(d.name, ports, p))?;
            lines.push(Line {
                name: d.name,
                ports,
                model,
                history: History::new(model.a, model.b, model.delay, base),
            });
        }
        Ok(lines)
    }
}

impl Model {
    fn incident(
        self,
        name: &str,
        history: &History,
        time: f64,
        right: bool,
    ) -> Result<Incident, Error> {
        let (k, e) = history
            .trial(time, right)
            .ok_or_else(|| Error::InvalidValue(format!("{name} distributed line history")))?;
        let incident = if self.a > self.b {
            Incident {
                voltage: k,
                current: -self.z,
                rhs: e.map(|x| -x),
            }
        } else {
            Incident {
                voltage: 1.,
                current: -self.z * k,
                rhs: e,
            }
        };
        if !incident.current.is_normal() || !incident.voltage.is_normal() {
            return Err(Error::NonFinite);
        }
        Ok(incident)
    }

    fn values(
        self,
        name: &str,
        ports: [[&str; 2]; 2],
        point: &Point<'_, f64>,
    ) -> Result<Ports, Error> {
        let mut result = [[0.; 2]; 2];
        let currents = point.line_currents(name)?;
        for (index, [p, n]) in ports.into_iter().enumerate() {
            let v = point.voltage(p)? - point.voltage(n)?;
            let w = self.z * currents[index];
            if !v.is_finite() || !w.is_finite() {
                return Err(Error::NonFinite);
            }
            result[index] = if self.a > self.b { [w, v] } else { [v, w] };
        }
        Ok(result)
    }
}

impl<'a> Line<'a> {
    pub(crate) fn mark(&mut self) {
        self.history.mark();
    }
    pub(crate) const fn continuous_arrival(&mut self) {
        self.history.continuous_arrival();
    }
    pub(crate) fn limit(&self, at: f64, until: f64, corner: bool) -> (f64, bool) {
        self.history.limit(at, until, corner)
    }
    pub(crate) fn jump(&self, at: f64) -> bool {
        self.history.jump(at)
    }
    pub(crate) fn trial(&self, time: f64, right: bool) -> Result<(&'a str, Incident), Error> {
        let incident = self.model.incident(self.name, &self.history, time, right)?;
        Ok((self.name, incident))
    }
    pub(crate) fn outgoing(&self, time: f64, point: &Point<'_, f64>) -> Result<Sample, Error> {
        let ports = self.model.values(self.name, self.ports, point)?;
        self.history.prepare(time, ports, self.name)
    }
    pub(crate) fn accept(&mut self, sample: Sample) {
        self.history.accept(sample);
    }
}
