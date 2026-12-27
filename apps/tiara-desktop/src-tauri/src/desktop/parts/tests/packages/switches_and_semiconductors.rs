use super::super::cern::{check, library};
use super::super::wiring::{probe_groups, probe_unit, verify_wired_styles};
use super::{Edit, Editor, Fixture, Point, netlist, package, placement, saved, select_package};

#[test]
fn push_buttons_keep_case_and_contact_stacks_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("pb.tsm");
    let mut totals = (0, 0, 0);
    for item in library("Switches")? {
        let name = item.name.as_str();
        if !(name.starts_with("PB ") || name.starts_with("PB_1NO") || name == "PB_ALPS_SPUJ193700")
        {
            continue;
        }
        let groups: &[&[&str]] = match name {
            "PB SPST 12NO-34NO" => &[&["1", "2"], &["3", "4"]],
            "PB SPST 14NO-23NO 5CASE" => &[&["1", "4"], &["2", "3"]],
            _ => &[],
        };
        let units = if name.starts_with("PB DPDT") || name.starts_with("PB_1NO") {
            2
        } else {
            1
        };
        for unit in 1..=units {
            let (pins, body) = probe_groups(&item, unit, 1, &[], &path, groups)?;
            let (alt, _) = probe_groups(&item, unit, 2, &[], &path, groups)?;
            assert_eq!(pins, alt, "{name}");
            assert!(
                body.pins.iter().all(|p| p.electrical == "passive"),
                "{name}"
            );
            totals.1 += 1;
            totals.2 += pins.len();
        }
        totals.0 += 1;
    }
    assert_eq!(totals, (18, 21, 80));
    Ok(())
}

#[test]
fn oscillator_controls_and_outputs_follow_package_options() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("osc.tsm");
    let items = library("Crystals & Oscillators")?;
    let find = |name: &str| {
        items
            .iter()
            .find(|i| i.name == name)
            .ok_or_else(|| name.to_owned())
    };
    let multi = verify_wired_styles(find("LTC6902")?, 1, &path)?;
    for (pad, output) in [("4", "OUT1"), ("5", "OUT2"), ("6", "OUT3"), ("7", "OUT4")] {
        check(&multi, pad, output, "output")?;
    }
    let spread = verify_wired_styles(find("LTC6908HS6")?, 1, &path)?;
    check(&spread, "1", "V+", "power_in")?;
    check(&spread, "4", "MOD", "input")?;
    let pwm = verify_wired_styles(find("LTC6992HS6")?, 1, &path)?;
    check(&pwm, "4", "DIV", "input")?;
    for (name, code) in [
        ("Oscillator SILICON-LAB_Si549-AB", "CBA"),
        ("Oscillator SILICON-LAB_Si549-CD", "BAC"),
        ("Oscillator SKYWORKS_549xxG", "BCG"),
        ("Oscillator SKYWORKS_Si549-CD", "BAC"),
    ] {
        let (_, body) = probe_unit(find(name)?, 1, 1, &[], &path)?;
        assert_eq!(body.pins.len(), 8);
        if code.ends_with('A') {
            check(&body, "1", "OE", "input")?;
            check(&body, "2", "NC", "no_connect")?;
        } else {
            check(&body, "2", "OE", "input")?;
            if code.ends_with('G') {
                check(&body, "1", "FS0", "input")?;
            } else {
                check(&body, "1", "NC", "no_connect")?;
            }
        }
        if code.starts_with('C') {
            check(&body, "4", "CLK", "tri_state")?;
            check(&body, "5", "NC", "no_connect")?;
        } else {
            check(&body, "4", "CLK+", "tri_state")?;
            check(&body, "5", "CLK-", "tri_state")?;
        }
    }
    Ok(())
}

#[test]
fn diode_arrays_join_only_the_common_lead_in_one_package() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("pair.tsm");
    let items = library("Diodes")?;
    let zener = items
        .iter()
        .find(|i| i.name == "Diode Zener A1A3_C2")
        .ok_or("BZV49")?;
    let (_, body) = probe_groups(zener, 1, 1, &[], &path, &[&["1", "3"]])?;
    check(&body, "2", "C", "passive")?;
    for (name, common) in [
        ("PESD Array 5diodes 6pins Common anode2", "2"),
        ("PESD3V3S4UD", "2,5"),
        ("PESDxS5UD", "2"),
        ("Diode ESD x2 A1C3_A2C3", "3"),
        ("Diode ESD x2 C1A3_C2A3", "3"),
        ("Diode Schottky x2 A1C2C4_A3C2C4", "2,4"),
        ("Diode Schottky x2 A1C2_A3C2", "2"),
        ("Diode Schottky x2 A1C3_A2C3", "3"),
        ("Diode Schottky x2 A1C3_A3C2", "3"),
        ("Diode Schottky x2 C1A3_C2A3", "3"),
        ("Diode TVS Uni-Directionnal x2 C1A3_C2A3", "3"),
        ("Diode Varicap x2 A1C3_A2C3", "3"),
        ("Diode Zener A1C3_A2C3", "3"),
        ("Diode Zener x2 C1A3_C2A3", "3"),
        ("Diode x2 A1C2_A3C2", "2"),
        ("Diode x2 A1C3_A2C3", "3"),
        ("Diode x2 A1C3_A3C2", "3"),
        ("Diode x2 C1A2_C3A2", "2"),
        ("Diode x2 C1A3_C2A3", "3"),
    ] {
        let item = items.iter().find(|i| i.name == name).ok_or(name)?;
        let mut editor = Editor::default();
        let units = match name {
            "PESD3V3S4UD" => 4_u16,
            "PESDxS5UD" | "PESD Array 5diodes 6pins Common anode2" => 5,
            _ => 2,
        };
        let mut probes = Vec::new();
        for copy in 0..2 {
            let mut instance = None;
            for unit in 1..=units {
                let mut entry = placement(item, unit, 1)?;
                if let Some(id) = instance {
                    select_package(&mut entry, id)?;
                }
                let state =
                    editor.place_model(&entry, Point::new(i32::from(unit) * 40, 20 + copy * 50))?;
                let part = state.parts.last().ok_or("missing diode")?;
                let id = package(part).map_err(|why| format!("{name} unit {unit} {why}"))?;
                assert_eq!(*instance.get_or_insert(id), id);
                let pins = part.pin_places();
                assert_eq!(pins.len(), common.split(',').count() + 1, "{name}");
                for (n, from) in pins {
                    let to = Point::new(from.x, from.y + 3);
                    if !probes.iter().any(|(_, _, p)| *p == to) {
                        editor.edit(Edit::Wire { from, to })?;
                    }
                    probes.push((id, n.to_owned(), to));
                }
            }
        }
        let doc = saved(&mut editor, &path)?;
        assert_eq!(
            netlist::nets(&doc).len(),
            2 * (usize::from(units) + 1),
            "{name}"
        );
        for (id, n, point) in &probes {
            let net = netlist::net_at(&doc, *point).ok_or("lost diode wire")?;
            for (other, pad, site) in &probes {
                let shared =
                    common.split(',').any(|p| p == n) && common.split(',').any(|p| p == pad);
                assert_eq!(
                    net.holds(*site),
                    id == other && (n == pad || shared),
                    "{name} pads {n} and {pad}"
                );
            }
        }
    }
    Ok(())
}
