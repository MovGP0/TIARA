//! Diffusion in a uniform RC or dual LG line.
mod block;
mod charge;
mod heat;
use crate::{Circuit, Complex64 as C, Element, Error, Point, Rlgc};
use charge::Kernel;
use std::{collections::VecDeque, sync::Arc};

// The derivative at the report weights recent panels most heavily. Once
// within two startup widths, halve the distance on successive calls down
// to a quarter width. This adds at most three halvings for a nondecreasing
// startup limit and avoids a final sliver from clipping a full step.
pub const fn report_step(at: f64, until: f64, limit: f64) -> f64 {
    let remaining = until - at;
    let half = 0.5 * remaining;
    if remaining > limit * 0.25 && half < limit && at + half > at {
        half
    } else {
        limit
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Model {
    scale: f64,
    time: f64,
    beta: f64,
    dual: bool,
}
impl Rlgc {
    /// Characteristic time in seconds for a diffusive RC or LG section.
    #[must_use]
    pub fn diffusion_time(self) -> Option<f64> {
        if !self.is_valid() {
            return None;
        }
        self.diffusion().map(|m| m.time)
    }

    pub(crate) fn diffusion(self) -> Option<Model> {
        let r = self.resistance * self.length;
        let g = self.conductance * self.length;
        let beta = r * g;
        let (scale, storage, dual) = if self.inductance == 0. && self.capacitance > 0. && r > 0. {
            (r, self.capacitance * self.length, false)
        } else if self.capacitance == 0. && self.inductance > 0. && g > 0. {
            (g, self.inductance * self.length, true)
        } else {
            return None;
        };
        let time = scale * storage;
        if !time.is_normal()
            || !scale.is_normal()
            || !beta.is_finite()
            || (r > 0. && g > 0. && beta == 0.)
        {
            return None;
        }
        Some(Model {
            scale,
            time,
            beta,
            dual,
        })
    }
}

// U = port voltage, W = R(length) I for RC. In the dual U is
// the inward port current and W = G(length) V. Both port currents
// point inward, reversing the sign of the mutual response for LG.
#[derive(Clone, Debug)]
pub struct Line {
    layout: Arc<Layout>,
    model: Model,
    bias: Values,
    // Closed blocks are immutable across simultaneous coarse/fine
    // trials. Adjacent slices share their endpoint for segment integration.
    blocks: VecDeque<Arc<block::Block>>,
    samples: Vec<Sample>,
    gear: charge::Moments,
    // Last jump strictly before the current sample, even after its
    // kernel has been compressed. A same-time relaunch can cancel it
    // only while the jump is still the current sample.
    previous_jump: Option<f64>,
    clamped: [bool; 2],
}

#[derive(Debug)]
struct Layout {
    name: String,
    ports: [[String; 2]; 2],
    parameters: Rlgc,
}

impl Layout {
    fn pins(&self) -> [[&str; 2]; 2] {
        self.ports
            .each_ref()
            .map(|pair| pair.each_ref().map(String::as_str))
    }
}

// A fixed U jump excites an unbounded W. Check the solved inputs
// against the left limit before returning a same-time measurement.
// A launch without a measurement bypasses this check privately.
#[derive(Debug)]
pub struct Edge {
    layout: Arc<Layout>,
    dual: bool,
    clamped: [bool; 2],
    left: [f64; 2],
    bias: [f64; 2],
}

impl Edge {
    pub(crate) fn check(&self, point: &Point<'_, C>) -> Result<(), Error> {
        let name = &self.layout.name;
        let currents = point.line_currents(name)?;
        for (i, [p, n]) in self.layout.pins().into_iter().enumerate() {
            if self.clamped[i] {
                let u = if self.dual {
                    currents[i].re
                } else {
                    point.voltage(p)?.re - point.voltage(n)?.re
                };
                if (u - self.bias[i]) - self.left[i] != 0. {
                    return Err(Error::InvalidValue(format!(
                        "{name} singular diffusive step"
                    )));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Values {
    u: [f64; 2],
    w: [f64; 2],
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    modes: heat::Modes,
    integral: heat::Modes,
    moment: Option<[f64; 2]>,
    time: f64,
    left: [f64; 2],
    right: Values,
    jump: [f64; 2],
}
#[derive(Debug)]
pub struct Incident {
    pub(crate) balances: Vec<charge::Balance>,
    pub(crate) past_integral: Option<[f64; 2]>,
    pub rows: [[C; 4]; 2],
    pub rhs: [C; 2],
}

impl Circuit<'_> {
    pub(crate) fn diffusive_lines(
        &self,
        bias: Option<&Point<'_, f64>>,
        time: f64,
    ) -> Result<Vec<Line>, Error> {
        let mut lines = Vec::new();
        for d in &self.devices {
            let Element::DistributedLine(far, parameters) = d.element else {
                continue;
            };
            let Some(model) = parameters.diffusion() else {
                continue;
            };
            if time > 0. {
                return Err(Error::InvalidValue(format!(
                    "{} needs a history checkpoint",
                    d.name
                )));
            }
            let pins = [[self.labels[d.p], self.labels[d.n]], far];
            let mut line = Line {
                layout: Arc::new(Layout {
                    name: d.name.to_owned(),
                    ports: pins.map(|pair| pair.map(str::to_owned)),
                    parameters,
                }),
                model,
                bias: Values::default(),
                blocks: VecDeque::new(),
                samples: vec![Sample::default()],
                gear: charge::Moments::default(),
                previous_jump: None,
                clamped: std::array::from_fn(|i| {
                    crate::topology::prescribed_port(self, d.name, i, pins[i], model.dual)
                }),
            };
            if let Some(point) = bias {
                line.bias = line.values(point)?;
            }
            lines.push(line);
        }
        Ok(lines)
    }
}

impl Line {
    pub(crate) fn name(&self) -> &str {
        &self.layout.name
    }

    pub(crate) fn validate(
        &self,
        parameters: Rlgc,
        pins: [[&str; 2]; 2],
        edge: Option<&Circuit<'_>>,
    ) -> Result<(), Error> {
        if self.layout.parameters != parameters
            || self.layout.pins() != pins
            || edge.is_some_and(|c| {
                (0..2).any(|i| {
                    self.clamped[i]
                        != crate::topology::prescribed_port(
                            c,
                            self.name(),
                            i,
                            pins[i],
                            self.model.dual,
                        )
                })
            })
        {
            return Err(Error::InvalidValue(format!(
                "{} changed diffusive section",
                self.name()
            )));
        }
        Ok(())
    }

    // A launch may omit the singular measurement, but a switch must
    // never settle from the regular part of an unbounded control.
    pub(crate) fn check_controls(
        &self,
        circuit: &Circuit<'_>,
        point: &Point<'_, f64>,
    ) -> Result<(), Error> {
        if circuit.initial_switches.0.is_empty() {
            return Ok(());
        }
        let last = self.samples.last().ok_or(Error::NonFinite)?;
        let right = self.values(point)?;
        for (i, pins) in self.layout.pins().into_iter().enumerate() {
            if self.clamped[i]
                && right.u[i] - last.left[i] != 0.
                && let Some(switch) = crate::topology::singular_control(
                    circuit,
                    self.name(),
                    i,
                    pins,
                    self.model.dual,
                )
            {
                return Err(Error::InvalidValue(format!(
                    "{switch}: unbounded switch control at {} port {}",
                    self.name(),
                    i + 1
                )));
            }
        }
        Ok(())
    }

    pub(crate) fn edge_guard(&self) -> Result<Edge, Error> {
        Ok(Edge {
            layout: Arc::clone(&self.layout),
            dual: self.model.dual,
            clamped: self.clamped,
            left: self.samples.last().ok_or(Error::NonFinite)?.left,
            bias: self.bias.u,
        })
    }

    fn values(&self, point: &Point<'_, f64>) -> Result<Values, Error> {
        let currents = point.line_currents(self.name())?;
        let mut state = Values::default();
        for (i, [p, n]) in self.layout.pins().into_iter().enumerate() {
            let v = point.voltage(p)? - point.voltage(n)?;
            let (u, w) = if self.model.dual {
                (currents[i], v)
            } else {
                (v, currents[i])
            };
            state.u[i] = u - self.bias.u[i];
            state.w[i] = self.model.scale.mul_add(w, -self.bias.w[i]);
            if !state.u[i].is_finite() || !state.w[i].is_finite() {
                return Err(Error::NonFinite);
            }
        }
        Ok(state)
    }
    // Only the regular component participates in the edge solve. On
    // clamped ports U is imposed by the circuit, so hold the regular W
    // instead. No singular W is ever returned to a caller.
    pub(crate) fn edge(&self, time: f64) -> Result<(&str, Incident), Error> {
        let last = self.samples.last().ok_or(Error::NonFinite)?;
        if time.to_bits() != last.time.to_bits() {
            return Err(Error::NonFinite);
        }
        let mut rows = [[C::ZERO; 4]; 2];
        let mut rhs = [C::ZERO; 2];
        for i in 0..2 {
            let w = self.clamped[i];
            rows[i][2 * i + usize::from(self.model.dual != w)] = C::ONE;
            let value = if w {
                (self.bias.w[i] + last.right.w[i]) / self.model.scale
            } else {
                self.bias.u[i] + last.right.u[i]
            };
            if !value.is_finite() {
                return Err(Error::NonFinite);
            }
            rhs[i] = C::from(value);
        }
        Ok((
            self.name(),
            Incident {
                rows,
                rhs,
                balances: Vec::new(),
                past_integral: None,
            },
        ))
    }

    // Use U as the input at prescribed ends and W elsewhere. With
    // q² = s + beta, equal boundary types give coth(q)/q locally
    // and csch(q)/q across the line. Mixed ends give tanh(q)/q
    // and sech(q). The LG dual reverses each mutual sign.
    const fn mixed(&self) -> bool {
        self.clamped[0] != self.clamped[1]
    }
    fn signs(&self) -> [f64; 2] {
        self.clamped
            .map(|fixed| if fixed == self.model.dual { 1. } else { -1. })
    }
    fn inputs(&self, values: Values) -> [f64; 2] {
        std::array::from_fn(|i| {
            if self.clamped[i] {
                values.u[i]
            } else {
                values.w[i]
            }
        })
    }
    // A prescribed U contributes its derivative plus beta U to the
    // local convolution. Across mixed ends the input is U itself.
    fn signals(&self, start: Values, end: [f64; 2], width: f64) -> ([f64; 4], [f64; 4]) {
        let start = self.inputs(start);
        let at = |value: [f64; 2]| {
            std::array::from_fn(|j| {
                let i = j % 2;
                if self.clamped[i] && (j < 2 || !self.mixed()) {
                    self.model
                        .beta
                        .mul_add(value[i], (end[i] - start[i]) / width)
                } else {
                    value[i]
                }
            })
        };
        (at(start), at(end))
    }

    fn convolve(&self, time: f64, rhs: &mut [f64; 2], kernel: Kernel) -> Result<(), Error> {
        let mut sums = [(kernel, *rhs)];
        self.histories(time, &mut sums)?;
        *rhs = sums[0].1;
        Ok(())
    }

    fn histories<const N: usize>(
        &self,
        time: f64,
        sums: &mut [(Kernel, [f64; 2]); N],
    ) -> Result<(), Error> {
        let model = self.model;
        let sign = self.signs();
        let mixed = self.mixed();
        let aged = |s: &Sample| (time - s.time) / model.time >= heat::CROSS;
        let skip = self
            .blocks
            .partition_point(|block| (time - block.end()) / model.time >= heat::CROSS);
        let slices = self
            .blocks
            .range(skip..)
            .map(|b| (b.samples.as_slice(), Some(b)))
            .chain(std::iter::once((self.samples.as_slice(), None)));

        for (samples, block) in slices {
            let old = samples.partition_point(aged);
            let first = old.saturating_sub(1);
            if old > 0 {
                let prefix = &samples[first];
                for (kernel, rhs) in &mut *sums {
                    kernel.modes(prefix).accumulate(
                        model.beta,
                        (time - prefix.time) / model.time,
                        sign,
                        mixed,
                        rhs,
                    );
                }
            }
            // The prefix includes its last right limit. Count each newer
            // jump exactly once at the start of its segment, with the
            // current right limit owned by the mutable tail.
            let end = samples.len() - usize::from(block.is_some());
            if block.is_none_or(|b| b.jumps) {
                for sample in &samples[old..end] {
                    for (kernel, rhs) in &mut *sums {
                        let jump = kernel.jump(self, sample.jump);
                        if sample.time < time && jump.iter().any(|&v| v != 0.) {
                            let [local, remote] =
                                heat::heat(model.beta, (time - sample.time) / model.time, mixed);
                            for i in 0..2 {
                                rhs[i] = local.mul_add(jump[i], rhs[i]);
                                if !mixed {
                                    rhs[i] = (remote * sign[i]).mul_add(jump[1 - i], rhs[i]);
                                }
                            }
                        }
                    }
                }
            }
            if old == 0
                && let Some(cache) = block
            {
                let mut projected = *sums;
                if projected
                    .iter_mut()
                    .all(|(kernel, rhs)| cache.apply(self, time, rhs, *kernel))
                {
                    *sums = projected;
                    continue;
                }
            }
            for pair in samples[first..].windows(2) {
                let (start, end) = (&pair[0], &pair[1]);
                let width = (end.time - start.time) / model.time;
                let weights =
                    heat::weights(model.beta, (time - end.time) / model.time, width, mixed)
                        .ok_or(Error::NonFinite)?;
                for (kernel, rhs) in &mut *sums {
                    self.panel(*kernel, rhs, weights, start.right, end.left, width);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn trial(
        &self,
        time: f64,
        circuit: &Circuit<'_>,
        gear: Option<crate::GearStep>,
    ) -> Result<(&str, Incident), Error> {
        let model = self.model;
        let last = self.samples.last().ok_or(Error::NonFinite)?;
        let width = (time - last.time) / model.time;
        let weights = heat::weights(model.beta, 0., width, self.mixed()).ok_or_else(|| {
            Error::InvalidValue(format!("{} diffusion time resolution", self.name()))
        })?;
        let signs = self.signs();
        let previous = self.inputs(last.right);
        let bias = self.inputs(self.bias);
        let mut rhs = std::array::from_fn(|i| {
            if self.clamped[i] {
                self.bias.w[i]
            } else {
                self.bias.u[i]
            }
        });
        let past_integral = if self.current_jump().is_some() || self.previous_jump.is_some() {
            let mut sums = [(Kernel::Port, rhs), (Kernel::Integral, [0.; 2])];
            self.histories(time, &mut sums)?;
            rhs = sums[0].1;
            Some(sums[1].1)
        } else {
            self.convolve(time, &mut rhs, Kernel::Port)?;
            None
        };
        let mut rows = [[C::ZERO; 4]; 2];
        for i in 0..2 {
            let out_scale = if self.clamped[i] {
                model.scale.recip()
            } else {
                1.
            };
            rows[i][2 * i + usize::from(self.clamped[i] != model.dual)] = C::ONE;
            for j in 0..2 {
                let remote = i != j;
                let k = 2 * usize::from(remote);
                let (mut a, mut b) = (weights[k], weights[k + 1]);
                if self.clamped[j] && (!remote || !self.mixed()) {
                    let slope = (a + b) / width;
                    a = model.beta.mul_add(a, slope);
                    b = model.beta.mul_add(b, -slope);
                }
                let sign = if remote { signs[i] } else { 1. };
                rhs[i] = sign.mul_add(b.mul_add(previous[j], -a * bias[j]), rhs[i]);
                let input_scale = if self.clamped[j] { 1. } else { model.scale };
                let coeff = sign * a * out_scale * input_scale;
                if !coeff.is_finite() || (!remote && !coeff.is_normal()) {
                    return Err(Error::NonFinite);
                }
                rows[i][2 * j + usize::from(self.clamped[j] == model.dual)] = C::from(-coeff);
            }
            rhs[i] *= out_scale;
        }
        if !rhs.iter().all(|v| v.is_finite()) {
            return Err(Error::NonFinite);
        }
        Ok((
            self.name(),
            Incident {
                rows,
                rhs: rhs.map(C::from),
                balances: if let Some(new) = past_integral {
                    self.balances(circuit, time, weights, new, gear)?
                } else {
                    Vec::new()
                },
                past_integral,
            },
        ))
    }

    pub(crate) fn outgoing(
        &self,
        time: f64,
        point: &Point<'_, f64>,
        allow_jump: bool,
    ) -> Result<Sample, Error> {
        let right = self.values(point)?;
        let last = self.samples.last().ok_or(Error::NonFinite)?;
        let left = self.inputs(right);
        if time > last.time {
            let width = (time - last.time) / self.model.time;
            let (a, b) = self.signals(last.right, left, width);
            let modes = last
                .modes
                .advance(self.model.beta, width, a, b, self.mixed())
                .ok_or(Error::NonFinite)?;
            return Ok(Sample {
                modes,
                integral: self.next_integral(last, left, width)?,
                moment: self.moment(point, last.right, left, width)?,
                time,
                left,
                right,
                jump: [0.; 2],
            });
        }
        if time.to_bits() != last.time.to_bits() {
            return Err(Error::InvalidValue(format!(
                "{} diffusion history time",
                self.name()
            )));
        }
        let mut sample = *last;
        let mut delta = [0.; 2];
        for i in 0..2 {
            if self.clamped[i] {
                delta[i] = right.u[i] - last.right.u[i];
                sample.jump[i] = right.u[i] - sample.left[i];
                if !delta[i].is_finite() || !sample.jump[i].is_finite() {
                    return Err(Error::NonFinite);
                }
                if sample.jump[i] != 0. && !allow_jump {
                    return Err(Error::InvalidValue(format!(
                        "{} singular diffusive step",
                        self.name()
                    )));
                }
            }
        }
        sample.right = right;
        // A first jump after a smooth drive needs the pre-jump integral
        // for every later Gear stencil that includes this instant.
        if sample.moment.is_none() && sample.jump.iter().any(|&v| v != 0.) {
            let mut past = [0.; 2];
            self.convolve(time, &mut past, Kernel::Integral)?;
            sample.moment = Some(past);
        }
        sample.modes.impulse(delta, self.mixed())?;
        sample
            .integral
            .impulse(Kernel::Integral.jump(self, delta), self.mixed())?;
        Ok(sample)
    }

    fn current_jump(&self) -> Option<f64> {
        self.samples
            .last()
            .filter(|s| s.jump.iter().any(|&v| v != 0.))
            .map(|s| s.time)
    }

    pub(crate) fn singular(&self) -> bool {
        self.current_jump().is_some()
    }

    // The integral of the leading port response grows as sqrt(age).
    // For t = x^p the first Euler step loses O(N^(-p/2)) charge or
    // flux. Taking p > 4 puts that error below second order and makes
    // the trapezoidal panel errors summable without a logarithmic loss.
    // The kernel compression cutoff is unrelated to storage accuracy.
    pub(crate) fn startup_limit(&self, now: f64, max_step: f64) -> f64 {
        let Some(edge) = self.current_jump().or(self.previous_jump) else {
            return max_step;
        };
        // A fixed panel cap over the whole diffusion time eventually
        // gives identical startup steps even as the caller halves its
        // ceiling. Scale the window with the ceiling on finer grids.
        // At most 48 sqrt(1024) = 1536 uncut panels fit in this window.
        let span = self.model.time.min(1024. * max_step);
        let age = (now - edge) / span;
        if age >= 1. {
            return max_step;
        }
        let count = (48. * (span / max_step).sqrt()).max(128.).ceil();
        // Advance from the actual accepted time. A report, rejected
        // trial or another line may have shortened the previous panel.
        let x = age.powf(2. / 9.);
        // Limit companion stiffness on the very first panels without
        // preventing later panels from refining. Also respect the clock
        // resolution when the jump occurs long after time zero.
        let width = ((x + count.recip()).powf(4.5) - age).max(256. * f64::EPSILON) * span;
        max_step.min(width.max(now.next_up() - now))
    }

    pub(crate) fn accept(&mut self, sample: &Sample) {
        if let Some(last) = self.samples.last_mut()
            && sample.time.to_bits() == last.time.to_bits()
        {
            *last = *sample;
            self.gear = charge::Moments::default();
        } else {
            if let Some(last) = self.samples.last() {
                self.gear.record(last, sample.time);
            }
            if let Some(time) = self.current_jump() {
                self.previous_jump = Some(time);
            }
            // Only close a block when its last right limit is final.
            // A same-time launch may still replace the newest sample.
            if self.samples.len() > block::SIZE {
                let last = self.samples[block::SIZE];
                let block = std::mem::replace(&mut self.samples, vec![last]);
                self.blocks.push_back(Arc::new(block::Block::new(block)));
            }
            self.samples.push(*sample);
            let aged = |s: &Sample| (sample.time - s.time) / self.model.time >= heat::CROSS;
            while self
                .blocks
                .front()
                .is_some_and(|block| (sample.time - block.end()) / self.model.time >= heat::CROSS)
            {
                self.blocks.pop_front();
            }
            if self.blocks.is_empty() {
                let old = self.samples.partition_point(aged);
                self.samples.drain(..old.saturating_sub(1));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Circuit, Element, Error, Rlgc};

    #[test]
    fn only_a_same_time_sample_can_replace_a_launch() -> Result<(), Error> {
        let model = Rlgc {
            resistance: 1.,
            capacitance: 1.,
            length: 1.,
            ..Rlgc::default()
        };
        let circuit = Circuit::new([
            ("U", "a", "0", Element::Voltage(1.)),
            ("cab", "a", "0", Element::DistributedLine(["b", "0"], model)),
        ])?;
        let point = circuit.op()?;
        let mut lines = circuit.diffusive_lines(Some(&point), 0.)?;
        let line = &mut lines[0];
        let sample = line.outgoing(1., &point, false)?;
        line.accept(&sample);
        for time in [0., 0.999, f64::NAN] {
            assert!(matches!(
                line.outgoing(time, &point, true),
                Err(Error::InvalidValue(_))
            ));
        }
        line.outgoing(1., &point, true)?;
        Ok(())
    }
}
