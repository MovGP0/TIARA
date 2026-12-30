//! `TIARA_Bonds` is an optional user property, independent of pin names and artwork.
use super::{BTreeMap, BTreeSet, Component, Result, charge, invalid};

pub fn map(component: &Component, budget: &mut usize) -> Result<Vec<Vec<String>>> {
    let value = component.field("TIARA_Bonds");
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let mut pads = BTreeMap::<_, Vec<_>>::new();
    for pin in &component.pins {
        pads.entry(pin.number.as_str()).or_default().push(pin);
    }
    let mut seen = BTreeSet::new();
    // In a single-unit symbol a common pad and a unit 1 pad appear
    // together. Keep the original selectors on the imported terminals.
    let single_unit = component.pins.iter().all(|p| p.unit <= 1)
        && component.artwork.graphics.iter().all(|g| g.unit <= 1);
    let mut groups = Vec::new();
    for list in value.split(';') {
        let mut group = Vec::new();
        let mut scope = None;
        // ERC treats the whole group as one endpoint in every representation.
        let mut first = None;
        for id in list.split(',').map(str::trim) {
            let bad = || {
                invalid(format!(
                    "Invalid TIARA_Bonds pad {id} on {}",
                    component.name
                ))
            };
            let pins = pads.get(id).ok_or_else(bad)?;
            if id.is_empty()
                || !seen.insert(id)
                || pins
                    .iter()
                    .any(|&pin| !pin.can_bond_to(first.get_or_insert(pin)))
            {
                return Err(bad());
            }
            // A common supply may anchor local rails and reference taps. Each
            // pad still has to be present in every style of its own unit.
            let selectors: BTreeSet<_> = pins
                .iter()
                .map(|p| (if single_unit { 1 } else { p.unit }, p.style))
                .collect();
            let original = scope.get_or_insert_with(|| selectors.clone());
            let shared_supply = original.len() == 1
                && original.contains(&(0, 0))
                && first.is_some_and(|pin| pin.electrical == "power_in")
                && matches!(pins.as_slice(), [pin] if pin.style == 0);
            if selectors.len() != pins.len() || (!shared_supply && original != &selectors) {
                return Err(bad());
            }
            charge(budget, 64 + id.len())?;
            group.push(id.to_owned());
        }
        if group.len() < 2 {
            return Err(invalid("An internal connection needs at least two pads"));
        }
        groups.push(group);
    }
    Ok(groups)
}

fn complete_styles(styles: &BTreeSet<u16>, count: usize) -> bool {
    (styles.len() == 1 && styles.contains(&0))
        || styles.iter().copied().map(usize::from).eq(1..=count)
}

// One contact in each owning unit, either common to all styles or
// represented exactly once per style. Repeated sites within a unit are
// handled by the drawing independently of package membership.
fn shared_units(pins: &[&tiara_parts::Terminal], count: usize) -> Option<Vec<u16>> {
    let mut units = BTreeMap::<u16, BTreeSet<u16>>::new();
    for pin in pins {
        if pin.unit == 0
            || pin.hidden
            || !pin.functions.is_empty()
            || pin.electrical != "passive"
            || !units.entry(pin.unit).or_default().insert(pin.style)
        {
            return None;
        }
    }
    (units.len() >= 2 && units.values().all(|styles| complete_styles(styles, count)))
        .then(|| units.into_keys().collect())
}

/// Inter-unit groups opt in separately. Never infer them from names or a shared footprint.
pub fn package(
    component: &Component,
    budget: &mut usize,
) -> Result<tiara_parts::drawing::PackageBonds> {
    let value = component.field("TIARA_PackageBonds");
    let shared = component.field("TIARA_SharedPads");
    if value.is_empty() && shared.is_empty() {
        return Ok(Vec::new());
    }
    let mut pads = BTreeMap::<_, Vec<_>>::new();
    for pin in &component.pins {
        pads.entry(pin.number.as_str()).or_default().push(pin);
    }
    let mut seen: BTreeSet<&str> = component
        .bonds
        .iter()
        .flatten()
        .map(String::as_str)
        .collect();
    let mut groups = Vec::new();
    if !shared.is_empty() {
        let owners: BTreeSet<_> = component
            .pins
            .iter()
            .map(|p| p.unit)
            .filter(|&u| u != 0)
            .collect();
        for id in shared.split(',').map(str::trim) {
            let bad = || {
                invalid(format!(
                    "Invalid TIARA_SharedPads pad {id} on {}",
                    component.name
                ))
            };
            if id.is_empty() || !seen.insert(id) || component.power.is_some() {
                return Err(bad());
            }
            let pins = pads.get(id).ok_or_else(bad)?;
            // KiCad also represents a bus once, in the common unit.
            let units = match pins.as_slice() {
                [pin]
                    if pin.unit == 0
                        && pin.style == 0
                        && !pin.hidden
                        && pin.electrical == "passive"
                        && pin.functions.is_empty()
                        && owners.len() >= 2 =>
                {
                    owners.iter().copied().collect()
                }
                _ => shared_units(pins, component.body_styles.len()).ok_or_else(bad)?,
            };
            let mut group = Vec::new();
            for unit in units {
                charge(budget, 64 + id.len())?;
                group.push((unit, id.to_owned()));
            }
            groups.push(group);
        }
    }
    if value.is_empty() {
        return Ok(groups);
    }
    for list in value.split(';') {
        let mut owners = BTreeSet::new();
        let mut group = Vec::new();
        for (index, id) in list.split(',').map(str::trim).enumerate() {
            let bad = || {
                invalid(format!(
                    "Invalid TIARA_PackageBonds pad {id} on {}",
                    component.name
                ))
            };
            let pins = pads.get(id).ok_or_else(bad)?;
            let owner = pins[0].unit;
            let role = &pins[0].electrical;
            let styles: BTreeSet<_> = pins.iter().map(|p| p.style).collect();
            let complete =
                styles.len() == pins.len() && complete_styles(&styles, component.body_styles.len());
            if component.power.is_some()
                || !complete
                || owner == 0
                || !owners.insert(owner)
                || id.is_empty()
                || !seen.insert(id)
                || !(role == "power_in" || (index > 0 && role == "passive"))
                || pins.iter().any(|p| {
                    p.unit != owner || p.hidden || !p.functions.is_empty() || p.electrical != *role
                })
            {
                return Err(bad());
            }
            charge(budget, 64 + id.len())?;
            group.push((owner, id.to_owned()));
        }
        if group.len() < 2 {
            return Err(invalid("A package bond needs at least two units"));
        }
        groups.push(group);
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Import, Symbols};

    fn sample(value: &str) -> Result<Vec<Component>> {
        Symbols.import(
            format!(
                r#"(kicad_symbol_lib(version 20260101)
            (symbol "LED" (property "TIARA_Bonds" "{value}")
                (symbol "LED_0_0"
                    (pin power_in line (at 4 0 0) (length 1) (name "EP") (number "16"))
                    (pin passive line (at 4 1 0) (length 1) (name "Shield") (number "17")))
                (symbol "LED_1_1"
                    (pin power_in line (at 4 2 0) (length 1) (name "V-") (number "18")))
                (symbol "LED_1_0"
                    (pin passive line (at 0 0 0) (length 1) (name "A") (number "1"))
                    (pin passive line (at 0 1 0) (length 1) (name "A") (number "2"))
                    (pin passive line (at 0 2 0) (length 1) (name "Slug") (number "3"))
                    (pin power_in line (at 0 5 0) (length 1) (name "V-") (number "6"))
                    (pin power_in line (at 0 6 0) (length 1) (name "TAB") (number "7"))
                    (pin power_out line (at 0 7 0) (length 1) (name "OUT") (number "8"))
                    (pin power_in line (at 0 8 0) (length 1) (hide yes) (name "V-") (number "10"))
                    (pin output line (at 0 9 0) (length 1) (name "OUT") (number "11"))
                    (pin input line (at 0 10 0) (length 1) (name "FB") (number "12"))
                    (pin tri_state line (at 0 16 0) (length 1) (name "BUS") (number "19"))
                    (pin tri_state line (at 0 17 0) (length 1) (name "BUS2") (number "20"))
                    (pin output line (at 0 11 0) (length 1) (name "OUT2") (number "13"))
                    (pin input line (at 0 12 0) (length 1) (name "IN") (number "14"))
                    (pin bidirectional line (at 0 13 0) (length 1) (name "FB") (number "15"))
                    (pin no_connect line (at 0 3 0) (length 1) (name "NC") (number "4")))
                (symbol "LED_2_0"
                    (pin passive line (at 0 4 0) (length 1) (name "A") (number "5")))))"#
            )
            .as_bytes(),
        )
    }

    #[test]
    fn unused_lands_may_only_bond_to_other_visible_unused_lands() -> Result<()> {
        let source = r#"(kicad_symbol_lib (version 20260101) (symbol "Crystal"
            (property "TIARA_Bonds" "2,4")
            (symbol "Crystal_1_0"
                (pin no_connect line (at 0 0 0) (length 1) (name "NC") (number "2"))
                (pin no_connect line (at 0 2 0) (length 1) (name "NC") (number "4")))))"#;
        assert_eq!(Symbols.import(source.as_bytes())?[0].bonds, [["2", "4"]]);
        for bad in [
            source.replacen("pin no_connect", "pin passive", 1),
            source
                .replacen("pin no_connect", "pin power_in", 1)
                .replace("2,4", "4,2"),
            source.replace("(name \"NC\")", "(hide yes) (name \"NC\")"),
            source.replace("2,4", "4,4"),
        ] {
            assert!(Symbols.import(bad.as_bytes()).is_err());
        }
        Ok(())
    }

    #[test]
    fn shared_passive_pads_require_explicit_complete_distinct_units() -> Result<()> {
        let source = r#"(kicad_symbol_lib (version 20260101) (symbol "Chain"
            (body_styles "Standard" "Alternate")
            (property "TIARA_SharedPads" "2,3")
            (symbol "Chain_1_0" (pin passive line (at 0 0 0) (length 1) (name "T") (number "2")))
            (symbol "Chain_2_1" (pin passive line (at 0 0 0) (length 1) (name "T") (number "2"))
                                (pin passive line (at 3 0 180) (length 1) (name "S") (number "3")))
            (symbol "Chain_2_2" (pin passive line (at 0 0 0) (length 1) (name "T") (number "2"))
                                (pin passive line (at 3 0 180) (length 1) (name "S") (number "3")))
            (symbol "Chain_3_0" (pin passive line (at 0 0 0) (length 1) (name "S") (number "3")))))"#;
        let groups = &Symbols.import(source.as_bytes())?[0].package_bonds;
        assert_eq!(
            groups,
            &[
                vec![(1, "2".to_owned()), (2, "2".to_owned())],
                vec![(2, "3".to_owned()), (3, "3".to_owned())],
            ]
        );
        assert!(
            Symbols.import(source.replace("TIARA_SharedPads", "Notes").as_bytes())?[0]
                .package_bonds
                .is_empty()
        );
        for (old, new) in [
            ("2,3", "2,2"),
            ("2,3", "2,4"),
            ("2,3", "2,"),
            ("2,3", "2;3"),
            ("Chain_1_0", "Chain_0_0"),
            ("Chain_1_0", "Chain_1_1"),
            ("Chain_2_2", "Chain_2_1"),
            ("Chain_3_0", "Chain_2_0"),
            ("pin passive", "pin power_in"),
            ("pin passive", "pin input"),
            ("(name \"T\")", "(hide yes) (name \"T\")"),
            ("TIARA_SharedPads", "TIARA_PackageBonds"),
        ] {
            assert!(
                Symbols.import(source.replace(old, new).as_bytes()).is_err(),
                "{new}"
            );
        }
        Ok(())
    }

    #[test]
    fn package_groups_use_complete_distinct_units_and_fixed_visible_contacts() -> Result<()> {
        let source = r#"(kicad_symbol_lib (version 20260101) (symbol "Dual"
            (body_styles "Standard" "Alternate")
            (property "TIARA_PackageBonds" "8,1,15")
            (symbol "Dual_1_1" (pin passive line (at 0 0 0) (length 1) (name "C") (number "1")))
            (symbol "Dual_1_2" (pin passive line (at 0 0 0) (length 1) (name "C") (number "1")))
            (symbol "Dual_2_0" (pin passive line (at 0 0 0) (length 1) (name "C") (number "15")))
            (symbol "Dual_3_0" (pin power_in line (at 0 0 0) (length 1) (name "VSS") (number "8")))))"#;
        let symbols = Symbols.import(source.as_bytes())?;
        assert_eq!(
            symbols[0].package_bonds,
            [[(3, "8".into()), (1, "1".into()), (2, "15".into())]]
        );
        for (old, new) in [
            ("8,1,15", "1,8,15"),
            ("8,1,15", "8,1,1"),
            ("8,1,15", "8,17"),
            ("8,1,15", "8"),
            ("Dual_2_0", "Dual_1_0"),
            ("Dual_2_0", "Dual_0_0"),
            ("Dual_1_2", "Dual_1_1"),
            ("Dual_2_0", "Dual_2_1"),
            ("pin passive", "pin output"),
            ("pin passive", "pin no_connect"),
            ("(name \"VSS\")", "(hide yes) (name \"VSS\")"),
        ] {
            assert!(
                Symbols.import(source.replace(old, new).as_bytes()).is_err(),
                "{new}"
            );
        }
        Ok(())
    }

    #[test]
    fn shared_thermal_pad_requires_an_explicit_supply_bond() -> Result<()> {
        let source = r#"(kicad_symbol_lib(version 20260101)
            (symbol "Dual" (property "TIARA_Bonds" "4,9")
                (symbol "Dual_0_0"
                    (pin power_in line (at 4 0 0) (length 1) (name "V-") (number "4"))
                    (pin passive line (at 4 1 0) (length 1) (name "EP") (number "9")))
                (symbol "Dual_1_0" (pin output line (at 0 0 0) (length 1) (name "A") (number "1")))
                (symbol "Dual_2_0" (pin output line (at 0 0 0) (length 1) (name "B") (number "7")))))"#;
        assert_eq!(Symbols.import(source.as_bytes())?[0].bonds, [["4", "9"]]);
        let separate = source.replace("4,9", "");
        assert!(Symbols.import(separate.as_bytes())?[0].bonds.is_empty());
        for (old, new) in [
            ("4,9", "9,4"),
            ("4,9", "4,9,9"),
            ("EP", "Shield"),
            ("pin passive", "pin input"),
            ("Dual_0_0", "Dual_0_1"),
            (r#"(name "EP")"#, r#"(hide yes) (name "EP")"#),
            (
                r#"(number "9")"#,
                r#"(number "9") (alternate "ALT" input line)"#,
            ),
        ] {
            assert!(
                Symbols.import(source.replace(old, new).as_bytes()).is_err(),
                "{new}"
            );
        }
        Ok(())
    }

    #[test]
    fn only_a_shared_supply_can_anchor_unit_local_rails_and_references() -> Result<()> {
        assert_eq!(sample("16,6,3,5")?[0].bonds, [["16", "6", "3", "5"]]);
        // Local first, common passive, style-specific rail, shared passive tap,
        // incompatible role, hidden supply and repeated membership.
        for bad in [
            "6,16",
            "17,3,5",
            "16,18",
            "16,17",
            "16,11",
            "16,10",
            "16,6,5;5,1",
        ] {
            assert!(sample(bad).is_err(), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn common_and_local_feedback_pads_match_only_with_one_unit_and_matching_styles() -> Result<()> {
        let source = r#"(kicad_symbol_lib(version 20260101)
            (symbol "Amp" (property "TIARA_Bonds" "6,1")
                (symbol "Amp_0_1" (pin output line(at 0 0 0)(length 1)(name "OUT")(number "6")))
                (symbol "Amp_1_1" (pin input line(at 0 1 0)(length 1)(name "FB")(number "1")))
                (symbol "Amp_1_2"
                    (pin output line(at 0 0 0)(length 1)(name "OUT")(number "6"))
                    (pin input line(at 0 1 0)(length 1)(name "FB")(number "1")))))"#;
        let symbols = Symbols.import(source.as_bytes())?;
        assert_eq!(symbols[0].bonds, [["6", "1"]]);
        assert_eq!(symbols[0].pins[0].unit, 0);
        for (old, new) in [
            ("Amp_0_1", "Amp_0_0"),
            ("Amp_1_2", "Amp_2_2"),
            ("Amp_1_1", "Amp_1_2"),
            ("Amp_1_1", "Amp_2_1"),
        ] {
            assert!(Symbols.import(source.replace(old, new).as_bytes()).is_err());
        }
        Ok(())
    }

    #[test]
    fn tri_state_feedback_rejects_another_driver_or_a_reversed_tap() -> Result<()> {
        for tap in ["12", "15"] {
            assert_eq!(sample(&format!("19,{tap}"))?[0].bonds, [["19", tap]]);
            assert!(sample(&format!("{tap},19")).is_err());
        }
        for bad in [
            "19,20", "19,11", "11,19", "19,12,20", "19,6", "19,4", "19,1",
        ] {
            assert!(sample(bad).is_err(), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn a_second_lead_of_one_output_needs_an_explicit_named_bond() -> Result<()> {
        let output = r#"(kicad_symbol_lib(version 20260101)
        (symbol "DualLead"(property "TIARA_Bonds" "6,7")
            (symbol "DualLead_1_1"
                (pin output line(at 0 0 0)(length 1)(name "OUT")(number "6"))
                (pin passive line(at 0 1 0)(length 1)(name "OUT")(number "7")))))"#;
        let tri_state = output.replace("pin output", "pin tri_state");
        let power = output.replace("pin output", "pin power_out");
        for source in [output, tri_state.as_str(), power.as_str()] {
            assert_eq!(Symbols.import(source.as_bytes())?[0].bonds, [["6", "7"]]);
            let unlinked = source.replace("6,7", "");
            assert!(Symbols.import(unlinked.as_bytes())?[0].bonds.is_empty());
        }
        for (role, source) in [
            ("output", output),
            ("tri_state", tri_state.as_str()),
            ("power_out", power.as_str()),
        ] {
            for (old, new) in [
                ("6,7", "7,6"),
                ("pin passive", "pin output"),
                ("pin passive", "pin tri_state"),
                ("pin passive", "pin power_out"),
                (r#"(name "OUT")(number "7")"#, r#"(name "AUX")(number "7")"#),
                (
                    r#"(name "OUT")(number "7")"#,
                    r#"(hide yes)(name "OUT")(number "7")"#,
                ),
                ("OUT", ""),
                ("OUT", "~"),
            ] {
                assert!(
                    Symbols.import(source.replace(old, new).as_bytes()).is_err(),
                    "{role}: {new}"
                );
            }
        }
        for tap in ["input", "bidirectional", "power_in"] {
            assert!(
                Symbols
                    .import(
                        power
                            .replace("pin passive", &format!("pin {tap}"))
                            .as_bytes()
                    )
                    .is_err()
            );
        }
        Ok(())
    }

    #[test]
    fn driver_must_be_first_and_unique_for_feedback_taps() -> Result<()> {
        assert_eq!(sample("11,12")?[0].bonds, [["11", "12"]]);
        assert_eq!(sample("11,15;6,7")?[0].bonds, [["11", "15"], ["6", "7"]]);
        for bad in [
            "12,11", "11,13", "11,12,13", "11,6", "11,1", "12,14", "15,11", "6,15", "15,12",
        ] {
            assert!(sample(bad).is_err(), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn supply_bonds_require_matching_visible_inputs() -> Result<()> {
        assert_eq!(sample("6,7")?[0].bonds, [["6", "7"]]);
        for bad in ["6,1", "3,7", "6,8", "6,10"] {
            assert!(sample(bad).is_err(), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn only_explicit_complete_groups_conduct() -> Result<()> {
        assert!(sample("")?[0].bonds.is_empty());
        assert_eq!(sample("1, 3")?[0].bonds, [["1", "3"]]);
        for bad in ["1", "1,1", "1,2;2,3", "1,", "1,4", "1,5", "1,9", "1,3;"] {
            assert!(sample(bad).is_err(), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn feedback_taps_bond_only_to_their_own_signed_channel() -> Result<()> {
        let symbol = |bonds: &str, roles: [&str; 2], out: &str, tap: &str, hide: &str| {
            let [driver, lead] = roles;
            format!(
                r#"(kicad_symbol_lib (version 20241209) (generator "tiara_test")
  (symbol "FB" (property "Reference" "U") (property "Value" "FB")
    (property "TIARA_Bonds" "{bonds}")
    (symbol "FB_1_1"
      (pin {driver} line (at 0 0 0) (length 2.54) (name "{out}")(number "1"))
      (pin {lead} line (at 0 -2.54 0) (length 2.54) {hide}(name "{tap}")(number "2")))))"#
            )
        };
        let bond = |out: &str, tap: &str| {
            Symbols.import(symbol("1,2", ["output", "passive"], out, tap, "").as_bytes())
        };
        for (out, tap) in [
            ("+OUT", "+FB"),
            ("-OUT", "-FB"),
            ("+OUT1", "+FB1"),
            ("-OUT2", "-FB2"),
            ("+OUT10", "+FB10"),
            ("OUT", "OUT"),
        ] {
            assert_eq!(bond(out, tap)?[0].bonds, [["1", "2"]], "{out} {tap}");
        }
        let unlinked = symbol("", ["output", "passive"], "+OUT", "+FB", "");
        assert!(Symbols.import(unlinked.as_bytes())?[0].bonds.is_empty());
        for (out, tap) in [
            ("+OUT", "-FB"),
            ("-OUT", "+FB"),
            ("+OUT1", "-FB1"),
            ("OUT", "FB"),
            ("+OUT", "FB"),
            ("OUT", "+FB"),
            ("+out", "+fb"),
            ("++OUT", "++FB"),
            ("+OUT ", "+FB "),
            (" +OUT", " +FB"),
            ("+OUT0", "+FB0"),
            ("+OUT01", "+FB01"),
            ("+OUT1", "+FB01"),
            ("+OUT-1", "+FB-1"),
            ("+OUT+1", "+FB+1"),
            ("+OUTA", "+FBA"),
            ("+OUT_1", "+FB_1"),
            ("+OUT\u{661}", "+FB\u{661}"),
            ("+OUT1", "+FB"),
            ("+OUT", "+FB1"),
            ("+OUT1", "+FB2"),
            ("-OUT12", "-FB21"),
            ("+FB", "+OUT"),
            ("-FB1", "-OUT1"),
            ("+OUT", "+SENSE"),
            ("+VOUT", "+VFB"),
            ("+OUT", "+OUT1"),
        ] {
            assert!(bond(out, tap).is_err(), "{out} {tap}");
        }
        for (bonds, roles, hide) in [
            ("2,1", ["output", "passive"], ""),
            ("1,2", ["tri_state", "passive"], ""),
            ("1,2", ["output", "power_in"], ""),
            ("1,2", ["output", "no_connect"], ""),
            ("1,2", ["power_in", "passive"], ""),
            ("1,2", ["output", "passive"], "(hide yes)"),
        ] {
            let text = symbol(bonds, roles, "+OUT", "+FB", hide);
            assert!(
                Symbols.import(text.as_bytes()).is_err(),
                "{bonds} {roles:?} {hide}"
            );
        }
        Ok(())
    }
}
