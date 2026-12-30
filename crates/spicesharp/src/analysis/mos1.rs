//! Four-terminal MOS companion. Use the same oriented branch list
//! for matrix assembly, displacement history and terminal currents.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, StampTarget};
use crate::{
    DiodeModel, Mos1Model, Mos2Model, Mos3Model,
    mos1::{Storage, junction},
};

pub(super) const BRANCHES: [(usize, usize); 5] = [(1, 2), (1, 0), (1, 3), (3, 2), (3, 0)];

#[derive(Debug, Clone, Copy)]
pub(super) enum Model<'a> {
    One(&'a Mos1Model),
    Two(&'a Mos2Model),
    Three(&'a Mos3Model),
}

impl Element<'_> {
    pub(super) const fn mos_model(&self) -> Option<Model<'_>> {
        match self {
            Self::Mos1(_, _, m) => Some(Model::One(m)),
            Self::Mos2(_, _, m) => Some(Model::Two(m)),
            Self::Mos3(_, _, m) => Some(Model::Three(m)),
            _ => None,
        }
    }
}

impl<'a> Model<'a> {
    pub(super) const fn common(self) -> &'a Mos1Model {
        match self {
            Self::One(m) => m,
            Self::Two(m) => &m.common,
            Self::Three(m) => &m.common,
        }
    }

    pub(super) fn evaluate(self, bias: [f64; 3]) -> crate::mos1::OperatingPoint {
        match self {
            Self::One(m) => m.evaluate(bias),
            Self::Two(m) => m.evaluate(bias),
            Self::Three(m) => m.evaluate(bias),
        }
    }

    fn body_junction(self, voltage: f64, saturation: f64) -> (f64, f64) {
        let m = self.common();
        let vt = crate::thermal::voltage(m.kelvin);
        let shunt = m.junction_shunt;
        if let Self::Three(level) = self {
            // Spice3f5 extends the zero-bias tangent into reverse bias.
            // The NgSpice cubic continuation joins the exponential at -3 VT.
            if !level.ngspice && voltage <= 0. {
                let g = saturation / vt + shunt;
                return (g * voltage, g);
            }
            if level.ngspice && voltage <= -3. * vt {
                let tail = (3. * vt / (voltage * std::f64::consts::E)).powi(3);
                return (
                    (-saturation).mul_add(1. + tail, shunt * voltage),
                    saturation.mul_add(3. * tail / voltage, shunt),
                );
            }
        }
        junction(voltage, saturation, vt, shunt)
    }
}

#[derive(Debug)]
pub(super) struct Bias<'a, 'm> {
    pub name: &'a str,
    pub model: Model<'m>,
    pub nodes: [usize; 4],
    pub voltage: [f64; 3],
}

pub(super) fn devices<'a, 'm>(circuit: &'m Circuit<'a>) -> Vec<Bias<'a, 'm>> {
    circuit
        .devices
        .iter()
        .filter_map(|d| {
            let model = d.element.mos_model()?;
            Some(Bias {
                name: d.name,
                model,
                nodes: circuit.mos1_nodes[d.name],
                voltage: [0.; 3],
            })
        })
        .collect()
}

fn bias([drain, gate, source, body]: [usize; 4], x: &[C], sign: f64) -> [f64; 3] {
    [gate, drain, body].map(|i| sign * (x[i].re - x[source].re))
}
const fn voltages([gate, drain, body]: [f64; 3]) -> [f64; 5] {
    [gate, gate - drain, gate - body, body, body - drain]
}

#[derive(Clone, Copy)]
pub(super) struct State {
    pub(super) previous: Storage,
    pub(super) derivative: [f64; 5],
    // Normalized charge change for the just-completed interval, before
    // derivative history or any polarity conversion is applied.
    pub(super) increment: [f64; 5],
}

impl State {
    pub fn from_bias(model: Model<'_>, physical: [f64; 3]) -> Result<Self, Error> {
        let v = physical.map(|x| model.common().sign() * x);
        Ok(Self {
            previous: model.common().storage(voltages(v), &model.evaluate(v))?,
            derivative: [0.; 5],
            increment: [0.; 5],
        })
    }
    pub(super) fn same_caps(&self, other: &Self) -> bool {
        self.previous
            .capacitance
            .into_iter()
            .zip(other.previous.capacitance)
            .all(|(a, b)| (a - b).abs() <= 1e-12 * a.max(b))
    }

    pub(super) fn continuous(&self, other: &Self) -> bool {
        // With the endpoint-average Meyer model a finite voltage change
        // is allowed only if both endpoint capacitances vanish. Depletion
        // charge is monotone wherever body capacitance is positive.
        let (a, b) = (&self.previous, &other.previous);
        let scale = a
            .voltage
            .into_iter()
            .chain(b.voltage)
            .map(f64::abs)
            .fold(1., f64::max);
        (0..5).all(|i| {
            (a.capacitance[i] == 0. && b.capacitance[i] == 0.)
                || (a.voltage[i] - b.voltage[i]).abs() <= 64. * f64::EPSILON * scale
        })
    }

    pub const fn history(mut self, trap: bool) -> Self {
        if !trap {
            self.derivative = [0.; 5];
        }
        self
    }
    pub fn with_carry(model: Model<'_>, voltage: [f64; 3], carry: [f64; 5]) -> Result<Self, Error> {
        if !carry.into_iter().all(f64::is_finite) {
            return Err(Error::NonFinite);
        }
        let mut state = Self::from_bias(model, voltage)?;
        state.derivative = carry.map(|v| model.common().sign() * v);
        Ok(state)
    }
    fn change(&self, now: &Storage, i: usize) -> (f64, f64) {
        let c = now.capacitance[i];
        if i < 3 {
            let avg = c.midpoint(self.previous.capacitance[i]);
            (avg * (now.voltage[i] - self.previous.voltage[i]), avg)
        } else {
            (now.charge[i - 3] - self.previous.charge[i - 3], c)
        }
    }

    fn companion(&self, now: &Storage, i: usize, slope: f64) -> (f64, f64) {
        let (delta, cap) = self.change(now, i);
        (slope.mul_add(delta, -self.derivative[i]), slope * cap)
    }
}

macro_rules! storage_api {
    ($model:ty, $level:ident) => {
        impl $model {
            /// Physical voltages of active storage branches, in GS, GD, GB, BS, BD
            /// order, at the supplied intrinsic [VGS, VDS, VBS] point.
            ///
            /// # Errors
            /// Rejects invalid models and nonfinite junction states.
            pub fn storage_voltages(&self, at: [f64; 3]) -> Result<[Option<f64>; 5], Error> {
                let caps = self.storage_capacitances(at)?;
                let v = voltages(at);
                Ok(std::array::from_fn(|i| (caps[i] > 0.).then_some(v[i])))
            }

            /// Differential capacitances in GS, GD, GB, BS, BD order at the
            /// supplied intrinsic [VGS, VDS, VBS] point, including overlaps.
            ///
            /// # Errors
            /// Rejects invalid models and nonfinite junction states.
            pub fn storage_capacitances(&self, at: [f64; 3]) -> Result<[f64; 5], Error> {
                if !self.valid() {
                    return Err(Error::InvalidValue(stringify!($model).into()));
                }
                Ok(State::from_bias(Model::$level(self), at)?
                    .previous
                    .capacitance)
            }

            /// Whether a zero-time transition between intrinsic [VGS, VDS, VBS]
            /// points preserves storage on both sides, including branches that
            /// acquire capacitance only at the new bias.
            ///
            /// # Errors
            /// Rejects invalid models and nonfinite junction states.
            pub fn storage_continuous(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool, Error> {
                if !self.valid() {
                    return Err(Error::InvalidValue(stringify!($model).into()));
                }
                let old = State::from_bias(Model::$level(self), from)?;
                Ok(old.continuous(&State::from_bias(Model::$level(self), to)?))
            }

            /// Signed charge changes in GS, GD, GB, BS, BD order between two
            /// intrinsic [VGS, VDS, VBS] points. Uses the same endpoint average
            /// as the transient stamp, including in reverse mode.
            ///
            /// # Errors
            /// Rejects invalid models, nonfinite voltages and unrepresentable charge.
            pub fn charge_changes(&self, from: [f64; 3], to: [f64; 3]) -> Result<[f64; 5], Error> {
                if !self.valid() {
                    return Err(Error::InvalidValue(stringify!($model).into()));
                }
                let model = Model::$level(self);
                let old = State::from_bias(model, from)?;
                let new = State::from_bias(model, to)?;
                let delta =
                    std::array::from_fn(|i| model.common().sign() * old.change(&new.previous, i).0);
                if !delta.into_iter().all(f64::is_finite) {
                    return Err(Error::NonFinite);
                }
                Ok(delta)
            }
        }
    };
}
storage_api!(Mos1Model, One);
storage_api!(Mos2Model, Two);
storage_api!(Mos3Model, Three);

impl Bias<'_, '_> {
    pub fn initialize(&mut self, dc: &[C]) {
        self.voltage = bias(self.nodes, dc, self.model.common().sign());
    }
    pub fn stamp(&self, drive: &Drive<'_>) -> Result<Stamp, Error> {
        let model = self.model.common();
        let sign = model.sign();
        let point = self.model.evaluate(self.voltage);
        let (hi, lo) = if point.reverse { (2, 0) } else { (0, 2) };
        let offset = if drive.ac {
            0.
        } else {
            sign * point
                .gains
                .into_iter()
                .zip(point.controls)
                .fold(point.current, |acc, (gain, v)| (-gain).mul_add(v, acc))
        };
        let v = voltages(self.voltage);
        let storage = if drive.ac || drive.s.re > 0. {
            model.storage(v, &point)?
        } else {
            Storage::default()
        };
        let history = if drive.s.re > 0. {
            Some(match drive.mos1.get(self.name) {
                Some(state) => *state,
                None => State::from_bias(self.model, [0.; 3])?,
            })
        } else {
            None
        };
        // d(average C * delta V) includes the dependence of the
        // new endpoint capacitance on all three channel controls.
        let mut coupling = [[0.; 3]; 3];
        if let Some(old) = &history {
            coupling = model.gate_gradients(&point);
            for (i, row) in coupling.iter_mut().enumerate() {
                let scale = 0.5 * drive.s.re * (v[i] - old.previous.voltage[i]);
                *row = row.map(|gain| gain * scale);
            }
        }
        let saturation = model.saturation();
        let mut branches = [[C::ZERO; 2]; 5];
        for (i, row) in branches.iter_mut().enumerate() {
            let (current, g) = if i >= 3 {
                self.model.body_junction(v[i], saturation[4 - i])
            } else {
                (0., 0.)
            };
            let (displacement, extra) =
                history.map_or((0., 0.), |h| h.companion(&storage, i, drive.s.re));
            let y = if drive.ac {
                drive.s * storage.capacitance[i] + g
            } else {
                C::from(g + extra)
            };
            let intercept = if drive.ac {
                0.
            } else {
                let mut residual = (-y.re).mul_add(v[i], current + displacement);
                if let Some(gains) = coupling.get(i) {
                    for (&gain, control) in gains.iter().zip(point.controls) {
                        residual = (-gain).mul_add(control, residual);
                    }
                }
                sign * residual
            };
            if !y.is_finite() || !intercept.is_finite() {
                return Err(Error::NonFinite);
            }
            *row = [y, intercept.into()];
        }
        if !offset.is_finite() || !point.gains.into_iter().all(f64::is_finite) {
            return Err(Error::NonFinite);
        }
        Ok(Stamp {
            nodes: self.nodes,
            series: model.series(),
            hi,
            lo,
            gains: point.gains,
            offset: offset.into(),
            branches,
            held: [C::ZERO; 5],
            coupling,
        })
    }

    pub fn update(
        &mut self,
        drive: &Drive<'_>,
        x: &[C],
        stamps: &BTreeMap<&str, Stamp>,
        tolerances: &crate::Tolerances,
    ) -> Result<bool, Error> {
        let model = self.model.common();
        let raw = bias(self.nodes, x, model.sign());
        if !raw.into_iter().all(f64::is_finite) {
            return Err(Error::NonFinite);
        }
        let mut next = raw;
        let old = voltages(self.voltage);
        let trial = voltages(raw);
        let mut converged = true;
        for (i, saturation_current) in model.saturation().into_iter().enumerate() {
            let limiter = DiodeModel {
                kelvin: model.kelvin,
                saturation_current,
                ..DiodeModel::default()
            };
            let j = 4 - i;
            let bounded = limiter.limit(old[j], trial[j]);
            if bounded.to_bits() != trial[j].to_bits() {
                converged = false;
                // Limit the bulk node only. Both junctions see this shift
                // while VDS and the direction of the channel stay fixed.
                next[2] = next[2].min(if i == 0 { bounded + raw[1] } else { bounded });
            }
        }
        for (previous, v) in self.voltage.into_iter().zip(next) {
            converged &= tolerances.voltage_ok(previous, v);
        }
        self.voltage = next;
        if converged {
            let actual = self.stamp(drive)?.currents(x);
            for (value, approx) in actual.into_iter().zip(stamps[self.name].currents(x)) {
                converged &= tolerances.current_ok(value.re, approx.re);
            }
        }
        Ok(converged)
    }
}

pub(super) struct Stamp {
    nodes: [usize; 4],
    series: [f64; 2],
    hi: usize,
    lo: usize,
    gains: [f64; 3],
    offset: C,
    branches: [[C; 2]; 5],
    pub(super) held: [C; 5],
    coupling: [[f64; 3]; 3],
}
impl Stamp {
    pub fn state(
        &self,
        model: Model<'_>,
        x: &[C],
        slope: f64,
        previous: Option<&State>,
    ) -> Result<State, Error> {
        let mut state = State::from_bias(model, bias(self.nodes, x, 1.))?;
        if slope > 0. {
            let old = match previous {
                Some(h) => *h,
                None => State::from_bias(model, [0.; 3])?,
            };
            state.increment = std::array::from_fn(|i| old.change(&state.previous, i).0);
            state.derivative =
                std::array::from_fn(|i| slope.mul_add(state.increment[i], -old.derivative[i]));
            if !state.derivative.into_iter().all(f64::is_finite) {
                return Err(Error::NonFinite);
            }
        }
        Ok(state)
    }
    pub fn load(&self, matrix: &mut dyn StampTarget, drain: usize, source: usize) {
        let [inner_drain, gate, inner_source, body] = self.nodes;
        for ((p, n), resistance) in [(drain, inner_drain), (source, inner_source)]
            .into_iter()
            .zip(self.series)
        {
            if p != n {
                matrix.transconductance(p, n, p, n, resistance.recip().into());
            }
        }
        let hi = self.nodes[self.hi];
        let lo = self.nodes[self.lo];
        for (control, gain) in [gate, hi, body].into_iter().zip(self.gains) {
            matrix.transconductance(hi, lo, control, lo, gain.into());
        }
        for ((_, end), gains) in BRANCHES.into_iter().zip(self.coupling) {
            for (control, gain) in [gate, hi, body].into_iter().zip(gains) {
                matrix.transconductance(gate, self.nodes[end], control, lo, gain.into());
            }
        }
        matrix.source(hi, -self.offset);
        matrix.source(lo, self.offset);
        for ((a, z), [admittance, offset]) in BRANCHES.into_iter().zip(self.branches) {
            let (p, n) = (self.nodes[a], self.nodes[z]);
            matrix.transconductance(p, n, p, n, admittance);
            matrix.source(p, -offset);
            matrix.source(n, offset);
        }
    }
    pub fn currents(&self, x: &[C]) -> [C; 4] {
        let v = self.nodes.map(|i| x[i]);
        let mut result = [C::ZERO; 4];
        let channel = [1, self.hi, 3]
            .into_iter()
            .zip(self.gains)
            .fold(self.offset, |sum, (i, g)| sum + (v[i] - v[self.lo]) * g);
        for ((_, end), gains) in BRANCHES.into_iter().zip(self.coupling) {
            for (i, gain) in [1, self.hi, 3].into_iter().zip(gains) {
                let additional = (v[i] - v[self.lo]) * gain;
                result[1] += additional;
                result[end] -= additional;
            }
        }
        result[self.hi] += channel;
        result[self.lo] -= channel;
        for (((a, z), [y, offset]), held) in BRANCHES.into_iter().zip(self.branches).zip(self.held)
        {
            let current = y * (v[a] - v[z]) + offset + held;
            result[a] += current;
            result[z] -= current;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Channel;

    #[test]
    fn transient_linearization_matches_terminal_perturbations() -> Result<(), Error> {
        for channel in [Channel::N, Channel::P] {
            let model = Mos1Model {
                channel,
                vto: if channel == Channel::N { 1. } else { -1. },
                tox: 1e-7,
                gamma: 0.3,
                ..Default::default()
            };
            let level_two = Mos2Model {
                common: model,
                nfs: 5e10,
                nsub: 1e16,
                xj: 0.2e-6,
                delta: 0.75,
                vmax: 1e5,
                uexp: 0.3,
                ..Default::default()
            };
            let level_three = Mos3Model {
                common: model,
                nfs: 5e10,
                nsub: 1e16,
                xj: 0.2e-6,
                delta: 0.75,
                vmax: 1e5,
                theta: 0.3,
                eta: 0.04,
                ..Default::default()
            };
            for law in [
                Model::One(&model),
                Model::Two(&level_two),
                Model::Three(&level_three),
            ] {
                check_linearization(law)?;
            }
        }
        Ok(())
    }

    fn check_linearization(model: Model<'_>) -> Result<(), Error> {
        let mut drive = Drive {
            s: C::from(1e9),
            ..Default::default()
        };
        drive
            .mos1
            .insert("M", State::from_bias(model, [0.25, 0.2, -0.1])?);
        let mut device = Bias {
            name: "M",
            model,
            nodes: [0, 1, 2, 3],
            voltage: [0.; 3],
        };
        let exact = |device: &mut Bias<'_, '_>, x: &[C]| -> Result<[C; 4], Error> {
            device.initialize(x);
            Ok(device.stamp(&drive)?.currents(x))
        };
        for dc in [
            [0.35, 2., 0., -0.1],
            [0., 2., 0.35, -0.1],
            [0.01, 0.9, 0., -0.1],
            [0., 0.9, 0.01, -0.1],
        ] {
            let x = dc.map(|v| C::from(model.common().sign() * v));
            device.initialize(&x);
            let tangent = device.stamp(&drive)?;
            for terminal in 0..4 {
                let mut above = x;
                let mut below = x;
                let h = 1e-7;
                above[terminal].re += h;
                below[terminal].re -= h;
                let plus = exact(&mut device, &above)?;
                let minus = exact(&mut device, &below)?;
                let upper = tangent.currents(&above);
                let lower = tangent.currents(&below);
                for i in 0..4 {
                    let numerical = (plus[i] - minus[i]).re / (2. * h);
                    let slope = (upper[i] - lower[i]).re / (2. * h);
                    assert!(
                        (numerical - slope).abs() < 2e-9,
                        "{dc:?} {terminal}->{i} {numerical} vs {slope}"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn body_limiting_keeps_channel_orientation() -> Result<(), Error> {
        let model = Mos1Model::default();
        for drain in [1., -1.] {
            let mut device = Bias {
                name: "M",
                model: Model::One(&model),
                nodes: [0, 1, 2, 3],
                voltage: [0.; 3],
            };
            let trial = [drain, 2., 0., 1.5].map(C::from);
            assert!(!device.update(
                &Drive::default(),
                &trial,
                &BTreeMap::new(),
                &crate::Tolerances::default()
            )?);
            assert!((device.voltage[1] - drain).abs() < f64::EPSILON);
            assert!(device.voltage[2] < 1.5);
        }
        Ok(())
    }
}
