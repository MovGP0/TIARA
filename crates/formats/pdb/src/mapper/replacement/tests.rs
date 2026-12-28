use super::{Document, PackageMapper, PadPermutation, Pdb, io};
use crate::SectionKind;

fn mapper(section: SectionKind, unit: u32) -> PackageMapper<'static> {
    PackageMapper(Pdb {
        section,
        component: "demo",
        footprint: "old",
        unit,
    })
}

fn row(from: &[u32]) -> PadPermutation {
    PadPermutation {
        sources: from
            .iter()
            .enumerate()
            .map(|(index, source)| ((index + 1).to_string(), source.to_string()))
            .collect(),
    }
}

#[test]
fn only_absent_aliases_permit_a_second_catalogue() -> io::Result<()> {
    let old = mapper(SectionKind::Mixed, 1);
    let missing = Document::parse(b"[Mixed]\nDemo=another (A B)")?;
    assert!(
        old.checked(&missing, &[])
            .is_err_and(|why| why.kind() == io::ErrorKind::NotFound)
    );
    for data in [
        "old (A/2 B/2)",
        "old",
        "old (A/1 B/2); OLD (A/1 C/2)",
        "old (A NC); old (A NC NC)",
    ] {
        let contents = format!("[Mixed]\nDemo={data}");
        let db = Document::parse(contents.as_bytes())?;
        assert!(
            old.checked(&db, &[])
                .is_err_and(|why| why.kind() == io::ErrorKind::InvalidData),
            "{data}"
        );
    }
    Ok(())
}

#[test]
fn complete_replacement_identity_is_checked_across_documents() -> io::Result<()> {
    let db = Document::parse(b"[Mixed]\nDemo=old (A/1 B/1 C/2 D/2 NC)")?;
    let second = Document::parse(b"[Mixed]\nDemo=valid (A/1 B/1 D/2 C/2 NC); changed (A/1 B/1 C/2 E/2 NC); moved (B/1 A/1 C/2 D/2 NC)")?;
    let old = mapper(SectionKind::Mixed, 1);
    let swaps = [row(&[2, 1, 3, 4, 5])];
    let initial = old.checked(&db, &swaps)?;
    let other = |footprint, permutations: &[PadPermutation]| {
        PackageMapper(Pdb { footprint, ..old.0 }).checked(&second, permutations)
    };
    initial.validate_replacement(&other("valid", &swaps)?)?;
    for bad in [
        other("changed", &swaps)?,
        other("moved", &swaps)?,
        other("valid", &[])?,
    ] {
        assert!(initial.validate_replacement(&bad).is_err());
    }
    Ok(())
}

#[test]
fn allows_explicit_rearrangement_but_preserves_named_pads_and_multiplicity() -> io::Result<()> {
    let doc = Document::parse(b"[Mixed]\nDemo=old (A@G B@D C@D X@NC); new alias (C@G X@D B@D A@NC); fewer (A@G B@D C@NC X@NC); more (A@G B@D C@D X@G); changed (A@G B@D C@D Y@NC); missing (A@G B@D C@D); name (A@g B@D C@D X@NC)")?;
    let old = mapper(SectionKind::Mixed, 1);
    old.validate_replacement(&doc, "ALIAS", &[])?;
    let new = PackageMapper(Pdb {
        footprint: "new",
        ..old.0
    });
    let mapped = new.with_permutations(&doc, &[])?;
    assert_eq!(mapped.pads_by_name("D"), ["X", "B"]);
    assert_eq!(mapped.pads_by_name("G"), ["C"]);
    for bad in ["fewer", "more", "changed", "missing", "name"] {
        assert!(old.validate_replacement(&doc, bad, &[]).is_err(), "{bad}");
    }
    Ok(())
}

#[test]
fn checks_unplaced_units_and_shared_signals_without_expanding_the_unit_range() -> io::Result<()> {
    let doc = Document::parse(b"[Spice]\ndemo=old (A A/2 VCC NC); new (A/2 A/1 NC VCC); changed (A/1 B/2 VCC NC); absent (A/1 NC VCC NC); different (A/1 A/3 VCC NC); local (A/1 A/2 VCC/1 NC)\ndemo=huge (A/1 A/4294967295 VCC NC); same (A/4294967295 A/1 VCC NC)")?;
    let first = mapper(SectionKind::Spice, 1);
    first.validate_replacement(&doc, "new", &[])?;
    mapper(SectionKind::Spice, 2).validate_replacement(&doc, "new", &[])?;
    for invalid in ["changed", "absent", "different", "local", "huge"] {
        assert!(
            first.validate_replacement(&doc, invalid, &[]).is_err(),
            "{invalid}"
        );
    }
    for absent in [0, 3, u32::MAX] {
        assert!(
            mapper(SectionKind::Spice, absent)
                .validate_replacement(&doc, "new", &[])
                .is_err()
        );
    }
    let sparse = PackageMapper(Pdb {
        footprint: "huge",
        unit: u32::MAX,
        ..first.0
    });
    sparse.validate_replacement(&doc, "same", &[])?;
    Ok(())
}

#[test]
fn unresolved_and_conflicting_aliases_are_rejected_across_the_complete_definition() -> io::Result<()>
{
    let old = mapper(SectionKind::Mixed, 1);
    for input in [
        "demo=new (A)",
        "demo=old (A)",
        "demo=old (A); new",
        "demo=old; new (A)",
        "demo=old (1@A/1 2@B/2 3@NC); new (1@A/1 2@B/2 3@NC); OLD (1@A/1 2@NC 3@B/2)",
        "demo=old (A/1 B/2); new (A/1 B/2)\n[Mixed]\nDEMO=NEW (A/1 X/2)",
        "demo=old new (A NC); NEW (A NC NC)",
        "demo=old new (A NC); OLD (A NC NC)",
        "demo=old (A NC); new (1@A 1@NC)",
        "demo=old new (A/1 B(X\tY)/2)",
        "demo=old new (NC NC)",
    ] {
        let bytes = format!("[Mixed]\n{input}");
        let doc = Document::parse(bytes.as_bytes())?;
        assert!(
            old.validate_replacement(&doc, "new", &[]).is_err(),
            "{input}"
        );
    }
    let doc = Document::parse(b"[Mixed]\ndemo=OLD new TIARA NOPCB (A B); NEW old (1@A 2@B)")?;
    old.validate_replacement(&doc, "new", &[])?;
    for placeholder in ["nOpCb", "tiara"] {
        assert!(old.validate_replacement(&doc, placeholder, &[]).is_err());
        assert!(
            PackageMapper(Pdb {
                footprint: placeholder,
                ..old.0
            })
            .validate_replacement(&doc, "new", &[])
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn every_saved_row_must_be_a_bijection_on_all_pads_including_nc() -> io::Result<()> {
    let doc = Document::parse(b"[DigitalICs]\nDemo=old new (1/1@A 1/2@B 2@Y 0@NC)")?;
    let old = mapper(SectionKind::DigitalIcs, 2);
    let swaps = [row(&[2, 3, 1, 4]), row(&[4, 2, 3, 1])];
    old.validate_replacement(&doc, "new", &swaps)?;
    let mapped = PackageMapper(Pdb {
        footprint: "new",
        ..old.0
    })
    .with_permutations(&doc, &swaps)?;
    assert_eq!(mapped.pads_by_number(1), ["4"]);
    for bad in [
        row(&[2, 1, 3]),
        row(&[2, 1, 3, 3]),
        row(&[2, 1, 3, 5]),
        row(&[]),
    ] {
        assert!(
            old.validate_replacement(&doc, "new", &[swaps[0].clone(), bad])
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn rearrangement_is_allowed_only_outside_the_pads_touched_by_each_swap() -> io::Result<()> {
    let doc = Document::parse(b"[DigitalICs]\ndemo=old (1/1@A 1/2@A 2@V 0@NC); safe (1/1@A 1/2@A 0@NC 2@V); units (1/2@A 1/1@A 2@V 0@NC); signal (1/1@A 2@V 1/2@A 0@NC); movedNC (1/1@A 0@NC 2@V 1/2@A)")?;
    let old = mapper(SectionKind::DigitalIcs, 1);
    // Two rows that cancel electrically are still two saved swaps.
    let swaps = [row(&[2, 1, 3, 4]), row(&[2, 1, 3, 4])];
    old.validate_replacement(&doc, "safe", &swaps)?;
    for candidate in ["units", "signal", "movedNC"] {
        old.validate_replacement(&doc, candidate, &[])?;
        assert!(
            old.validate_replacement(&doc, candidate, &swaps).is_err(),
            "{candidate}"
        );
    }
    Ok(())
}
