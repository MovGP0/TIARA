use super::Fixture;
use super::cern::{find, library};
use super::wiring::verify_wired_styles;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

// DIN EN 60617-7 figure 07-15-15 has an open notch at the magnet's
// outer end. A solid time-delay band cannot substitute for it.
fn magnet_count(drawing: &Drawing) -> usize {
    drawing
        .artwork
        .graphics
        .iter()
        .filter(|graphic| {
            let Geometry::Polyline { points } = &graphic.geometry else {
                return false;
            };
            let [
                top_left,
                top_right,
                right_foot,
                inner_right,
                notch_right,
                notch_left,
                inner_left,
                left_foot,
                end,
            ] = points.as_slice()
            else {
                return false;
            };
            graphic.fill == Fill::Outline
                && top_left == end
                && top_left[0] == left_foot[0]
                && top_right[0] == right_foot[0]
                && top_left[0] < inner_left[0]
                && inner_left[0] == notch_left[0]
                && notch_left[0] < notch_right[0]
                && notch_right[0] == inner_right[0]
                && inner_right[0] < top_right[0]
                && top_left[1] == top_right[1]
                && right_foot[1] == inner_right[1]
                && inner_right[1] == inner_left[1]
                && inner_left[1] == left_foot[1]
                && notch_right[1] == notch_left[1]
                && top_left[1].min(right_foot[1]) < notch_right[1]
                && notch_right[1] < top_left[1].max(right_foot[1])
                && inner_left[0] - left_foot[0] == right_foot[0] - inner_right[0]
        })
        .count()
}

#[test]
fn polarized_windings_keep_the_magnet_after_wiring_and_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("polarized.tsm");
    let items = library("Relays")?;
    for (name, windings) in [
        ("REL_COTO_2341", 1),
        ("REL_KEMET_EC2_NU", 1),
        ("REL_OMRON_G6A-2", 1),
        ("REL_OMRON_G6A-434", 1),
        ("REL_OMRON_G6AK-2", 2),
        ("REL_OMRON_G6AU-2", 1),
        ("REL_OMRON_G6B-1114P", 1),
        ("REL_OMRON_G6B-2014P", 1),
        ("REL_OMRON_G6B-2114P", 1),
        ("REL_OMRON_G6B-2214P", 1),
        ("REL_OMRON_G6C-1", 1),
        ("REL_OMRON_G6C-2", 1),
        ("REL_OMRON_G6E-134P", 1),
        ("REL_OMRON_G6H-2", 1),
        ("REL_OMRON_G6J-2", 1),
        ("REL_OMRON_G6J-Y", 1),
        ("REL_OMRON_G6K-2", 1),
        ("REL_OMRON_G6K-2F-RF", 1),
        ("REL_OMRON_G6K-2F-RF-T", 1),
        ("REL_OMRON_G6KU-2F-RF", 1),
        ("REL_OMRON_G6KU-2F-Y", 1),
        ("REL_OMRON_G6S-2", 1),
        ("REL_OMRON_G6S-2F", 1),
        ("REL_OMRON_G6S-2G", 1),
        ("REL_OMRON_G6SU-2G", 1),
        ("REL_PANASONIC_AGN200", 1),
        ("REL_PANASONIC_AGQ200A", 1),
        ("REL_PANASONIC_DK1A", 1),
        ("REL_PANASONIC_DK2A", 1),
        ("REL_PANASONIC_DS1E", 1),
        ("REL_PANASONIC_DS2E 1 Coil", 1),
        ("REL_PANASONIC_DSP1", 1),
        ("REL_PANASONIC_DSP2A-L2", 2),
        ("REL_PANASONIC_NC4D-JP", 1),
        ("REL_PANASONIC_S2", 1),
        ("REL_PANASONIC_S4EB", 1),
        ("REL_PANASONIC_SF4D", 1),
        ("REL_PANASONIC_SFS3", 1),
        ("REL_PANASONIC_SFS3_a", 1),
        ("REL_PANASONIC_SFS3_a [alt]", 1),
        ("REL_PANASONIC_SP2-P", 1),
        ("REL_PANASONIC_SP4-P", 1),
        ("REL_PANASONIC_ST1", 1),
        ("REL_PANASONIC_TQ2", 1),
        ("REL_PANASONIC_TQ2-2M", 1),
        ("REL_PANASONIC_TQ2-L2", 2),
        ("REL_PANASONIC_TX2", 1),
        ("REL_PANASONIC_TX2-TH", 1),
        ("REL_PANASONIC_TXS2-L", 1),
        ("REL_PANASONIC_TXS2SS", 1),
        ("REL_PICKERING_219-1-B-D", 1),
        ("REL_PICKERING_63-1-B", 1),
    ] {
        let item = find(&items, name)?;
        for unit in 1..=windings {
            let drawing = verify_wired_styles(item, unit, &path)?;
            assert_eq!(magnet_count(&drawing), 1, "{name} unit {unit}");
        }
    }
    // An off-delay band and a plain winding must not count as magnets.
    for name in ["REL_ENERDIS_OKTMS4R", "REL_OMRON_G5V-2"] {
        let drawing = verify_wired_styles(find(&items, name)?, 1, &path)?;
        assert_eq!(magnet_count(&drawing), 0, "{name}");
    }
    Ok(())
}
