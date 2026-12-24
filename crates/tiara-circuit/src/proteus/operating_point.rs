//! Reviewed electrical branches, independent of the native drawing and solver.
//! Net indices stay in inspection order, including the ground terminal.
use super::{
    DcDrive, Device, Inspection, generators, inspect, match_model, native::nominal, wiper,
};
use std::collections::BTreeMap;
use tiara_format_pdsprj::Schematic;
use tiara_format_spice_library::{index::index, selection::select};
use tiara_formats::numeric_format::parse_engineering_number;

pub struct Network {
    pub nets: usize,
    pub ground: usize,
    pub branches: Vec<Branch>,
    /// Inspection device index to branch index. Meter and wiper expansion
    /// makes the branch order different from the visible device order.
    pub sources: BTreeMap<usize, usize>,
    /// One public logical .MODEL card per requirement, in inspection order.
    pub cards: Vec<String>,
}

pub struct Branch {
    /// Positive to negative, current from first to second, anode to cathode or collector to emitter.
    pub ends: [usize; 2],
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Resistance(f64),
    Capacitance(f64),
    Inductance(f64),
    Voltage(f64),
    Current(f64),
    Diode(usize),
    Npn { group: usize, base: usize },
}

fn contact(d: &Device<'_>, role: &str) -> Result<usize, String> {
    d.pins
        .iter()
        .find(|p| p.name == role)
        .and_then(|p| p.net)
        .ok_or_else(|| format!("{} requires a connected {role} terminal.", d.reference))
}

fn branch(d: &Device<'_>, [a, b]: [&str; 2], kind: Kind) -> Result<Branch, String> {
    let ends = [contact(d, a)?, contact(d, b)?];
    if ends[0] == ends[1] {
        return Err(format!("{} has shorted terminals.", d.reference));
    }
    Ok(Branch { ends, kind })
}

fn value(kind: &str, text: &str) -> Result<f64, String> {
    // Proteus values use SI (M means mega). Only library cards use SPICE suffixes.
    nominal(kind, text)
        .and_then(|s| parse_engineering_number(s).ok())
        .ok_or_else(|| format!("Invalid {kind} value."))
}

fn primitive(d: &Device<'_>) -> Result<Branch, String> {
    let model = d.model.map_err(|why| format!("{}: {why}", d.reference))?;
    let scalar = || value(model, d.value);
    let kind = match model {
        "VS" => return branch(d, ["+", "-"], Kind::Voltage(scalar()?)),
        "IS" => Kind::Current(scalar()?),
        "R" => Kind::Resistance(scalar()?),
        "C" => Kind::Capacitance(scalar()?),
        "L" => Kind::Inductance(scalar()?),
        _ => return Err(format!("{} has no supported DC equivalent.", d.reference)),
    };
    branch(d, ["1", "2"], kind)
}

#[derive(Clone, Copy)]
enum Family {
    Diode,
    Npn,
}

fn model_card(
    report: &Inspection<'_>,
    group: usize,
    bytes: &[u8],
) -> Result<(Family, String), String> {
    let declarations = index(bytes).map_err(|e| e.to_string())?;
    let candidate = match_model(report, group, &declarations)?;
    let family = match candidate.family.as_str() {
        "D" => Family::Diode,
        "NPN" => Family::Npn,
        _ => {
            return Err(format!(
                "{} needs a {} model. Only diodes and NPN transistors can run here.",
                candidate.name, candidate.family
            ));
        }
    };
    let source = String::from_utf8_lossy(bytes);
    let cards = select(
        [source.trim_start_matches('\u{feff}')],
        [candidate.name.as_str()],
    )
    .map_err(|_| "Cannot isolate the selected model.")?
    .ok_or("The selected model requires external library context.")?;
    let [card] = cards
        .try_into()
        .map_err(|_| "Expected one model declaration.")?;
    Ok((family, card))
}

/// Project the entire schematic using one confirmed library per group.
/// Ideal probes do not draw current. Finite probes add their parallel load.
///
/// # Errors
/// Returns the first unresolved component, contact, setting or model.
pub fn reviewed_dc(
    source: &Schematic,
    drives: &[(usize, DcDrive)],
    settings: &[(usize, u16)],
    libraries: &[&[u8]],
) -> Result<Network, String> {
    let mut report = inspect(source).map_err(|e| e.to_string())?;
    if let Some(reason) = report.issues.first() {
        return Err((*reason).into());
    }
    generators::apply(&mut report, drives)?;
    let positions = wiper::assignments(&report.wipers, settings)?;
    if libraries.len() != report.requirements.len() {
        return Err("Confirm one library for each model group.".into());
    }
    let mut cards = Vec::new();
    let mut bindings = BTreeMap::new();
    for (group, bytes) in libraries.iter().enumerate() {
        let (family, card) = model_card(&report, group, bytes)?;
        cards.push(card);
        for unit in &report.requirements[group].units {
            if bindings.insert(unit.device, (group, family)).is_some() {
                return Err("Ambiguous model binding.".into());
            }
        }
    }
    let mut ground = None;
    let mut branches = Vec::new();
    let mut sources = BTreeMap::new();
    for (i, d) in report.devices.iter().enumerate() {
        if d.model == Ok("GND") {
            let net = contact(d, "port")?;
            if ground.replace(net).is_some_and(|old| old != net) {
                return Err("Conflicting ground nets.".into());
            }
        } else if let Some(&(group, family)) = bindings.get(&i) {
            branches.push(match family {
                Family::Diode => branch(d, ["A", "K"], Kind::Diode(group))?,
                Family::Npn => branch(
                    d,
                    ["C", "E"],
                    Kind::Npn {
                        group,
                        base: contact(d, "B")?,
                    },
                )?,
            });
        } else if let Some(&(w, bps)) = positions.get(&i) {
            w.resistors(bps, |arm| {
                branches.push(primitive(arm)?);
                Ok(())
            })?;
        } else if let Some(meter) = report.meters.get(&i) {
            if let Some((_, load)) = &meter.shunt {
                branches.push(branch(d, ["+", "-"], Kind::Resistance(value("R", load)?))?);
            }
        } else {
            let item = primitive(d)?;
            if matches!(item.kind, Kind::Voltage(_) | Kind::Current(_)) {
                sources.insert(i, branches.len());
            }
            branches.push(item);
        }
    }
    Ok(Network {
        nets: report.nets.len(),
        ground: ground.ok_or("Missing connected ground.")?,
        branches,
        sources,
        cards,
    })
}

#[cfg(test)]
mod tests {
    use super::{DcDrive, Kind, reviewed_dc};
    use crate::proteus::{
        generator_tests::{load, with_meter},
        wiper_tests::divider,
    };

    #[test]
    fn one_card_binds_each_diode_by_name_and_contact() -> Result<(), String> {
        let mut s = load();
        for (reference, offset) in [("D1", 60), ("D2", 70)] {
            let mut diode = s.components[0].clone();
            diode.offset = offset;
            diode.device = "1N4001".into();
            diode.reference.text = reference.into();
            diode.subcircuit.text.clone_from(&diode.device);
            diode.value.text.clone_from(&diode.device);
            diode.property_block=Some("{PRIMITIVE=ANALOG,DIODE}\n{SPICELIB=DIODESINC}\n{PACKAGE=DO41}\n{SPICEMODEL=1N4001}\n".into());
            for (p, name) in diode.pins.iter_mut().zip(["K", "A"]) {
                p.name = Some(name.into());
                p.number = Some(name.into());
            }
            s.components.push(diode);
        }
        let drive = [(4, DcDrive::Voltage)];
        for bad in [
            b".model Other D".as_slice(),
            b".include x.lib\n.model 1N4001 D",
            b".model 1N4001 NPN",
            b".model 1N4001 D\n.model 1n4001 D",
            b"<Encrypted Library>",
        ] {
            assert!(reviewed_dc(&s, &drive, &[], &[bad]).is_err());
        }
        let good = [b".model unused D(X=1)\n.model 1n4001 D(IS=10n\n+ N=1.5)".as_slice()];
        let network = reviewed_dc(&s, &drive, &[], &good)?;
        assert_eq!(network.cards.len(), 1);
        assert!(!network.cards[0].contains("unused"));
        for diode in &network.branches[1..3] {
            assert_eq!(diode.kind, Kind::Diode(0));
            assert_eq!(diode.ends, [1, 0]);
        }
        s.components[2].pins[1].wire = 10;
        assert!(reviewed_dc(&s, &drive, &[], &good).is_err());
        Ok(())
    }

    #[test]
    fn transistor_cache_order_and_nearby_part_names_are_not_substituted() -> Result<(), String> {
        let mut s = divider();
        let q = &mut s.components[1];
        q.device = "2N2222".into();
        q.subcircuit.text.clone_from(&q.device);
        q.value.text.clone_from(&q.device);
        q.properties.text.clear();
        q.property_block =
            Some("{PRIMITIVE=ANALOGUE,NPN}\n{MODEL=LX_NPN_SSHF,BIPOLAR}\n{PACKAGE=TO18}\n".into());
        q.reference.text = "Q1".into();
        for (pin, (name, wire)) in q.pins.iter_mut().zip([("B", 70), ("E", 20), ("C", 10)]) {
            pin.name = Some(name.into());
            pin.number = Some(name.into());
            pin.wire = wire;
        }
        let drive = [(3, DcDrive::Voltage)];
        for bad in [
            b".model 2N2222A NPN".as_slice(),
            b".model 2N2222 PNP",
            b".model LX_NPN_SSHF NPN",
        ] {
            assert!(reviewed_dc(&s, &drive, &[], &[bad]).is_err());
        }
        let net = reviewed_dc(&s, &drive, &[], &[b".model 2n2222 NPN(IS=2f BF=125)"])?;
        assert_eq!(net.branches[1].ends, [0, 1]);
        assert_eq!(net.branches[1].kind, Kind::Npn { group: 0, base: 2 });
        Ok(())
    }
    #[test]
    fn si_load_and_signed_current_follow_contact_direction() -> Result<(), String> {
        let s = with_meter();
        for (drive, ends) in [(DcDrive::Inject, [1, 0]), (DcDrive::Sink, [0, 1])] {
            let network = reviewed_dc(&s, &[(3, drive)], &[], &[])?;
            assert_eq!(network.ground, 1);
            assert_eq!(network.branches[1].kind, Kind::Resistance(100e6));
            assert_eq!(network.branches[2].ends, ends);
            assert_eq!(network.sources.get(&3), Some(&2));
            assert_eq!(network.branches[2].kind, Kind::Current(-0.002));
        }
        Ok(())
    }
    #[test]
    fn fixed_wiper_and_incomplete_inputs() -> Result<(), String> {
        let drive = [(3, DcDrive::Voltage)];
        let s = divider();
        let net = reviewed_dc(&s, &drive, &[(1, 2500)], &[])?;
        assert_eq!(net.branches[1].kind, Kind::Resistance(2500.));
        assert_eq!(net.branches[2].kind, Kind::Resistance(7500.));
        assert_eq!(net.branches[3].ends, [0, 1]);
        assert_eq!(net.sources.get(&3), Some(&3));
        assert_eq!(net.sources.len(), 1);
        assert!(reviewed_dc(&s, &drive, &[], &[]).is_err());
        assert!(reviewed_dc(&s, &[], &[(1, 2500)], &[]).is_err());
        let mut s = load();
        let drive = [(2, DcDrive::Voltage)];
        assert!(reviewed_dc(&s, &drive, &[], &[b".model X D"]).is_err());
        s.components[0].device = "CUSTOM".into();
        assert!(reviewed_dc(&s, &drive, &[], &[]).is_err());
        s.terminals.clear();
        assert!(reviewed_dc(&s, &drive, &[], &[]).is_err());
        Ok(())
    }
}
