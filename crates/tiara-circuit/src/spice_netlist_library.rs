//! Bind physical pads on placed library symbols to explicit SPICE terminals.
use super::{BTreeMap, BTreeSet, Net, Part};
use crate::device_catalogue::Symbol;
use tiara_format_kicad_symbol::simulation::{LegacySubcircuit, assignments};

pub(super) fn excluded(part: &Part) -> bool {
    matches!(
        part.catalogue.as_ref().map(|id| &id.symbol),
        Some(Symbol::Library {
            exclude_from_sim: true,
            ..
        })
    )
}

struct Binding<'a> {
    legacy: Option<LegacySubcircuit<'a>>,
    device: &'a str,
    name: &'a str,
    kind: &'a str,
    params: &'a str,
    pads: BTreeMap<String, &'a str>,
}

impl<'a> Binding<'a> {
    fn read(part: &'a Part) -> Result<Self, String> {
        let Some(Symbol::Library {
            fields,
            numbers,
            exclude_from_sim: false,
            ..
        }) = part.catalogue.as_ref().map(|id| &id.symbol)
        else {
            return Err("Missing active library symbol".into());
        };
        let physical: BTreeSet<_> = numbers.iter().map(String::as_str).collect();
        let placed = part.pins.iter().map(|pin| pin.name.as_str()).chain(
            crate::library_symbol::supplies(part)
                .iter()
                .map(|pin| pin.number.as_str()),
        );
        if physical.len() != numbers.len()
            || placed.clone().count() != numbers.len()
            || placed.collect::<BTreeSet<_>>() != physical
        {
            return Err("Placed pads disagree with symbol pin numbers".into());
        }
        Self::from_fields(fields, numbers)
    }

    fn from_fields(fields: &'a [(String, String)], numbers: &'a [String]) -> Result<Self, String> {
        let physical: BTreeSet<_> = numbers.iter().map(String::as_str).collect();
        if let Some(legacy) = LegacySubcircuit::read(
            fields
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
            &physical,
        )? {
            if physical.len() != numbers.len() {
                return Err("Duplicate physical pads in legacy symbol.".into());
            }
            return Ok(Self {
                device: "SUBCKT",
                name: legacy.name,
                kind: "",
                params: "",
                pads: BTreeMap::new(),
                legacy: Some(legacy),
            });
        }
        let mut sim = BTreeMap::new();
        for (key, value) in fields {
            if key.starts_with("Sim.") && sim.insert(key.as_str(), value.trim()).is_some() {
                return Err(format!("Duplicate simulation field {key}"));
            }
        }
        let field = |key| sim.get(key).copied().unwrap_or_default();
        let device = field("Sim.Device");
        if device.is_empty() {
            return Err("the imported library part has no verified SPICE binding".into());
        }
        for (&key, &value) in &sim {
            let supported = matches!(key, "Sim.Device" | "Sim.Type" | "Sim.Pins" | "Sim.Params")
                || (device == "SUBCKT" && matches!(key, "Sim.Library" | "Sim.Name"));
            if !value.is_empty() && !supported {
                return Err(format!("Unsupported {device} assignment with {key}"));
            }
        }
        let pads = assignments(field("Sim.Pins"), &physical)?;
        if pads.is_empty() || pads.len() != numbers.len() {
            return Err("Sim.Pins must explicitly map every physical pad".into());
        }
        Ok(Self {
            legacy: None,
            device,
            name: field("Sim.Name"),
            kind: field("Sim.Type"),
            params: field("Sim.Params"),
            pads,
        })
    }

    fn ordered(&self, terminals: &[&str]) -> Result<Vec<&'a str>, String> {
        if self.pads.len() != terminals.len() {
            return Err(format!(
                "{} requires {} terminals",
                self.device,
                terminals.len()
            ));
        }
        terminals
            .iter()
            .map(|name| {
                self.pads
                    .get(&name.to_ascii_lowercase())
                    .copied()
                    .ok_or_else(|| format!("Missing Sim.Pins terminal {name}"))
            })
            .collect()
    }
}

#[path = "spice_netlist_semiconductor.rs"]
mod semiconductor;
pub use semiconductor::LocalModel;
#[path = "spice_netlist_local_subcircuit.rs"]
mod subcircuit;
pub use subcircuit::LocalSubcircuit;

fn node<'a>(
    part: &Part,
    pad: &str,
    nets: &[Net],
    numbers: &'a BTreeMap<u32, String>,
) -> Result<&'a str, String> {
    let mut connections = nets.iter().filter(|net| {
        net.pins
            .iter()
            .any(|(id, name)| *id == part.id && name == pad)
    });
    let net = connections
        .next()
        .ok_or_else(|| format!("Unconnected pad {pad}"))?;
    if net.is_a_bus || connections.next().is_some() {
        return Err(format!("Pad {pad} requires one scalar net"));
    }
    numbers
        .get(&net.number)
        .map(String::as_str)
        .ok_or_else(|| format!("Unnumbered pad {pad}"))
}

struct Element<'a> {
    prefix: char,
    pads: Vec<&'a str>,
    model: Option<(String, String)>,
    value: String,
}

struct Params<'a>(BTreeMap<String, &'a str>);

impl Params<'_> {
    fn optional(&mut self, key: &str, unit: &str) -> Result<Option<f64>, String> {
        self.0
            .remove(key)
            .map(|raw| scalar(key, raw, unit))
            .transpose()
    }

    fn principal(&mut self, key: &str, unit: &str, value: &str) -> Result<f64, String> {
        self.optional(key, unit)?
            .map_or_else(|| scalar(key, value, unit), Ok)
    }

    fn required(&mut self, key: &str, unit: &str) -> Result<f64, String> {
        self.optional(key, unit)?
            .ok_or_else(|| format!("Missing Sim.Params parameter {key}"))
    }

    fn sine(&mut self, unit: &str) -> Result<String, String> {
        let offset = self.optional("dc", unit)?.unwrap_or_default();
        let amplitude = self.required("ampl", unit)?;
        let frequency = self.required("f", "Hz")?;
        let delay = self.optional("td", "s")?.unwrap_or_default();
        let damping = self.optional("theta", "")?.unwrap_or_default();
        let phase = self.optional("phase", "°")?.unwrap_or_default();
        if frequency <= 0.0
            || delay < 0.0
            || damping < 0.0
            || !(offset.abs() + amplitude.abs()).is_finite()
        {
            return Err("Invalid SIN frequency, timing or amplitude".into());
        }
        Ok(format!(
            "DC {offset:e} SIN({offset:e} {amplitude:e} {frequency:e} {delay:e} {damping:e} {phase:e})"
        ))
    }

    fn pulse(&mut self, unit: &str) -> Result<String, String> {
        let low = self.required("y1", unit)?;
        let high = self.required("y2", unit)?;
        let delay = self.optional("td", "s")?.unwrap_or_default();
        let rise = self.required("tr", "s")?;
        let fall = self.required("tf", "s")?;
        let width = self.required("tw", "s")?;
        let period = self.required("per", "s")?;
        let duration = rise + width + fall;
        if delay < 0.0
            || rise < 0.0
            || fall < 0.0
            || width < 0.0
            || period <= 0.0
            || !(delay + period).is_finite()
            || !duration.is_finite()
            || duration - period > 4.0 * f64::EPSILON * duration
        {
            return Err("Invalid PULSE timing or period".into());
        }
        Ok(format!(
            "PULSE({low:e} {high:e} {delay:e} {rise:e} {fall:e} {width:e} {period:e})"
        ))
    }

    fn exponential(&mut self, unit: &str) -> Result<String, String> {
        let low = self.required("y1", unit)?;
        let high = self.required("y2", unit)?;
        let start = self.required("td1", "s")?;
        let rise = self.required("tau1", "s")?;
        let stop = self.required("td2", "s")?;
        let fall = self.required("tau2", "s")?;
        if start < 0.0 || stop < start || rise <= 0.0 || fall <= 0.0 || !(high - low).is_finite() {
            return Err("Invalid EXP delays, levels or time constants".into());
        }
        Ok(format!(
            "EXP({low:e} {high:e} {start:e} {rise:e} {stop:e} {fall:e})"
        ))
    }

    fn pwl(&mut self, unit: &str) -> Result<String, String> {
        use std::fmt::Write;
        let mut words = self
            .0
            .remove("pwl")
            .ok_or("Missing PWL time/value pairs")?
            .split_whitespace();
        let mut result = String::from("PWL(");
        let mut last = None;
        while let Some(time) = words.next() {
            let time = scalar("pwl time", time, "s")?;
            let level = scalar("pwl level", words.next().ok_or("Unpaired PWL time")?, unit)?;
            if time < 0.0 || last.is_some_and(|t| t >= time) {
                return Err("PWL times must increase from a nonnegative start".into());
            }
            if last.is_some() {
                result.push(' ');
            }
            let _ = write!(result, "{time:e} {level:e}");
            last = Some(time);
        }
        if last.is_none() {
            return Err("Empty PWL data".into());
        }
        result.push(')');
        Ok(result)
    }

    fn source(&mut self, kind: &str, unit: &str, value: &str) -> Result<String, String> {
        use std::fmt::Write;
        let mut source = match kind {
            "DC" => format!("DC {:e}", self.principal("dc", unit, value)?),
            "SIN" => self.sine(unit)?,
            "EXP" => self.exponential(unit)?,
            "PULSE" => self.pulse(unit)?,
            "PWL" => self.pwl(unit)?,
            _ => return Err(format!("Unsupported source Sim.Type {kind}")),
        };
        if !matches!(kind, "DC" | "SIN")
            && let Some(dc) = self.optional("dc", unit)?
        {
            source = format!("DC {dc:e} {source}");
        }
        if let Some(ac) = self.optional("ac", unit)? {
            let phase = self.optional("ph", "°")?.unwrap_or_default();
            if ac < 0.0 {
                return Err("Negative AC magnitude".into());
            }
            let _ = write!(source, " AC {ac:e} {phase:e}");
        } else if kind == "DC" {
            // TIARA otherwise reuses a scalar DC level as a small-signal drive.
            source.push_str(" AC 0");
        }
        Ok(source)
    }
}

fn scalar(key: &str, text: &str, unit: &str) -> Result<f64, String> {
    tiara_format_kicad_symbol::simulation::number(text, unit)
        .ok_or_else(|| format!("Invalid numeric {key} value"))
}

fn controlled<'a>(binding: &Binding<'a>, mut params: Params<'_>) -> Result<Element<'a>, String> {
    let prefix = match params.0.remove("type") {
        Some("E") => 'E',
        Some("G") => 'G',
        Some(other) => return Err(format!("Unsupported raw SPICE device {other}")),
        None => return Err("Missing raw SPICE device type".into()),
    };
    let gain = params
        .0
        .remove("model")
        .ok_or("Missing controlled source gain")?;
    if !binding.kind.is_empty() || !params.0.is_empty() {
        return Err(format!("Unsupported {prefix} source parameters"));
    }
    let numeric = tiara_format_kicad_symbol::simulation::gain(gain)
        .ok_or("Invalid controlled source gain")?;
    Ok(Element {
        prefix,
        pads: binding.ordered(&["1", "2", "3", "4"])?,
        value: format!("{numeric:e}"),
        model: None,
    })
}

fn element(part: &Part) -> Result<Element<'_>, String> {
    let binding = Binding::read(part)?;
    let mut params = Params(tiara_format_kicad_symbol::simulation::parameters(
        binding.params,
    )?);
    let prefix = match binding.device {
        "R" => 'R',
        "L" => 'L',
        "C" => 'C',
        "I" => 'I',
        "V" => 'V',
        "SPICE" => return controlled(&binding, params),
        "SUBCKT" => return Err("Bind a local SPICE subcircuit before simulation.".into()),
        _ => return semiconductor::element(&binding, params, part.id.number()),
    };
    let pads = binding.ordered(&["+", "-"])?;
    let value = match prefix {
        'I' | 'V' => params.source(
            binding.kind,
            if prefix == 'V' { "V" } else { "A" },
            &part.value,
        )?,
        _ if binding.kind.is_empty() => {
            let (key, unit) = match prefix {
                'R' => ("r", "Ω"),
                'L' => ("l", "H"),
                _ => ("c", "F"),
            };
            let amount = params.principal(key, unit, &part.value)?;
            if amount <= 0.0 {
                return Err(format!("{prefix} requires a positive value"));
            }
            format!("{amount:e}")
        }
        _ => return Err(format!("Unsupported {prefix} Sim.Type {}", binding.kind)),
    };
    if let Some((key, _)) = params.0.first_key_value() {
        return Err(format!("Unsupported {prefix} parameter {key}"));
    }
    Ok(Element {
        prefix,
        pads,
        value,
        model: None,
    })
}

pub(super) fn target(part: &Part, allowed: &[char]) -> Option<String> {
    let prefix = element(part).ok()?.prefix;
    allowed
        .contains(&prefix)
        .then(|| super::native::reference(part, prefix))
}

pub(super) struct Card {
    pub line: String,
    pub model: Option<(String, String)>,
}

pub(super) fn card(
    part: &Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    names: &mut BTreeSet<String>,
) -> Result<Card, String> {
    let Element {
        prefix,
        pads,
        value,
        model,
    } = element(part)?;
    let nodes = pads
        .into_iter()
        .map(|pad| node(part, pad, nets, numbers))
        .collect::<Result<Vec<_>, _>>()?;
    let name = super::native::reference(part, prefix);
    if !names.insert(name.to_ascii_uppercase()) {
        return Err(format!("SPICE reference {name} is already in use"));
    }
    Ok(Card {
        line: format!("{name} {} {value}", nodes.join(" ")),
        model,
    })
}

#[cfg(test)]
#[path = "spice_netlist_library_tests.rs"]
mod tests;
