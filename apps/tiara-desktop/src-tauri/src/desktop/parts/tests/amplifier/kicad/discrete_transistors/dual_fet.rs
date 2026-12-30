use super::{Component, Geometry, check_mosfet};

pub(in super::super) fn is_dual_fet(name: &str) -> bool {
    super::independent_pairs::contains(name)
        || super::directfet::dual(name)
        || super::is_so8_pair(name)
        || name.starts_with("Q_Dual_NMOS_")
        || name.starts_with("Q_Dual_PMOS_")
        || matches!(name, "DMC2053UVT" | "DMC3071LVT")
}

pub(in super::super) fn has_dual_drains(name: &str) -> bool {
    super::is_so8_pair(name)
        || matches!(
            name,
            "Q_Dual_NMOS_S1G1S2G2D2D2D1D1" | "Q_Dual_PMOS_S1G1S2G2D2D2D1D1"
        )
}

pub(super) fn check(component: &Component, name: &str) {
    if super::is_so8_pair(name) {
        super::so8::check(component, name);
        return;
    }
    // Package pins in numerical order, including both leads of each
    // independent drain on the eight-pin pairs.
    let complementary = name.starts_with("DMC") || name.starts_with("Q_Dual_NMOS_PMOS_");
    let (roles, units) = if complementary || name.ends_with("G1S2G2D2S1D1") {
        ("GSGDSD", "122211")
    } else if name.ends_with("S1G1D2S2G2D1") {
        ("SGDSGD", "112221")
    } else if name.ends_with("S1G1S2G2D2D1") {
        ("SGSGDD", "112221")
    } else {
        assert!(name.ends_with("S1G1S2G2D2D2D1D1"), "{name}");
        ("SGSGDDDD", "11222211")
    };
    assert_eq!(component.pins.len(), roles.len(), "{name}");
    for (index, (role, unit)) in roles.chars().zip(units.bytes()).enumerate() {
        let number = (index + 1).to_string();
        let pad = component
            .pins
            .iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} pad {number}"));
        assert_eq!(
            (pad.unit, pad.style),
            (u16::from(unit - b'0'), 0),
            "{name} pad {number}"
        );
        assert_eq!(pad.name, role.to_string(), "{name} pad {number}");
    }
    for unit in [1, 2] {
        let p_channel = name.starts_with("Q_Dual_PMOS_") || (complementary && unit == 2);
        check_mosfet(component, name, unit, if p_channel { -1 } else { 1 });
        if roles.len() == 8 {
            check_drain_link(component, name, unit);
        }
    }
    if name.starts_with("DMC") {
        let ratings = if name == "DMC2053UVT" {
            "4.6A/-3.2A Id (Vgs=4.5V/-4.5V, Ta=25°C), 20V/-20V Vds"
        } else {
            "4.6A/-3.3A Id (Vgs=10V/-10V, Ta=25°C), 30V/-30V Vds"
        };
        assert!(
            component.field("Description").starts_with(ratings),
            "{name}"
        );
        assert_eq!(component.field("Footprint"), "Package_TO_SOT_SMD:TSOT-23-6");
        assert_eq!(
            component.field("Datasheet"),
            format!("https://www.diodes.com/assets/Datasheets/{name}.pdf")
        );
    }
}

fn check_drain_link(component: &Component, name: &str, unit: u16) {
    assert_eq!(component.field("TIARA_Bonds"), "7,8;5,6");
    let tips: Vec<_> = component
        .pins
        .iter()
        .filter(|pin| pin.unit == unit && pin.name == "D")
        .map(|pin| {
            let [x, y] = pin.position_nm;
            [x, y - y.signum() * pin.length_nm]
        })
        .collect();
    assert_eq!(tips.len(), 2);
    assert_ne!(tips[0], tips[1]);
    for style in [1, 2] {
        assert!(component.artwork.graphics.iter().any(|g| {
            (g.unit == 0 || g.unit == unit) && g.style == style &&
                matches!(&g.geometry, Geometry::Polyline { points } if points.windows(2).any(|p|
                  (p[0] == tips[0] && p[1] == tips[1]) || (p[0] == tips[1] && p[1] == tips[0])))
        }), "{name} unit {unit} style {style} drain link");
    }
}
