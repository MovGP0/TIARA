use std::collections::{BTreeMap, btree_map::Entry};

use super::{Circuit, Error, Part, TransientHistory, ends_of};
use crate::spice_netlist::GROUND;

#[derive(Debug, Clone, PartialEq)]
pub struct VoltagePreset {
    pub(crate) name: String,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) volts: f64,
}

impl VoltagePreset {
    pub(crate) fn read(words: &[&str], line: &str, directive: &str) -> Result<Option<Self>, Error> {
        if words
            .first()
            .is_none_or(|word| !word.eq_ignore_ascii_case(directive))
        {
            return Ok(None);
        }
        let [_, name, from, to, volts] = words else {
            return Err(Error::Unreadable(line.to_owned()));
        };
        let volts = crate::expression::evaluate(volts)
            .ok()
            .filter(|value| value.is_finite())
            .ok_or_else(|| Error::Unreadable(format!("{name}: invalid startup voltage")))?;
        Ok(Some(Self {
            name: (*name).to_owned(),
            from: (*from).to_owned(),
            to: (*to).to_owned(),
            volts,
        }))
    }

    pub(crate) fn normalize_spice_nodes(&mut self) {
        for node in [&mut self.from, &mut self.to] {
            if node.eq_ignore_ascii_case("GND") {
                *node = GROUND.into();
            } else {
                node.make_ascii_uppercase();
            }
        }
    }
}

/// Independent constraints for a temporary startup solve. Edge values give
/// the difference between adjacent node voltages.
#[derive(Default)]
pub struct VoltageForest<'a> {
    edges: BTreeMap<&'a str, Vec<(&'a str, f64)>>,
}

impl<'a> VoltageForest<'a> {
    pub(crate) fn independent(
        presets: &'a [VoltagePreset],
    ) -> Result<Vec<&'a VoltagePreset>, Error> {
        let mut forest = Self::default();
        let mut independent = Vec::new();
        for preset in presets {
            if forest.add(&preset.from, &preset.to, preset.volts, &preset.name)? {
                independent.push(preset);
            }
        }
        Ok(independent)
    }

    pub(crate) fn add(
        &mut self,
        from: &'a str,
        to: &'a str,
        volts: f64,
        label: &str,
    ) -> Result<bool, Error> {
        let existing = if from == to {
            Some(0.0)
        } else if self.edges.contains_key(from) && self.edges.contains_key(to) {
            self.difference(from, to)?
        } else {
            None
        };
        if let Some(existing) = existing {
            let tolerance = 8.0 * f64::EPSILON * existing.abs().max(volts.abs()).max(1.0);
            if (existing - volts).abs() > tolerance {
                return Err(Error::ConflictingPresets(format!(
                    "{label}: initial voltage {volts} V across {from} and {to} conflicts with {existing} V imposed by the other startup constraints."
                )));
            }
            return Ok(false);
        }
        self.edges.entry(to).or_default().push((from, volts));
        self.edges.entry(from).or_default().push((to, -volts));
        Ok(true)
    }

    pub(super) fn difference(&self, from: &'a str, to: &'a str) -> Result<Option<f64>, Error> {
        Ok(self.offsets_from(to)?.get(from).copied())
    }

    fn offsets_from(&self, root: &'a str) -> Result<BTreeMap<&'a str, f64>, Error> {
        let mut offsets = BTreeMap::new();
        let mut pending = vec![(root, 0.0)];
        while let Some((node, offset)) = pending.pop() {
            if let Entry::Vacant(slot) = offsets.entry(node) {
                slot.insert(offset);
                for &(next, volts) in self.edges.get(node).into_iter().flatten() {
                    let value = offset + volts;
                    if !value.is_finite() {
                        return Err(Error::DoesNotSettle);
                    }
                    pending.push((next, value));
                }
            }
        }
        Ok(offsets)
    }

    pub(crate) fn marked_voltages(
        &self,
        presets: &'a [VoltagePreset],
    ) -> Result<BTreeMap<&'a str, f64>, Error> {
        // A floating preset's negative terminal supplies the reference if
        // ground and the preceding presets supply no reference for its nodes.
        let grounded = self.offsets_from(GROUND)?;
        let mut volts = if presets
            .iter()
            .any(|preset| grounded.contains_key(preset.to.as_str()))
        {
            grounded
        } else {
            BTreeMap::new()
        };
        for preset in presets {
            if !volts.contains_key(preset.to.as_str()) {
                volts.extend(self.offsets_from(&preset.to)?);
            }
        }
        Ok(volts)
    }

    pub(super) fn append_presets(
        &mut self,
        presets: &'a [VoltagePreset],
        parts: &mut Vec<Part>,
    ) -> Result<(), Error> {
        for preset in presets {
            if self.add(&preset.from, &preset.to, preset.volts, &preset.name)? {
                parts.push(Part::Voltage {
                    from: preset.from.clone(),
                    to: preset.to.clone(),
                    volts: preset.volts,
                });
            }
        }
        Ok(())
    }

    pub(super) fn include_circuit_sources(
        &mut self,
        parts: &'a [Part],
        operating_point: bool,
    ) -> Result<(), Error> {
        for part in parts {
            match part {
                Part::Voltage { from, to, volts } => {
                    self.add(from, to, *volts, "voltage source")?;
                }
                Part::Inductor { from, to, .. } if operating_point => {
                    self.add(from, to, 0.0, "operating-point inductor")?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// A voltage fixed by ideal PWL sources is linear between breakpoints.
/// Mark only capacitors constrained by those sources or fixed supplies.
pub(super) fn ramp_capacitors(
    circuit: &Circuit,
) -> Result<std::collections::BTreeSet<usize>, Error> {
    use super::Waveform;
    let mut result = std::collections::BTreeSet::new();
    if circuit.drives.is_empty() {
        return Ok(result);
    }
    let mut sources = VoltageForest::default();
    let mut ramp = false;
    for (i, part) in circuit.parts.iter().enumerate() {
        let Part::Voltage { from, to, .. } = part else {
            continue;
        };
        if let Ok(index) = circuit.drives.binary_search_by_key(&i, |(part, _)| *part) {
            if !matches!(
                circuit.drives[index].1,
                Waveform::Pwl(_) | Waveform::RepeatingPwl { .. } | Waveform::Periodic(_)
            ) {
                continue;
            }
            ramp = true;
        }
        // Only connectivity matters. Simulated voltages can change with time.
        sources.add(from, to, 0., "source")?;
    }
    if ramp {
        for (i, part) in circuit.parts.iter().enumerate() {
            if let Part::Capacitor { from, to, .. } = part
                && sources.edges.contains_key(from.as_str())
                && sources.edges.contains_key(to.as_str())
                && sources.offsets_from(from)?.contains_key(to.as_str())
            {
                result.insert(i);
            }
        }
    }
    Ok(result)
}

pub(super) fn seed_marked_capacitors(
    circuit: &Circuit,
    history: &mut TransientHistory,
) -> Result<(), Error> {
    let presets = &circuit.voltage_presets;
    if presets.is_empty() {
        return Ok(());
    }
    let mut forest = VoltageForest::default();
    for preset in presets {
        forest.add(&preset.from, &preset.to, preset.volts, &preset.name)?;
    }
    for preset in &circuit.saved_storage {
        let part = &circuit.parts[preset.part];
        if matches!(part, Part::Capacitor { .. }) {
            let [from, to] = ends_of(part);
            forest.add(from, to, preset.value, &preset.name)?;
        }
    }
    let volts = forest.marked_voltages(presets)?;
    for (index, part) in circuit.parts.iter().enumerate() {
        if matches!(part, Part::Capacitor { .. }) {
            let [from, to] = ends_of(part);
            if volts.contains_key(from) || volts.contains_key(to) {
                let difference =
                    volts.get(from).copied().unwrap_or(0.0) - volts.get(to).copied().unwrap_or(0.0);
                if !difference.is_finite() {
                    return Err(Error::DoesNotSettle);
                }
                history.seed(index, difference);
            }
        }
    }
    Ok(())
}
