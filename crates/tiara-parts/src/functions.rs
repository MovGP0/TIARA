//! Pin functions affect the electrical role and presentation, never the pad ID.
use crate::Terminal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinFunction {
    pub name: String,
    pub electrical: String,
    pub shape: String,
}

pub fn is_default<T: Default + PartialEq>(index: &T) -> bool {
    *index == T::default()
}

impl PinFunction {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.name.len() <= 1024
            && !self.name.chars().any(char::is_control)
            && matches!(
                self.electrical.as_str(),
                "input"
                    | "output"
                    | "bidirectional"
                    | "tri_state"
                    | "passive"
                    | "free"
                    | "unspecified"
                    | "power_in"
                    | "power_out"
                    | "open_collector"
                    | "open_emitter"
                    | "no_connect"
            )
            && matches!(
                self.shape.as_str(),
                "line"
                    | "inverted"
                    | "clock"
                    | "inverted_clock"
                    | "input_low"
                    | "clock_low"
                    | "output_low"
                    | "edge_clock_high"
                    | "non_logic"
            )
    }
}

// An explicit bond may name the second output pad as a feedback tap.
// Both the polarity and optional channel number must match.
fn feedback_copy(output: &str, tap: &str) -> bool {
    fn channel<'a>(name: &'a str, stem: &str) -> Option<&'a str> {
        name.strip_prefix(stem).filter(|number| {
            number.is_empty()
                || (!number.starts_with('0') && number.bytes().all(|b| b.is_ascii_digit()))
        })
    }
    [("+OUT", "+FB"), ("-OUT", "-FB")]
        .into_iter()
        .any(|(driver, feedback)| {
            channel(output, driver).is_some_and(|number| channel(tap, feedback) == Some(number))
        })
}

impl Terminal {
    /// ERC uses the first pad of a permanent connection as its logical endpoint.
    /// A feedback tap may be classified as input or I/O in the pin table.
    /// A second lead of one output can be a named passive copy.
    #[must_use]
    pub fn can_bond_to(&self, first: &Self) -> bool {
        if self.hidden || !self.functions.is_empty() {
            return false;
        }
        match first.electrical.as_str() {
            "output" | "tri_state" | "power_out"
                if self.electrical == "passive" && self.number != first.number =>
            {
                (self.name == first.name && !matches!(self.name.trim(), "" | "~"))
                    || (first.electrical == "output" && feedback_copy(&first.name, &self.name))
            }
            "output" | "tri_state" if self.number != first.number => {
                matches!(self.electrical.as_str(), "input" | "bidirectional")
            }
            // An explicit bond may join a shared rail to a unit's reference
            // tap or a common exposed pad that can be left unsoldered.
            "power_in" if first.unit == 0 && first.style == 0 && self.style == 0 => {
                self.electrical == "power_in"
                    || (self.electrical == "passive" && (self.unit != 0 || self.name == "EP"))
            }
            // A package can expose both ends of a conductor that must stay
            // unused. Neither end may alias a usable signal or supply.
            // A power rail may have several physical leads but only one driver.
            "power_out" => self.number == first.number && self.electrical == "power_out",
            role @ ("output" | "tri_state" | "passive" | "power_in" | "no_connect") => {
                self.electrical == role
            }
            _ => false,
        }
    }

    /// A saved selection must match the effective fields used by the renderer.
    #[must_use]
    pub fn valid_function(&self) -> bool {
        if self.functions.is_empty() {
            return self.function == 0;
        }
        (2..=257).contains(&self.functions.len())
            && self.functions.iter().all(PinFunction::valid)
            && self.functions[1..]
                .iter()
                .all(|f| !f.name.trim().is_empty())
            && self
                .functions
                .get(usize::from(self.function))
                .is_some_and(|f| {
                    self.name == f.name && self.electrical == f.electrical && self.shape == f.shape
                })
    }
}

/// Apply a choice from the embedded library to one visible endpoint.
/// The caller supplies one validated unit, with all stack members.
///
/// # Errors
/// Rejects unavailable choices and changes that would invalidate a stack.
pub fn select_function(
    pins: &mut [Terminal],
    number: &str,
    choice: u16,
) -> Result<(), &'static str> {
    let index = pins
        .iter()
        .position(|p| !p.hidden && p.number == number)
        .ok_or("Unknown or hidden physical pin.")?;
    let pin = &pins[index];
    let position = pin.position_nm;
    let function = pin
        .functions
        .get(usize::from(choice))
        .ok_or("Unknown pin function.")?;
    let companion = |p: &Terminal| p.hidden && p.position_nm == position;
    if pins.iter().any(companion)
        && (function.electrical == "no_connect"
            || function.name.trim().is_empty()
            || function.name == "~"
            || pins.iter().any(|p| companion(p) && !p.functions.is_empty()))
    {
        return Err("That function cannot be applied to a shared connection.");
    }
    let function = function.clone();
    for pad in pins.iter_mut().filter(|p| companion(p)) {
        pad.name.clone_from(&function.name);
    }
    let pin = &mut pins[index];
    pin.name = function.name;
    pin.electrical = function.electrical;
    pin.shape = function.shape;
    pin.function = choice;
    Ok(())
}
