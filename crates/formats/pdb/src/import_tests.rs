//! Package mapping from synthetic package databases (TIARA-8a4.36.20.5).

use crate::{Pdb, SectionKind};
use tiara_circuit::package::Package;
use tiara_format_ports::Import;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Import component `demo` from `$section` with alias `$footprint` and unit `$unit`.
macro_rules! import {
    ($section:ident, $footprint:literal, $unit:literal, $source:expr) => {
        Pdb {
            section: SectionKind::$section,
            component: "demo",
            footprint: $footprint,
            unit: $unit,
        }
        .import($source)
    };
}

/// The same pin list read under every section that interprets the prefix.
const SHARED_TOKENS: &[u8] = b"[mixed]\n\
    Demo=SOP (2@A 1@B 3@C)\n\
    [DIGITALICS]\n\
    demo=sop (2@A 1@B 3@C)\n\
    [bjt]\n\
    DEMO=Sop (B C E)\n";

#[test]
fn prefixes_are_pads_in_mixed_and_logical_pins_in_digital_ics() -> TestResult {
    let mixed: Package = import!(Mixed, "sop", 1, SHARED_TOKENS)?;
    assert_eq!(mixed.pads_by_name("A"), ["2"]);
    assert_eq!(mixed.pads_by_name("B"), ["1"]);
    assert_eq!(mixed.pads_by_name("C"), ["3"]);

    // Token position is the physical pad; the prefix is the logical pin.
    let digital: Package = import!(DigitalIcs, "sop", 1, SHARED_TOKENS)?;
    assert_eq!(digital.pads_by_number(2), ["1"]);
    assert_eq!(digital.pads_by_number(1), ["2"]);
    assert_eq!(digital.pads_by_number(3), ["3"]);
    assert!(digital.pads_by_number(4).is_empty());

    let bjt: Package = import!(Bjt, "sop", 1, SHARED_TOKENS)?;
    assert_eq!(bjt.pads_by_name("B"), ["1"]);
    assert_eq!(bjt.pads_by_name("C"), ["2"]);
    assert_eq!(bjt.pads_by_name("E"), ["3"]);
    Ok(())
}

#[test]
fn bare_terminals_take_ordinal_pads_and_terminal_names_are_exact() -> TestResult {
    let source: &[u8] = b"[Diode]\ndemo=sod (K A)\n[OtherSC]\ndemo=sod (A@K K@A)\n";
    let diode: Package = import!(Diode, "SOD", 1, source)?;
    assert_eq!(diode.pads_by_name("K"), ["1"]);
    assert_eq!(diode.pads_by_name("A"), ["2"]);
    assert!(diode.pads_by_name("k").is_empty());

    // Explicit pad names can be the opposite of the terminal they carry.
    let other: Package = import!(OtherSc, "sod", 1, source)?;
    assert_eq!(other.pads_by_name("K"), ["A"]);
    assert_eq!(other.pads_by_name("A"), ["K"]);
    assert!(other.pads_by_name("a").is_empty());
    Ok(())
}

#[test]
fn selects_exact_alias_and_keeps_named_and_repeated_pads() -> TestResult {
    let source: &[u8] = b"[FET]\n\
        demox=sop (9@G 9@D 9@S)\n\
        Demo=SOP8 xsop (1@G 2@D 3@S); DPAK Sop (G@G TAB@D D2@D S@S)\n\
        demo2=sop (8@G 8@D 8@S)\n";
    let fet: Package = import!(Fet, "sop", 1, source)?;
    assert_eq!(fet.pads_by_name("G"), ["G"]);
    assert_eq!(fet.pads_by_name("D"), ["TAB", "D2"]);
    assert_eq!(fet.pads_by_name("S"), ["S"]);

    let sop8: Package = import!(Fet, "sop8", 1, source)?;
    assert_eq!(sop8.pads_by_name("D"), ["2"]);
    assert!(import!(Fet, "so", 1, source).is_err());
    Ok(())
}

#[test]
fn digital_ics_count_unconnected_pads_and_keep_repeated_pins() -> TestResult {
    let source: &[u8] = b"[DigitalICs]\ndemo=dip (1@A 0@NC 2@Y 0@NC 2@Y 3@GND)\n";
    let digital: Package = import!(DigitalIcs, "DIP", 1, source)?;
    assert_eq!(digital.pads_by_number(1), ["1"]);
    assert_eq!(digital.pads_by_number(2), ["3", "5"]);
    assert_eq!(digital.pads_by_number(3), ["6"]);
    assert!(digital.pads_by_number(4).is_empty());
    Ok(())
}

#[test]
fn qualified_terminals_belong_to_their_unit_and_unqualified_are_shared() -> TestResult {
    let source: &[u8] = b"[Mixed]\n\
        demo=so8 (1@OUT/1 2@IN/1 7@OUT/2 6@IN/2 4@VCC 8@VCC)\n\
        [DigitalICs]\n\
        demo=so8 (1/1@A 1/2@A 2@VCC)\n";
    let first: Package = import!(Mixed, "so8", 1, source)?;
    assert_eq!(first.pads_by_name("OUT"), ["1"]);
    assert_eq!(first.pads_by_name("IN"), ["2"]);
    assert_eq!(first.pads_by_name("VCC"), ["4", "8"]);
    let second: Package = import!(Mixed, "so8", 2, source)?;
    assert_eq!(second.pads_by_name("OUT"), ["7"]);
    assert_eq!(second.pads_by_name("IN"), ["6"]);
    assert_eq!(second.pads_by_name("VCC"), ["4", "8"]);

    let first: Package = import!(DigitalIcs, "so8", 1, source)?;
    assert_eq!(first.pads_by_number(1), ["1"]);
    assert_eq!(first.pads_by_number(2), ["3"]);
    let second: Package = import!(DigitalIcs, "so8", 2, source)?;
    assert_eq!(second.pads_by_number(1), ["2"]);
    assert_eq!(second.pads_by_number(2), ["3"]);
    Ok(())
}

#[test]
fn missing_section_component_alias_or_pin_list_fails() {
    let source: &[u8] = b"[BJT]\ndemo=sop (B C E)\n[Mixed]\nother=sop (1@A)\n";
    assert!(import!(Diode, "sop", 1, source).is_err());
    assert!(import!(Mixed, "sop", 1, source).is_err());
    assert!(import!(Bjt, "dip", 1, source).is_err());
    let bare: &[u8] = b"[Mixed]\ndemo=dip (1@A); sop\n";
    assert!(import!(Mixed, "sop", 1, bare).is_err());
}

#[test]
fn conflicting_duplicate_records_fail() {
    for source in [
        b"[Mixed]\ndemo=sop (1@A)\ndemo=sop (2@A)\n".as_slice(),
        b"[Mixed]\ndemo=sop (1@A)\n[BJT]\n[mixed]\nDEMO=SOP (2@A)\n",
        b"[Mixed]\ndemo=sop (1@A); SOP (2@A)\n",
    ] {
        assert!(import!(Mixed, "sop", 1, source).is_err(), "{source:?}");
    }
}

#[test]
fn malformed_selected_record_fails_but_unrelated_records_are_ignored() -> TestResult {
    let source: &[u8] = b"[Mixed]\n\
        other=sop (1@A\n\
        demo=sop (1@A 2@B)\n\
        [DigitalICs]\n\
        demo=sop (x@A)\n";
    let mixed: Package = import!(Mixed, "sop", 1, source)?;
    assert_eq!(mixed.pads_by_name("A"), ["1"]);
    assert_eq!(mixed.pads_by_name("B"), ["2"]);

    for source in [
        b"[Mixed]\ndemo=sop (1@A\n".as_slice(),
        b"[Mixed]\ndemo=sop (1@@A 2@B)\n",
        b"[Mixed]\ndemo=sop (1@ 2@B)\n",
    ] {
        assert!(import!(Mixed, "sop", 1, source).is_err(), "{source:?}");
    }
    assert!(import!(DigitalIcs, "sop", 1, source).is_err());
    Ok(())
}

#[test]
fn spice_shares_supplies_but_does_not_merge_units_with_an_implicit_first_unit() -> TestResult {
    let source = b"[Spice]\ndemo=so8 (@OUT 2@IN 3@IN/2 4@OUT/2 5@VSS 6@NC 7@VSS 8@R/W)\n";
    let first = import!(Spice, "so8", 1, source)?;
    assert_eq!(first.pads_by_name("OUT"), ["1"]);
    assert_eq!(first.pads_by_name("IN"), ["2"]);
    assert!(first.pads_by_name("NC").is_empty());
    let second = import!(Spice, "so8", 2, source)?;
    assert_eq!(second.id().unit, 2);
    assert_eq!(second.pads_by_name("OUT"), ["4"]);
    assert_eq!(second.pads_by_name("IN"), ["3"]);
    assert_eq!(second.pads_by_name("VSS"), ["5", "7"]);
    assert_eq!(second.pads_by_name("R/W"), ["8"]);
    assert!(import!(Spice, "so8", 3, source).is_err());
    Ok(())
}

#[test]
fn refuses_invalid_units_and_conflicts_even_outside_the_selected_unit() {
    for source in [
        b"[Mixed]\ndemo=sop (1@A 1@B)".as_slice(),
        b"[Mixed]\ndemo=sop (A 1@B/2)",
        b"[Mixed]\ndemo=sop (1@A 2@B/0)",
        b"[Mixed]\ndemo=sop (1@A 2@B/4294967296)",
        b"[Mixed]\ndemo=sop (1@A 2@\xff)",
        b"[Mixed]\ndemo=sop (1@NC 2@NC)",
        b"[Mixed]\ndemo=sop (1@OUT/2 2@VCC)",
    ] {
        assert!(import!(Mixed, "sop", 1, source).is_err(), "{source:?}");
    }
    assert!(import!(Mixed, "sop", 0, SHARED_TOKENS).is_err());
}

#[test]
fn identical_records_resolve_once_and_the_mapper_can_reuse_a_parsed_document() -> TestResult {
    use tiara_format_ports::ImportMapper;
    let bytes = b"[Mixed]\ndemo=sop (B C E)\nDEMO=SOP (1@B 2@C 3@E)\n";
    let doc = crate::codec::Document::parse(bytes)?;
    let selection = Pdb {
        section: SectionKind::Mixed,
        component: "demo",
        footprint: "sop",
        unit: 1,
    };
    let package = crate::mapper::PackageMapper(selection).to_model(&doc)?;
    assert_eq!(package, selection.import(bytes)?);
    assert_eq!(package.pads_by_name("C"), ["2"]);
    Ok(())
}

#[test]
fn schematic_only_alias_never_supplies_physical_pads() -> TestResult {
    let source = b"[Mixed]\ndemo=NOPCB (1@IN 2@OUT); SOT (2@IN 1@OUT)";
    assert!(import!(Mixed, "nopcb", 1, source).is_err());
    let package = import!(Mixed, "SOT", 1, source)?;
    assert_eq!(package.pads_by_name("IN"), ["2"]);
    Ok(())
}

#[test]
fn pin_permutations_move_logical_assignments_and_require_every_pad() -> TestResult {
    use tiara_circuit::package::PadPermutation;
    let doc = crate::codec::Document::parse(b"[DigitalICs]\ndemo=so (1/1@A 1/2@B 2@Y 0@NC)")?;
    let mapper = crate::mapper::PackageMapper(Pdb {
        section: SectionKind::DigitalIcs,
        component: "demo",
        footprint: "so",
        unit: 2,
    });
    let swap = |sources: &[u32]| PadPermutation {
        sources: sources
            .iter()
            .enumerate()
            .map(|(index, from)| ((index + 1).to_string(), from.to_string()))
            .collect(),
    };
    let package = mapper.with_permutations(&doc, &[swap(&[2, 3, 1, 4])])?;
    assert_eq!(package.pads_by_number(1), ["1"]);
    assert_eq!(package.pads_by_number(2), ["2"]);
    let twice = mapper.with_permutations(&doc, &[swap(&[2, 3, 1, 4]), swap(&[4, 2, 3, 1])])?;
    assert_eq!(twice.pads_by_number(1), ["4"]);
    for bad in [swap(&[1, 2, 3]), swap(&[2, 2, 3, 4]), swap(&[1, 2, 3, 5])] {
        assert!(mapper.with_permutations(&doc, &[bad]).is_err());
    }
    Ok(())
}
