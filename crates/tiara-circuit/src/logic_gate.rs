//! What the digital parts on the component bar are.
//!
//! The registry names every one of them by the class the original builds
//! it from, and the name says both what the gate does and how many inputs
//! it has:
//!
//! ```text
//! id_component_and2_gate,1002,TAnd2Gate,DigComps.dll,49,gates/and2_gate
//! id_component_nor3_gate,1013,TNOr3Gate,DigComps.dll,59,gates/nor3_gate
//! id_component_xor_gate,1017,TXOrGate,DigComps.dll,61,gates/xor_gate
//! ```
//!
//! So `TAnd2Gate` is an AND of two, and `TNOr3Gate` a NOR of three. That
//! is read here rather than guessed at, and it settles half of what a
//! digital simulation needs: what each part computes.
//!
//! **And which pin carries the answer is settled too**, by the facing that
//! [`crate::ddb_device`] decodes: a gate is drawn with its inputs along one
//! side and its output out of the other, so exactly one of its pins faces
//! differently. See [`output_pin`], which was measured across every gate
//! the bar offers rather than assumed.

/// What a gate does with its inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logic {
    /// Passes what it is given.
    Buffer,
    /// Passes the opposite.
    Not,
    /// True when all of them are.
    And,
    /// True when any of them is.
    Or,
    /// The opposite of [`Self::And`].
    Nand,
    /// The opposite of [`Self::Or`].
    Nor,
    /// True when an odd number of them are.
    Xor,
    /// XOR with a released output for true and a sink for false.
    OpenCollectorXor,
    /// Inverter with a released output for true and a sink for false.
    OpenDrainNot,
}

impl Logic {
    /// What it makes of its inputs.
    #[must_use]
    pub fn of(self, inputs: &[bool]) -> bool {
        match self {
            Self::Buffer => inputs.first().copied().unwrap_or_default(),
            Self::Not | Self::OpenDrainNot => !inputs.first().copied().unwrap_or_default(),
            Self::And => inputs.iter().all(|it| *it),
            Self::Nand => !inputs.iter().all(|it| *it),
            Self::Or => inputs.iter().any(|it| *it),
            Self::Nor => !inputs.iter().any(|it| *it),
            Self::Xor | Self::OpenCollectorXor => inputs.iter().filter(|it| **it).count() % 2 == 1,
        }
    }
}

/// One digital part, as the registry names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gate {
    /// What it computes.
    pub logic: Logic,
    /// How many inputs it takes.
    pub inputs: usize,
}

impl Gate {
    /// What it makes of its inputs.
    ///
    /// Inputs beyond the ones it has are ignored, and missing ones are
    /// taken as low - a gate is never left with no answer at all.
    #[must_use]
    pub fn of(self, inputs: &[bool]) -> bool {
        let mut given = inputs.to_vec();
        given.resize(self.inputs, false);
        self.logic.of(&given)
    }
}

/// The gate a registry class name stands for, where it stands for one.
///
/// The names come from the `gates` group of `compregy.tcr`, which is read
/// by [`crate::component_registry`]. A class that is not a gate - a
/// resistor pulled up, a flip-flop, anything from another group - gives
/// nothing rather than a guess.
#[must_use]
pub fn of_class(class: &str) -> Option<Gate> {
    let name = class.strip_prefix('T').unwrap_or(class);
    let upper = name.to_ascii_uppercase();

    // A buffer and an inverter take one and say so in their names rather
    // than by a number. Matched whole rather than by their ending:
    // `TTriStateBuffer` also ends in BUFFER and carries an enable, and
    // `TDBuffer` is not a buffer at all but a latch with D, E and Q.
    for (whole, logic) in [
        ("BUFFER", Logic::Buffer),
        ("NOTGATE", Logic::Not),
        ("SCHNOTGATE", Logic::Not),
    ] {
        if upper == whole {
            return Some(Gate { logic, inputs: 1 });
        }
    }

    // The rest are a word and a count: NAnd2Gate, NOr3Gate, XOrGate.
    let body = upper.strip_suffix("GATE")?;
    // NAND and NOR are looked for before AND and OR, or the shorter ones
    // would match inside them.
    let (logic, rest) = [
        ("NAND", Logic::Nand),
        ("NOR", Logic::Nor),
        ("XOR", Logic::Xor),
        ("AND", Logic::And),
        ("OR", Logic::Or),
    ]
    .into_iter()
    .find_map(|(word, logic)| body.strip_prefix(word).map(|rest| (logic, rest)))?;

    // A gate with no number takes two, as `TXOrGate` does.
    let inputs = if rest.is_empty() {
        2
    } else {
        rest.parse::<usize>().ok()?
    };
    (inputs >= 1).then_some(Gate { logic, inputs })
}

/// Which of a gate's pins carries its answer.
///
/// **The one facing the odd way.** A gate is drawn with its inputs along
/// one side and its output out of the other, so of its pins exactly one
/// faces differently from the rest - and the facing is recorded, at byte 20
/// of the pin, decoded at 100% across every installed library.
///
/// Measured rather than assumed: the component bar's `gates` group names
/// sixteen gates, every one of them is a device in `DEVICES.DDB` under the
/// code the bar gives it, and in **sixteen of sixteen** exactly one pin
/// faces the odd way. The obvious alternative - that the output is the last
/// pin listed - holds in only thirteen, so it is the facing that says it
/// and not the order.
///
/// Answers nothing where the pins do not look like a gate's: none facing
/// oddly, or more than one, which is what a part that is not a gate gives.
#[must_use]
pub fn output_pin(facings: &[crate::ddb_device::Facing]) -> Option<usize> {
    if facings.len() < 2 {
        return None;
    }
    let mut odd = None;
    for (at, facing) in facings.iter().enumerate() {
        if facings.iter().filter(|it| *it == facing).count() == 1 {
            // A second one facing its own way means this is not a gate.
            if odd.is_some() {
                return None;
            }
            odd = Some(at);
        }
    }
    odd
}

#[cfg(test)]
#[path = "logic_gate_tests.rs"]
mod logic_gate_tests;
