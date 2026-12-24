//! Fixed linear potentiometer equivalents. Confirm the electrical fraction
//! explicitly until the Proteus model's STATE scale has been established.
use super::{Connection, Device, Meter, native::nominal};
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_pdsprj::Schematic;
use tiara_formats::numeric_format::parse_engineering_number;

pub struct Wiper<'a> {
    pub state: &'a str,
    pub ohms: f64,
    /// End 1, wiper 2, end 3, in terminal order regardless of cache order.
    pub nets: [usize; 3],
    /// No resistor is needed where a wire already bypasses that arm.
    pub arms: [Option<String>; 2],
}

fn plan<'a>(
    device: &Device<'_>,
    state: &'a str,
    names: &mut BTreeSet<String>,
) -> Result<Wiper<'a>, &'static str> {
    let net = |name| {
        device
            .pins
            .iter()
            .find(|p| p.name == name)
            .and_then(|p| p.net)
            .ok_or("Connect all three potentiometer pins")
    };
    let nets = [net("1")?, net("2")?, net("3")?];
    if nets[0] == nets[1] && nets[1] == nets[2] {
        return Err("All potentiometer pins share one net");
    }
    let ohms = nominal("R", device.value)
        .and_then(|v| parse_engineering_number(v).ok())
        .ok_or("Unsupported potentiometer resistance")?;
    let mut arms = [None, None];
    for (i, suffix) in ["12", "23"].iter().enumerate() {
        if nets[i] == nets[i + 1] {
            continue;
        }
        let name = format!("{}_{suffix}", device.reference);
        if name.len() > 256 || !names.insert(name.to_ascii_uppercase()) {
            return Err("Cannot assign unique potentiometer resistor names");
        }
        arms[i] = Some(name);
    }
    Ok(Wiper {
        state,
        ohms,
        nets,
        arms,
    })
}

pub(super) fn review<'a>(
    source: &'a Schematic,
    devices: &mut [Device<'_>],
    meters: &BTreeMap<usize, Meter<'_>>,
) -> BTreeMap<usize, Wiper<'a>> {
    let mut names: BTreeSet<_> = devices
        .iter()
        .map(|d| d.reference.to_ascii_uppercase())
        .collect();
    for meter in meters.values() {
        names.insert(meter.name.to_ascii_uppercase());
        if let Some((name, _)) = &meter.shunt {
            names.insert(name.to_ascii_uppercase());
        }
    }
    let mut wipers = BTreeMap::new();
    for (index, part) in source.components.iter().enumerate() {
        let d = &mut devices[index];
        if d.model != Ok("POT_LIN") {
            continue;
        }
        d.model = Err("Unsupported potentiometer");
        if let Some(pot) = part.linear_pot() {
            d.model = Err(match plan(d, pot.state, &mut names) {
                Ok(wiper) => {
                    wipers.insert(index, wiper);
                    "Confirm the fixed wiper position"
                }
                Err(reason) => reason,
            });
        }
    }
    wipers
}

pub(super) fn assignments<'a>(
    wipers: &'a BTreeMap<usize, Wiper<'_>>,
    settings: &[(usize, u16)],
) -> Result<BTreeMap<usize, (&'a Wiper<'a>, u16)>, String> {
    if wipers.len() != settings.len() {
        return Err("Confirm every potentiometer position".into());
    }
    wipers
        .iter()
        .zip(settings)
        .map(|((&index, w), &(device, bps))| {
            if index != device || !(1..10_000).contains(&bps) {
                return Err("Invalid potentiometer assignment or position".into());
            }
            Ok((index, (w, bps)))
        })
        .collect()
}

impl Wiper<'_> {
    pub(super) fn resistors(
        &self,
        bps: u16,
        mut place: impl FnMut(&Device<'_>) -> Result<(), String>,
    ) -> Result<(), String> {
        for (i, units) in [bps, 10_000 - bps].into_iter().enumerate() {
            let Some(name) = &self.arms[i] else { continue };
            let resistance = self.ohms * f64::from(units) / 10_000.0;
            let mut value = resistance.to_string();
            if value.len() > 16 {
                value = format!("{resistance:.9e}");
            }
            let pin = |name, net| Connection {
                name,
                number: name,
                net: Some(net),
            };
            place(&Device {
                reference: name,
                device: "RES",
                value: &value,
                model: Ok("R"),
                pins: vec![pin("1", self.nets[i]), pin("2", self.nets[i + 1])],
            })?;
        }
        Ok(())
    }
}
