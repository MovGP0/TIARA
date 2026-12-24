//! Resolve one physical pin before handing any model to a simulator.
use super::{Component, Library, Model, ModelSelector, Package, Pin, TypMinMax};
use std::io;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    Typical,
    Minimum,
    Maximum,
}

impl Corner {
    /// Select the column as supplied, even when the values are not sorted.
    #[must_use]
    pub const fn value(self, values: TypMinMax) -> f64 {
        match self {
            Self::Typical => values.typical,
            Self::Minimum => values.minimum,
            Self::Maximum => values.maximum,
        }
    }
}

/// Lumped pin and package values in SI units, after inheritance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parasitics {
    pub resistance: f64,
    pub inductance: f64,
    pub capacitance: f64,
}

#[derive(Debug)]
#[non_exhaustive]
pub struct SelectedPin<'a> {
    pub component: &'a Component,
    pub pin: &'a Pin,
    pub model: &'a Model,
    pub corner: Corner,
    pub parasitics: Parasitics,
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn unique<T>(mut matches: impl Iterator<Item = T>, kind: &str, name: &str) -> io::Result<T> {
    let found = matches
        .next()
        .ok_or_else(|| invalid(format!("Unknown IBIS {kind} {name}.")))?;
    if matches.next().is_some() {
        return Err(invalid(format!("Ambiguous IBIS {kind} {name}.")));
    }
    Ok(found)
}

fn check_name(name: &str) -> io::Result<()> {
    if ["GND", "POWER", "NC"]
        .iter()
        .any(|key| name.eq_ignore_ascii_case(key))
    {
        return Err(invalid(format!("Reserved IBIS pin model {name}.")));
    }
    Ok(())
}

impl ModelSelector {
    fn choice<'a>(&self, requested: Option<&'a str>) -> io::Result<&'a str> {
        let name = requested
            .ok_or_else(|| invalid(format!("Choose a model from IBIS selector {}.", self.name)))?;
        unique(
            self.choices.iter().filter(|(key, _)| key == name),
            "selector choice",
            name,
        )?;
        check_name(name)?;
        Ok(name)
    }
}

impl Library {
    fn pin_model(&self, pin: &Pin, requested: Option<&str>) -> io::Result<&Model> {
        let target = pin.model.as_str();
        check_name(target)?;
        let mut selectors = self
            .selectors
            .iter()
            .filter(|s| s.name == target)
            .peekable();
        let name = if selectors.peek().is_some() {
            let selector = unique(selectors, "selector", target)?;
            if self.models.iter().any(|m| m.name == target) {
                return Err(invalid(format!(
                    "IBIS {target} names both a model and a selector."
                )));
            }
            let choice = selector.choice(requested)?;
            if self.selectors.iter().any(|s| s.name == choice) {
                return Err(invalid(format!(
                    "IBIS selector {target} refers to selector {choice}."
                )));
            }
            choice
        } else {
            if requested.is_some_and(|name| name != target) {
                return Err(invalid(format!(
                    "IBIS pin {} requires model {target}.",
                    pin.name
                )));
            }
            target
        };
        unique(self.models.iter().filter(|m| m.name == name), "model", name)
    }

    /// Resolve by component and physical pin, never by a potentially shared
    /// signal label. A selector requires an explicit model from its own list.
    ///
    /// # Errors
    /// Rejects missing or ambiguous names, reserved pins, unrelated models
    /// and package values that cannot be resolved at the requested corner.
    pub fn select_pin(
        &self,
        component: &str,
        pin: &str,
        model: Option<&str>,
        corner: Corner,
    ) -> io::Result<SelectedPin<'_>> {
        let component = unique(
            self.components.iter().filter(|c| c.name == component),
            "component",
            component,
        )?;
        let pin = unique(component.pins.iter().filter(|p| p.name == pin), "pin", pin)?;
        let model = self.pin_model(pin, model)?;
        let parasitics = Parasitics::resolve(component.package.as_ref(), pin, corner)?;
        Ok(SelectedPin {
            component,
            pin,
            model,
            corner,
            parasitics,
        })
    }
}

impl Parasitics {
    fn resolve(package: Option<&Package>, pin: &Pin, corner: Corner) -> io::Result<Self> {
        if let Some(pkg) = package.filter(|p| !p.name.is_empty()) {
            return Err(invalid(format!(
                "Unsupported IBIS package model {}.",
                pkg.name
            )));
        }
        let field = |key: &str, local: Option<f64>| {
            let value = if let Some(value) = local {
                value
            } else {
                let rows = package
                    .into_iter()
                    .flat_map(|p| &p.parasitics)
                    .filter(|p| p.name.eq_ignore_ascii_case(key));
                let values = unique(rows, "package parameter", key)?.value;
                match corner {
                    Corner::Typical => Some(values.typical),
                    Corner::Minimum => values.minimum,
                    Corner::Maximum => values.maximum,
                }
                .ok_or_else(|| {
                    invalid(format!(
                        "No {corner:?} IBIS value for {key} on pin {}.",
                        pin.name
                    ))
                })?
            };
            if !value.is_finite() || value < 0.0 {
                return Err(invalid(format!(
                    "Invalid IBIS {key} value on pin {}.",
                    pin.name
                )));
            }
            Ok(value)
        };
        Ok(Self {
            resistance: field("R_pkg", pin.parasitics.resistance)?,
            inductance: field("L_pkg", pin.parasitics.inductance)?,
            capacitance: field("C_pkg", pin.parasitics.capacitance)?,
        })
    }
}

#[cfg(test)]
mod tests;
