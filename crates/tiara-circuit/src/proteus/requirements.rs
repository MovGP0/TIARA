//! Unbound external models. Pin order comes from SPICEPINS when present,
//! while package numbers and electrical nets come from the component cache.
use super::{Connection, Device};
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_pdsprj::{ModelReference, Schematic};

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub enum ModelSource<'a> {
    Proteus { name: &'a str, kind: &'a str },
    Spice { name: &'a str, library: &'a str },
}

pub struct ModelGroup<'a> {
    pub source: ModelSource<'a>,
    pub units: Vec<ModelUnit<'a>>,
}

pub struct ModelUnit<'a> {
    pub device: usize,
    pub package: &'a str,
    pub primitive: (&'a str, &'a str),
    pub declared_order: bool,
    pub pins: Vec<ModelPin<'a>>,
}

pub struct ModelPin<'a> {
    pub role: &'a str,
    /// Index into the device cache, absent for unmatched or ambiguous terminals.
    pub contact: Option<usize>,
    pub shared: bool,
}

fn ordered<'a>(pins: &[Connection<'a>], order: Option<Vec<&'a str>>) -> Vec<ModelPin<'a>> {
    let Some(roles) = order else {
        return pins
            .iter()
            .enumerate()
            .map(|(i, p)| ModelPin {
                role: p.name,
                contact: Some(i),
                shared: false,
            })
            .collect();
    };
    roles
        .into_iter()
        .map(|role| {
            let mut matching = pins.iter().enumerate().filter(|(_, p)| p.name == role);
            let contact = matching
                .next()
                .map(|(i, _)| i)
                .filter(|_| matching.next().is_none());
            ModelPin {
                role,
                contact,
                shared: false,
            }
        })
        .collect()
}

fn base(reference: &str) -> Option<&str> {
    let (name, unit) = reference.split_once(':')?;
    (!name.is_empty()
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && unit.len() == 1
        && unit.as_bytes()[0].is_ascii_uppercase())
    .then_some(name)
}

pub(super) const UNBOUND: &str = "External model required";

fn issue(unit: &ModelUnit<'_>, d: &Device<'_>) -> &'static str {
    let mut names = BTreeSet::new();
    let mut numbers = BTreeSet::new();
    if unit.pins.is_empty()
        || unit.pins.len() != d.pins.len()
        || unit.pins.iter().any(|p| p.contact.is_none())
        || d.pins.iter().any(|p| {
            p.name.is_empty()
                || p.number.is_empty()
                || !names.insert(p.name)
                || !numbers.insert(p.number)
        })
    {
        return "Missing or ambiguous model terminals";
    }
    if d.pins.iter().any(|p| p.net.is_none()) {
        return "Unconnected model terminal";
    }
    if d.pins
        .iter()
        .find(|p| p.name == "V+")
        .is_some_and(|p| d.pins.iter().any(|q| q.name == "V-" && p.net == q.net))
    {
        return "Model supply pins share a net";
    }
    if d.reference.is_empty()
        || (base(d.reference).is_none()
            && d.reference
                .bytes()
                .any(|b| !b.is_ascii_alphanumeric() && b != b'_'))
    {
        return "Missing or unsupported reference";
    }
    UNBOUND
}

// Shared package pins must agree on role, number and resolved net. A common
// signal alone does not establish a shared physical pin.
fn shared(group: &mut ModelGroup<'_>, devices: &mut [Device<'_>]) {
    struct Usage<'a> {
        unit: usize,
        pin: usize,
        reference: &'a str,
        role: &'a str,
        net: Option<usize>,
        device: &'a str,
        package: &'a str,
    }
    let mut uses = BTreeMap::new();
    for (i, u) in group.units.iter().enumerate() {
        let d = &devices[u.device];
        let Some(root) = base(d.reference) else {
            continue;
        };
        for (j, pin) in u.pins.iter().enumerate() {
            let Some(k) = pin.contact else { continue };
            let p = &d.pins[k];
            if !p.number.is_empty() {
                uses.entry((root, p.number))
                    .or_insert_with(Vec::new)
                    .push(Usage {
                        unit: i,
                        pin: j,
                        reference: d.reference,
                        role: p.name,
                        net: p.net,
                        device: d.device,
                        package: u.package,
                    });
            }
        }
    }
    for contacts in uses.values().filter(|v| v.len() > 1) {
        let first = &contacts[0];
        let mut units = BTreeSet::new();
        let agrees = first.net.is_some()
            && !first.role.is_empty()
            && contacts.iter().all(|other| {
                units.insert(other.reference)
                    && first.role == other.role
                    && first.net == other.net
                    && first.device == other.device
                    && first.package == other.package
            });
        for contact in contacts {
            let u = &mut group.units[contact.unit];
            u.pins[contact.pin].shared = agrees;
            if !agrees {
                devices[u.device].model = Err("Conflicting shared package pin");
            }
        }
    }
}

pub(super) fn review<'a>(source: &'a Schematic, devices: &mut [Device<'a>]) -> Vec<ModelGroup<'a>> {
    let mut groups = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (device, (part, d)) in source.components.iter().zip(devices.iter_mut()).enumerate() {
        let unique = seen.insert(d.reference.to_ascii_uppercase());
        let r = match part.analog_reference() {
            Ok(None) => continue,
            Err(_) => {
                d.model = Err("Ambiguous or unsupported external model declaration");
                continue;
            }
            Ok(Some(r)) => r,
        };
        let (key, order) = match r.model {
            ModelReference::Model { name, kind } => (ModelSource::Proteus { name, kind }, None),
            ModelReference::Spice {
                model,
                library,
                pins,
            } => (
                ModelSource::Spice {
                    name: model,
                    library,
                },
                pins,
            ),
        };
        let unit = ModelUnit {
            device,
            package: r.package,
            primitive: r.primitive,
            declared_order: order.is_some(),
            pins: ordered(&d.pins, order),
        };
        d.model = Err(if !unique {
            "Repeated reference"
        } else if matches!(&d.pins[..],[a,b] if a.net.is_some() && a.net==b.net) {
            "Both pins share a net"
        } else {
            issue(&unit, d)
        });
        groups
            .entry(key)
            .or_insert_with(|| ModelGroup {
                source: key,
                units: vec![],
            })
            .units
            .push(unit);
    }
    groups
        .into_values()
        .map(|mut group| {
            shared(&mut group, devices);
            group
        })
        .collect()
}
