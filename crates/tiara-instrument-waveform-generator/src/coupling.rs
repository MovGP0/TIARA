//! DG1000Z User's Guide pp. 2-90–2-93. The settings of a coupled pair
//! always describe two valid carriers. Only the channel being edited is
//! authoritative during an edit; stored profiles must agree in both fields.
use crate::{Channel, Mode, Settings, Shape};
use serde::{Deserialize, Serialize};

/// Nominal front-panel parameter, before load compensation or clipping.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Axis {
    Frequency,
    Amplitude,
    Phase,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RelationKind {
    #[default]
    Deviation,
    Ratio,
}

/// CH2 equals CH1 plus a deviation (Hz, Vpp or degrees) or times a ratio.
/// Configure the value before enabling. Disable to edit a locked relation.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Relation {
    pub enabled: bool,
    pub kind: RelationKind,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Coupling {
    pub frequency: Relation,
    pub amplitude: Relation,
    pub phase: Relation,
}

/// When tracking, CH2's stored parameters match CH1, even in invert mode.
/// Inversion applies to the complete analog signal, including its offset.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Track {
    #[default]
    Off,
    Normal,
    Invert,
}

impl Axis {
    const ALL: [Self; 3] = [Self::Frequency, Self::Amplitude, Self::Phase];

    const fn read(self, ch: &Channel) -> f64 {
        match self {
            Self::Frequency => ch.frequency_hz,
            Self::Amplitude => ch.amplitude_vpp,
            Self::Phase => ch.phase_degrees,
        }
    }

    const fn write(self, ch: &mut Channel, value: f64) {
        match self {
            Self::Frequency => ch.frequency_hz = value,
            Self::Amplitude => ch.amplitude_vpp = value,
            Self::Phase => ch.phase_degrees = value,
        }
    }

    const fn bounds(self, ch: &Channel) -> (f64, f64) {
        match self {
            Self::Frequency => (1e-6, ch.shape.limit_hz()),
            Self::Amplitude => (0., 20.),
            Self::Phase => (-360., 360.),
        }
    }
}

impl Coupling {
    pub(crate) const fn active(self) -> bool {
        self.frequency.enabled || self.amplitude.enabled || self.phase.enabled
    }

    const fn relation(self, axis: Axis) -> Relation {
        match axis {
            Axis::Frequency => self.frequency,
            Axis::Amplitude => self.amplitude,
            Axis::Phase => self.phase,
        }
    }

    fn set(&mut self, axis: Axis, relation: Relation) -> Result<(), String> {
        let current = match axis {
            Axis::Frequency => &mut self.frequency,
            Axis::Amplitude => &mut self.amplitude,
            Axis::Phase => &mut self.phase,
        };
        if current.enabled
            && (current.kind != relation.kind
                || current.value.to_bits() != relation.value.to_bits())
        {
            return Err(format!(
                "Disable {axis:?} coupling before changing its relation"
            ));
        }
        relation.validate()?;
        *current = relation;
        Ok(())
    }
}

impl Relation {
    fn validate(self) -> Result<(), String> {
        if !self.value.is_finite() || self.kind == RelationKind::Ratio && self.value <= 0. {
            return Err(
                "A deviation must be finite and a ratio must be finite and positive".into(),
            );
        }
        Ok(())
    }

    fn forward(self, x: f64) -> f64 {
        match self.kind {
            RelationKind::Deviation => x + self.value,
            RelationKind::Ratio => x * self.value,
        }
    }

    fn reverse(self, y: f64) -> f64 {
        match self.kind {
            RelationKind::Deviation => y - self.value,
            RelationKind::Ratio => y / self.value,
        }
    }

    fn consistent(self, x: f64, y: f64) -> bool {
        // Test in both directions. A deviation may nearly cancel one of
        // the two values and lose precision in only one direction.
        let close = |a: f64, b: f64| {
            a.is_finite()
                && b.is_finite()
                && (a - b).abs() <= 8. * f64::EPSILON * a.abs().max(b.abs())
        };
        close(y, self.forward(x)) || close(x, self.reverse(y))
    }

    /// Intersect CH1's range with CH2's range mapped back to CH1.
    /// Both transformations are monotone, including for negative phase.
    fn apply(
        self,
        axis: Axis,
        channels: &mut [Channel; 2],
        from_second: bool,
    ) -> Result<(), String> {
        let [a, b] = channels;
        let (x_min, x_max) = axis.bounds(a);
        let (y_min, y_max) = axis.bounds(b);
        let lo = x_min.max(self.reverse(y_min));
        let hi = x_max.min(self.reverse(y_max));
        if lo > hi {
            return Err(format!("No feasible {axis:?} pair for this coupling"));
        }
        let base = if from_second {
            axis.read(b)
        } else {
            axis.read(a)
        };
        if !base.is_finite() {
            return Err(format!("Enter a finite {axis:?}"));
        }
        let requested = if from_second {
            self.reverse(base)
        } else {
            base
        };
        let x = requested.clamp(lo, hi);
        // Retain a legal CH2 edit verbatim, even when adding a large
        // deviation to the computed CH1 would lose significant digits.
        let y = if from_second && (lo..=hi).contains(&requested) {
            base
        } else {
            self.forward(x)
        }
        .clamp(y_min, y_max);
        axis.write(a, x);
        axis.write(b, y);
        Ok(())
    }
}

impl Settings {
    pub(crate) fn validate_pair(&self) -> Result<(), String> {
        if self.track != Track::Off {
            if self.coupling.active() {
                return Err("Disable channel coupling before tracking".into());
            }
            if self.channels[0] != self.channels[1] {
                return Err("Tracked channels must have identical settings".into());
            }
        }
        if self.coupling.active()
            && self.channels.iter().any(|ch| {
                ch.mode != Mode::Continuous
                    || ch.point_rate().is_some()
                    || !matches!(
                        ch.shape,
                        Shape::Sine | Shape::Square | Shape::Ramp | Shape::Arbitrary
                    )
            })
        {
            return Err("Coupling requires continuous sine, square, ramp or frequency-mode arbitrary carriers".into());
        }
        for axis in Axis::ALL {
            let relation = self.coupling.relation(axis);
            relation.validate()?;
            if relation.enabled
                && !relation.consistent(axis.read(&self.channels[0]), axis.read(&self.channels[1]))
            {
                return Err(format!(
                    "The two {axis:?} values contradict the enabled coupling"
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn set_relation(&mut self, axis: Axis, relation: Relation) -> Result<(), String> {
        if self.track != Track::Off {
            return Err("Disable tracking before configuring coupling".into());
        }
        self.coupling.set(axis, relation)?;
        if relation.enabled {
            relation.apply(axis, &mut self.channels, false)?;
        }
        Ok(())
    }

    pub(crate) fn propagate(&mut self, previous: &Self) -> Result<(), String> {
        if self.track != previous.track || self.coupling != previous.coupling {
            return Err(
                "Use the coupling and tracking controls to change the channel relationship".into(),
            );
        }
        if self.track != Track::Off {
            if self.channels[1] != previous.channels[1] {
                return Err("Edit CH1 while tracking is active".into());
            }
            self.channels[1] = self.channels[0].clone();
            return Ok(());
        }
        for axis in Axis::ALL {
            let relation = self.coupling.relation(axis);
            if !relation.enabled {
                continue;
            }
            let edited = |i: usize| {
                axis.read(&previous.channels[i]).to_bits() != axis.read(&self.channels[i]).to_bits()
            };
            match (edited(0), edited(1)) {
                (true, false) => relation.apply(axis, &mut self.channels, false)?,
                (false, true) => relation.apply(axis, &mut self.channels, true)?,
                (false, false)
                    if axis == Axis::Frequency
                        && self
                            .channels
                            .iter()
                            .zip(&previous.channels)
                            .any(|(a, b)| a.shape != b.shape) =>
                {
                    relation.apply(axis, &mut self.channels, false)?;
                }
                // Simultaneous changes must already satisfy the relationship.
                _ => {}
            }
        }
        Ok(())
    }
}
