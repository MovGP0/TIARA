use super::{
    Fixture, Geometry, check, check_body_diode, check_igbt_arrows, find, library,
    verify_bonded_styles,
};

#[test]
fn discrete_igbts_keep_collector_emitter_diode_and_mounting_roles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("igbt.tsm");
    let items = library("Transistors")?;
    // The positions in each array are the CERN pad IDs, starting at one.
    // IXG's third populated lead is terminal 5 in the manufacturer's numbering.
    let gce = &["G", "C", "E"][..];
    let gec = &["G", "E", "C"][..];
    let egce = &["E", "G", "C", "E"][..];
    for (name, roles, diode) in [
        ("IHW30N160R2_v", gce, true),
        ("IHW30N160R2_h", &["G", "C", "E", "C"], true),
        ("IKW15N120BH6_h", &["G", "C", "E", "NC"], true),
        ("IKW15N120BH6_hflip", gce, true),
        ("IKW15N120BH6_v", gce, true),
        ("IXA12IF1200PB", gce, true),
        ("IXG50I4500KN", gec, false),
        ("IXGR32N170H1", gce, true),
        ("IXYL60N450", gec, false),
        ("IXGN200N170", egce, false),
        ("IXYN100N120C3", egce, false),
        ("IXYN100N120C3H1", egce, true),
    ] {
        let item = find(&items, name)?;
        let bonds: &[&[&str]] = match roles.get(3) {
            Some(&"C") => &[&["2", "4"]],
            Some(&"E") => &[&["1", "4"]],
            _ => &[],
        };
        let body = verify_bonded_styles(item, 1, &path, bonds)?;
        assert_eq!(body.pins.len(), roles.len(), "{name}");
        for (index, &role) in roles.iter().enumerate() {
            let kind = if role == "NC" {
                "no_connect"
            } else {
                "passive"
            };
            check(&body, &(index + 1).to_string(), role, kind)?;
        }
        check_igbt_arrows(&body, name)?;
        let family = if diode { "N-IGBT-D" } else { "N-IGBT" };
        check_body_diode(&body, &format!("{family} {name}"))?;
        let resistors=body.artwork.graphics.iter().filter(|g|matches!(&g.geometry,Geometry::Polyline{points} if points.len()==5 && points.first()==points.last())).count();
        assert_eq!(
            resistors,
            usize::from(name == "IXYL60N450"),
            "{name} series gate resistor"
        );
    }
    Ok(())
}
