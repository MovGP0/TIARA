use super::*;
use Corner::{Maximum, Minimum, Typical};

const SOURCE: &str = include_str!(concat!(env!("TIARA_TEST_FIXTURES"), "/IBIS/terminator.ibs"));

#[test]
fn terminator_selects_declared_corner_and_never_borrows_a_sibling_load() -> io::Result<()> {
    let source = DeviceLibrary::read(SOURCE.as_bytes())?;
    for (corner, r, upper, cap) in [
        (Typical, 100., 200., 10e-12),
        (Minimum, 80., 200., 8e-12),
        (Maximum, 120., 250., 10e-12),
    ] {
        let term = source.terminator("Line", "1", Some("Split"), corner)?;
        assert_eq!(term.rgnd, Some(r));
        assert_eq!(term.rpower, Some(upper));
        assert_eq!(term.rac, Some(50.));
        assert!((term.cac.unwrap_or_default() - cap).abs() < 1e-25);
        assert!(term.uses_power());
        assert!(!term.uses_ground_reference());
        assert!(!term.package_only());
        let pad = source.terminator("Line", "2", None, corner)?;
        assert!(pad.package_only());
        assert!(!pad.uses_power());
        assert_eq!(pad.rgnd, None);
    }
    assert!(
        source
            .terminator("Line", "1", Some("TERM"), Typical)
            .is_err()
    );
    assert!(source.receiver("Line", "1", None, Typical).is_err());
    Ok(())
}

#[test]
fn terminator_rejects_ambiguous_networks_and_unsupported_sections() {
    for (before, after, reason) in [
        ("[Rac] 50 NA NA", "", "[Rac]"),
        ("[Cac] 10p 8p NA", "", "[Cac]"),
        ("[Rgnd] 100 80 120", "[Rgnd] 0 80 120", "RGND"),
        ("[Rpower] 200 NA 250", "[Rpower] 200 NA -1", "RPOWER"),
        ("[Rac] 50 NA NA", "[Rac] NA NA NA", "RAC"),
        ("[Cac] 10p 8p NA", "[Cac] 10p 5p", "CAC"),
        ("[Rpower]", "[Rpower] 10 NA NA\n[Rpower]", "Duplicate"),
        ("[Rac]", "[Series Current]\n[Rac]", "SERIES CURRENT"),
        ("[Voltage Range] 3 2 4", "", "POWER"),
        ("[GND Clamp]", "[Pullup]", "PULLUP"),
        (
            "[GND Clamp]",
            "[GND Clamp Reference] 4 3 5\n[GND Clamp]",
            "POWER",
        ),
    ] {
        let text = SOURCE.replace(before, after);
        let source = DeviceLibrary::read(text.as_bytes());
        let result = source
            .as_ref()
            .map_err(ToString::to_string)
            .and_then(|lib| {
                lib.terminator("Line", "1", None, Typical)
                    .map_err(|why| why.to_string())
            });
        assert!(
            result.as_ref().is_err_and(|e| e.contains(reason)),
            "{after}: {result:?}"
        );
    }
}
