use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

fn verify_dc_marks(body: &Drawing) -> Result<(), String> {
    // Each DC mark has a solid line and two equal dashes below it.
    let mut lines = Vec::new();
    let mut diagonal = None;
    for g in &body.artwork.graphics {
        if let Geometry::Polyline { points } = &g.geometry
            && let [start, end] = points.as_slice()
        {
            if start[1] == end[1] {
                lines.push((start[0], end[0], start[1]));
            } else {
                assert!(diagonal.replace((*start, *end)).is_none());
            }
        }
    }
    assert_eq!(lines.len(), 6);
    let Some(([x0, y0], [x1, y1])) = diagonal else {
        return Err("missing DC/DC diagonal".to_owned());
    };
    assert_eq!(x1 - x0, y1 - y0);
    assert!(x1 > x0);
    for &(left, right, y) in &lines[..3] {
        assert!(left >= x0 && right - x0 < y - y0 && y <= y1);
    }
    for &(left, right, y) in &lines[3..] {
        assert!(right <= x1 && left - x0 > y - y0 && y >= y0);
    }
    for [
        (left, right, top),
        (first, mid, lower),
        (next, last, bottom),
    ] in lines.as_chunks::<3>().0
    {
        assert_eq!((left, right, lower), (first, last, bottom));
        assert!(top > lower && left < mid && mid < next && next < right);
        assert_eq!(mid - first, last - next);
    }
    Ok(())
}

#[test]
fn eda_dc_modules_preserve_external_pins_and_separate_internal_contacts() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("eda-dc.tsm");
    for name in [
        "PCBM_EDA-02878-V2",
        "PCBM_EDA-02878-V3",
        "PCBM_EDA-03781-V1-0",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(symbol.on_board && symbol.include_in_bom && !symbol.exclude_from_sim);
        let (first, standard) = probe_unit(item, 1, 1, &[], &saved)?;
        let (second, iec) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(first, second);
        assert_eq!(standard.pins, iec.pins);
        assert_eq!(iec.pins.len(), 5);
        verify_dc_marks(&iec)?;
        for body in [&standard, &iec] {
            if name == "PCBM_EDA-03781-V1-0" {
                assert!(!symbol.field("Description").contains("TPS40303"));
                check(body, "1", "-Vin", "power_in")?;
                check(body, "2", "+Vin", "power_in")?;
                check(body, "3", "+Vout", "power_out")?;
                check(body, "4", "NC", "no_connect")?;
                check(body, "5", "-Vout", "power_out")?;
                let legend = labels(body);
                for internal in ["REC5-2415SRWZ/H4/A", "22,23", "2,3", "14", "16", "9,11 NC"] {
                    assert!(legend.contains(&internal));
                }
            } else {
                check(body, "2", "VI", "power_in")?;
                check(body, "3", "GND", "power_in")?;
                check(body, "4", "VO", "power_out")?;
                check(body, "7", "VADJ", "input")?;
                check(body, "10", "INH", "input")?;
            }
        }
    }
    Ok(())
}
