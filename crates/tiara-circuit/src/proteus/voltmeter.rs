//! The native probe is ideal. A finite input resistance is a second,
//! independently editable stock component across the same two nets.
use super::{Device, native::nominal};
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_pdsprj::{Component, Schematic};

pub struct Meter<'a> {
    pub name: String,
    /// Name and nominal resistance of the parallel resistor.
    pub shunt: Option<(String, &'a str)>,
}

pub(super) fn model(part: &Component) -> Result<&'static str, &'static str> {
    let meter = part
        .dc_meter()
        .ok_or("Unsupported DC voltmeter properties")?;
    let [a, b] = part.pins.as_slice() else {
        return Err("Expected two voltmeter terminals");
    };
    if a.wire == 0
        || b.wire == 0
        || !matches!(
            (a.name.as_deref(), b.name.as_deref()),
            (Some("+"), Some("-")) | (Some("-"), Some("+"))
        )
    {
        return Err("Voltmeter needs connected + and − terminals");
    }
    if !meter.load.is_empty() && nominal("R", meter.load).is_none() {
        return Err("Unsupported voltmeter input resistance");
    }
    Ok("Voltmeter")
}

fn unique(prefix: &str, counter: &mut usize, names: &mut BTreeSet<String>) -> String {
    loop {
        *counter += 1;
        let name = format!("{prefix}{counter}");
        if names.insert(name.clone()) {
            return name;
        }
    }
}

pub(super) fn plan<'a>(
    source: &'a Schematic,
    devices: &[Device<'_>],
) -> BTreeMap<usize, Meter<'a>> {
    let mut names: BTreeSet<_> = devices
        .iter()
        .map(|d| d.reference.to_ascii_uppercase())
        .collect();
    let (mut probe, mut load) = (0, 0);
    let mut plan = BTreeMap::new();
    for (index, part) in source.components.iter().enumerate() {
        if devices[index].model != Ok("Voltmeter") {
            continue;
        }
        let Some(meter) = part.dc_meter() else {
            continue;
        };
        let name = if part.reference.text.is_empty() {
            unique("VM", &mut probe, &mut names)
        } else {
            part.reference.text.clone()
        };
        let shunt =
            (!meter.load.is_empty()).then(|| (unique("RVM", &mut load, &mut names), meter.load));
        plan.insert(index, Meter { name, shunt });
    }
    plan
}
