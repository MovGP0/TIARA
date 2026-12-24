//! An explicit Boolean projection. A grounded LED becomes a one-pin observer.
//! Its load and cathode never participate in digital signal routing.
use super::{Device, Network, logic};
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_pdsprj::{Component, LedA, Schematic};

#[derive(Debug)]
pub struct LogicDrawing<'a> {
    pub parts: Vec<LogicPart<'a>>,
    pub(super) ground: usize,
}

#[derive(Debug)]
pub struct LogicPart<'a> {
    pub name: String,
    pub device: usize,
    pub projection: Projection<'a>,
    pub(super) stage: usize,
}

#[derive(Debug, Clone, Copy)]
pub enum Projection<'a> {
    Switch { net: usize, high: bool },
    Gate { inputs: [usize; 2], output: usize },
    Indicator { net: usize, omitted: LedA<'a> },
}

impl Projection<'_> {
    const fn driver(self) -> Option<usize> {
        match self {
            Self::Switch { net, .. } | Self::Gate { output: net, .. } => Some(net),
            Self::Indicator { .. } => None,
        }
    }

    fn stage(self, stages: &BTreeMap<usize, usize>) -> Option<usize> {
        match self {
            Self::Switch { .. } => Some(0),
            Self::Gate { inputs: [a, b], .. } => Some(1 + stages.get(&a)?.max(stages.get(&b)?)),
            Self::Indicator { net, .. } => Some(1 + stages.get(&net)?),
        }
    }
}

fn classify<'a>(part: &'a Component, d: &Device<'_>, ground: usize) -> Option<Projection<'a>> {
    let net = |name| {
        d.pins
            .iter()
            .find(|pin| pin.name == name)?
            .net
            .filter(|&n| n != ground)
    };
    match part.device.as_str() {
        "LOGICTOGGLE" | "LOGICSTATE" => Some(Projection::Switch {
            net: net("Q0")?,
            high: logic::endpoint(part, d.device)?,
        }),
        "LED-RED"
            if d.pins.len() == 2
                && d.value == d.device
                && d.pins
                    .iter()
                    .any(|p| p.name == "K" && p.net == Some(ground)) =>
        {
            Some(Projection::Indicator {
                net: net("A")?,
                omitted: part.led_a()?,
            })
        }
        _ => {
            logic::logic(part)?;
            Some(Projection::Gate {
                inputs: [net("D0")?, net("D1")?],
                output: net("Q")?,
            })
        }
    }
}

pub(super) fn project<'a>(
    source: &'a Schematic,
    devices: &[Device<'_>],
    rows: &[Network<'_>],
) -> Option<LogicDrawing<'a>> {
    let n = source.components.len();
    let terminals = devices.get(n..)?;
    let ground = terminals.first()?.pins.first()?.net?;
    if !source.generators.is_empty()
        || terminals
            .iter()
            .any(|t| t.model != Ok("GND") || t.pins[0].net != Some(ground))
    {
        return None;
    }
    let mut names = BTreeSet::new();
    let mut driven = BTreeSet::new();
    let mut pending = Vec::new();
    for (device, (part, d)) in source.components.iter().zip(devices).enumerate() {
        let projection = classify(part, d, ground)?;
        let name = if d.reference.is_empty() && matches!(projection, Projection::Switch { .. }) {
            format!("SW{}", part.index)
        } else {
            d.reference.to_owned()
        };
        if name.is_empty()
            || name.len() > 256
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || !names.insert(name.to_ascii_uppercase())
            || projection.driver().is_some_and(|net| !driven.insert(net))
        {
            return None;
        }
        pending.push(LogicPart {
            name,
            device,
            projection,
            stage: 0,
        });
    }
    if driven.len() + 1 != rows.len()
        || !pending
            .iter()
            .any(|p| matches!(p.projection, Projection::Indicator { .. }))
    {
        return None;
    }
    // A gate advances only after both drivers. A stalled graph has feedback.
    let mut stages = BTreeMap::new();
    let mut parts = Vec::new();
    while !pending.is_empty() {
        let i = pending
            .iter()
            .position(|p| p.projection.stage(&stages).is_some())?;
        let mut part = pending.remove(i);
        part.stage = part.projection.stage(&stages)?;
        if let Some(output) = part.projection.driver() {
            stages.insert(output, part.stage);
        }
        parts.push(part);
    }
    Some(LogicDrawing { parts, ground })
}
