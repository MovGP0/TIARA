//! A DC generator's VALUE is a signed scalar. The generator label is independent
//! and the property text does not distinguish voltage from injected current.
//! Keep raw inspection separate from the user's electrical assignment.
use super::{Connection, Contact, Device, Inspection, native::nominal};
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_pdsprj::Schematic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcDrive {
    Voltage,
    Inject,
    Sink,
}

#[derive(Debug)]
pub struct DcContact<'a> {
    pub device: usize,
    pub label: &'a str,
    pub output: usize,
    pub ground: usize,
    pub inline: bool,
}

const fn pin(name: &'static str, net: Option<usize>) -> Connection<'static> {
    Connection {
        name,
        net,
        number: "",
    }
}

fn return_net(devices: &[Device<'_>]) -> Option<usize> {
    let mut grounds = devices
        .iter()
        .filter(|d| d.model == Ok("GND"))
        .filter_map(|d| d.pins.first()?.net);
    let net = grounds.next()?;
    grounds.all(|n| n == net).then_some(net)
}

pub(super) fn review<'a>(
    source: &'a Schematic,
    connections: &BTreeMap<Contact, usize>,
    devices: &mut Vec<Device<'a>>,
) -> Vec<DcContact<'a>> {
    if source.generators.is_empty() {
        return Vec::new();
    }
    let ground = return_net(devices);
    let mut names: BTreeSet<_> = devices
        .iter()
        .map(|d| d.reference.to_ascii_uppercase())
        .collect();
    let mut contacts = Vec::new();
    for g in &source.generators {
        let output = connections.get(&(g.offset, 0)).copied();
        let value = g.dc_value();
        let issue = if value.and_then(|v| nominal("VS", v)).is_none() {
            "Unsupported DC generator properties or value"
        } else if g.name.is_empty()
            || g.name.len() > 256
            || !g
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || !names.insert(g.name.to_ascii_uppercase())
        {
            "Invalid or repeated DC generator reference"
        } else if let (Some(output), Some(ground)) = (output, ground) {
            if output == ground {
                "Generator output is connected to GND"
            } else {
                contacts.push(DcContact {
                    device: devices.len(),
                    label: &g.label.text,
                    output,
                    ground,
                    inline: g.wires[1] != 0,
                });
                "Choose a DC source type and confirm its connections"
            }
        } else {
            "DC generator needs an output and an explicit GND terminal"
        };
        devices.push(Device {
            reference: &g.name,
            device: &g.symbol,
            value: value.unwrap_or_default(),
            pins: vec![pin("port", output)],
            model: Err(issue),
        });
    }
    contacts
}

pub(super) fn apply(
    inspection: &mut Inspection<'_>,
    drives: &[(usize, DcDrive)],
) -> Result<(), String> {
    let mut voltage_nodes = BTreeSet::new();
    if drives.len() != inspection.dc.len() {
        return Err("Confirm every DC generator before conversion".into());
    }
    for (contact, &(device, drive)) in inspection.dc.iter().zip(drives) {
        if device != contact.device {
            return Err("Generator assignments do not match the inspected devices".into());
        }
        let (kind, out, reference) = match drive {
            DcDrive::Voltage => {
                let across_battery = inspection.devices.iter().any(|d| {
                    d.device == "BATTERY"
                        && d.model == Ok("VS")
                        && d.pins.iter().any(|p| p.net == Some(contact.output))
                        && d.pins.iter().any(|p| p.net == Some(contact.ground))
                });
                if across_battery || !voltage_nodes.insert(contact.output) {
                    return Err("Multiple voltage sources drive the same net".into());
                }
                ("VS", "+", "-")
            }
            DcDrive::Inject => ("IS", "2", "1"),
            DcDrive::Sink => ("IS", "1", "2"),
        };
        let source = &mut inspection.devices[device];
        source.model = Ok(kind);
        source.pins = vec![
            pin(out, Some(contact.output)),
            pin(reference, Some(contact.ground)),
        ];
    }
    Ok(())
}
