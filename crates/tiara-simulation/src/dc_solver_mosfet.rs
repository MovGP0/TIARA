//! Keep the five MOSFET branch histories on the editor integration grid.
//! Expose internal drain and source only inside the solve so voltage
//! constraints at a source jump act on the intrinsic capacitances.
use super::{
    Error, StepHistory, StoredEnergy, TransientHistory, TransientRule, VoltageForest, bound::Mode,
};
use tiara_spice::{Element, Mos1Model, Mos1Step, Mos2Model, Mos3Model, Point};

/// Keep the channel law with the device through temperature changes,
/// intrinsic node expansion and integration of the five stored charges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MosModel {
    One(Mos1Model),
    Two(Mos2Model),
    Three(Mos3Model),
}

impl MosModel {
    pub(crate) const fn common_mut(&mut self) -> &mut Mos1Model {
        match self {
            Self::One(m) => m,
            Self::Two(m) => &mut m.common,
            Self::Three(m) => &mut m.common,
        }
    }

    pub(crate) const fn element<'a>(&self, gate: &'a str, body: &'a str) -> Element<'a> {
        match self {
            Self::One(m) => Element::Mos1(gate, body, *m),
            Self::Two(m) => Element::Mos2(gate, body, *m),
            Self::Three(m) => Element::Mos3(gate, body, *m),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundMosfet {
    name: String,
    external: [String; 4],
    internal: [String; 4],
    resistors: [String; 2],
    constraints: [String; 5],
    model: MosModel,
    series: [f64; 2],
    initial: [f64; 3],
}

impl BoundMosfet {
    pub(crate) fn new(
        card: &str,
        mut model: MosModel,
        initial: Option<[f64; 3]>,
    ) -> Result<Self, Error> {
        let fields = card.split_whitespace().take(6).collect::<Vec<_>>();
        let &[name, drain, gate, source, body, _] = fields.as_slice() else {
            return Err(Error::Unreadable(card.into()));
        };
        let external = [drain, gate, source, body].map(String::from);
        let mut internal = external.clone();
        let common = model.common_mut();
        let series = common.series();
        for (i, pin) in [0, 2].into_iter().enumerate() {
            if series[i] > 0. {
                if series[i] < tiara_spice::MIN_RESISTANCE {
                    return Err(Error::Beyond(format!(
                        "{name}: sub-picoohm MOSFET series resistance in transient analysis"
                    )));
                }
                internal[pin] = format!("{name}#internal{i}");
            }
        }
        common.rd = Some(0.);
        common.rs = Some(0.);
        Ok(Self {
            name: name.into(),
            external,
            internal,
            series,
            model,
            initial: initial.unwrap_or_default(),
            resistors: std::array::from_fn(|i| format!("{name}#r{i}")),
            constraints: std::array::from_fn(|i| format!("{name}#c{i}")),
        })
    }

    pub(super) const fn pins(&self) -> &[String; 4] {
        &self.external
    }

    pub(super) fn seed(&self, index: usize, history: &mut TransientHistory) {
        history.mos_bias.insert(index, self.initial);
    }

    fn previous(index: usize, history: &TransientHistory, mode: Mode) -> Mos1Step {
        let voltage = history.mos_bias.get(&index).copied().unwrap_or_default();
        let mut previous = Mos1Step {
            voltage,
            ..Default::default()
        };
        if let Mode::Step(step) = mode {
            for (i, carry) in previous.carry.iter_mut().enumerate() {
                let key = index + i;
                let held = history.at(key);
                *carry = match step.history {
                    StepHistory::Latest => 0.,
                    StepHistory::Trapezoidal => held.conjugate,
                    StepHistory::Gear(_) => {
                        (step.held(history, key).value - held.value) / step.interval
                    }
                };
            }
        }
        previous
    }

    pub(super) fn load<'a>(
        &'a self,
        index: usize,
        history: &TransientHistory,
        mode: Mode,
        forest: &mut VoltageForest<'a>,
        devices: &mut Vec<(&'a str, &'a str, &'a str, Element<'a>)>,
    ) -> Result<(&'a str, Mos1Step), Error> {
        let [drain, gate, source, body] = &self.internal;
        devices.push((&self.name, drain, source, self.model.element(gate, body)));
        for (i, pin) in [0, 2].into_iter().enumerate() {
            if self.series[i] > 0. {
                devices.push((
                    &self.resistors[i],
                    &self.external[pin],
                    &self.internal[pin],
                    Element::Resistor(self.series[i]),
                ));
            }
        }
        let previous = Self::previous(index, history, mode);
        if matches!(mode, Mode::Edge) {
            let pairs = self.storage_nodes();
            let held = match &self.model {
                MosModel::One(m) => m.storage_voltages(previous.voltage)?,
                MosModel::Two(m) => m.storage_voltages(previous.voltage)?,
                MosModel::Three(m) => m.storage_voltages(previous.voltage)?,
            };
            for (i, ((p, n), voltage)) in pairs.into_iter().zip(held).enumerate() {
                if let Some(value) = voltage
                    && forest.add(p, n, value, "MOSFET storage voltage").map_err(
                        |why| match why {
                            Error::ConflictingPresets(_) => self.charge_conflict(),
                            other => other,
                        },
                    )?
                {
                    devices.push((&self.constraints[i], p, n, Element::Voltage(value)));
                }
            }
        }
        Ok((&self.name, previous))
    }

    pub(super) fn storage_nodes(&self) -> [(&str, &str); 5] {
        let [drain, gate, source, body] = &self.internal;
        [
            (gate, source),
            (gate, drain),
            (gate, body),
            (body, source),
            (body, drain),
        ]
    }

    fn charge_conflict(&self) -> Error {
        Error::DeviceConstraint {
            device: self.name.clone(),
            detail: "MOSFET charge cannot change instantaneously. Check initial voltages or use a finite rise or fall time.".into(),
        }
    }

    pub(super) fn remember(
        &self,
        index: usize,
        history: &mut TransientHistory,
        mode: Mode,
        point: &Point<'_, f64>,
        previous: Mos1Step,
    ) -> Result<(), Error> {
        let [drain, gate, source, body] = &self.internal;
        let reference = point.voltage(source)?;
        let voltage = [
            point.voltage(gate)? - reference,
            point.voltage(drain)? - reference,
            point.voltage(body)? - reference,
        ];
        // The left-side holds cannot detect a formerly inactive Meyer
        // branch turning on. Check the right side before recording the new
        // bias, without advancing the charge or derivative history.
        if matches!(mode, Mode::Edge)
            && !match &self.model {
                MosModel::One(m) => m.storage_continuous(previous.voltage, voltage)?,
                MosModel::Two(m) => m.storage_continuous(previous.voltage, voltage)?,
                MosModel::Three(m) => m.storage_continuous(previous.voltage, voltage)?,
            }
        {
            return Err(self.charge_conflict());
        }
        if let Mode::Step(step) = mode {
            let delta = match &self.model {
                MosModel::One(m) => m.charge_changes(previous.voltage, voltage)?,
                MosModel::Two(m) => m.charge_changes(previous.voltage, voltage)?,
                MosModel::Three(m) => m.charge_changes(previous.voltage, voltage)?,
            };
            for (i, change) in delta.into_iter().enumerate() {
                let key = index + i;
                let old = history.at(key).value;
                let value = old + change;
                let conjugate = step.interval.recip().mul_add(change, -previous.carry[i]);
                if !value.is_finite() || !conjugate.is_finite() {
                    return Err(Error::DoesNotSettle);
                }
                if matches!(history.rule, TransientRule::Gear(_)) {
                    history.gear.record_value(key, old);
                }
                history.held.insert(key, StoredEnergy { value, conjugate });
            }
        }
        history.mos_bias.insert(index, voltage);
        Ok(())
    }
}

impl super::Circuit {
    // A branch driven through ideal voltage sources has a known right
    // derivative at the start of this segment. Retaining the preceding
    // current when the slope changes makes trapezoidal integration
    // alternate that error forever. Leave free storage states untouched.
    pub(super) fn start_mos_segment(
        &self,
        history: &mut TransientHistory,
        at: f64,
    ) -> Result<(), Error> {
        let mut slopes = VoltageForest::default();
        for (index, part) in self.parts.iter().enumerate() {
            if let super::Part::Voltage { from, to, .. } = part {
                let slope = self
                    .drives
                    .binary_search_by_key(&index, |(key, _)| *key)
                    .map_or(Ok(0.), |i| self.drives[i].1.right_slope(at))?;
                slopes.add(from, to, slope, "voltage source slope")?;
            }
        }
        for (base, fet) in self.mos_devices() {
            let bias = history.mos_bias.get(&base).ok_or(Error::DoesNotSettle)?;
            let caps = match &fet.model {
                MosModel::One(m) => m.storage_capacitances(*bias)?,
                MosModel::Two(m) => m.storage_capacitances(*bias)?,
                MosModel::Three(m) => m.storage_capacitances(*bias)?,
            };
            for (i, (p, n)) in fet.storage_nodes().into_iter().enumerate() {
                if let Some(rate) = slopes.difference(p, n)? {
                    let held = history
                        .held
                        .get_mut(&(base + i))
                        .ok_or(Error::DoesNotSettle)?;
                    held.conjugate = caps[i] * rate;
                }
            }
        }
        Ok(())
    }

    // All keys after the basic devices and the two junctions per JFET.
    pub(super) fn mos_devices(&self) -> impl Iterator<Item = (usize, &BoundMosfet)> {
        let first = self.parts.len() + 2 * self.jfets.len();
        self.mosfets
            .iter()
            .enumerate()
            .map(move |(i, fet)| (first + 5 * i, fet))
    }
}
