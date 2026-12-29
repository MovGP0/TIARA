//! Three-terminal analog multiplier. The two inputs load their sources
//! independently, even when both inputs are tied to the same signal.
use super::properties::control_scalars;

pub const TAG: u16 = 0x044a;
const LAYOUT: &str = "its native multiplier property layout is incomplete or unsupported";

#[derive(Debug, Clone)]
pub struct Model {
    pub(crate) resistance: f64,
    pub(crate) gain: f64,
}

pub(super) fn read(version: u16, body: &[u8]) -> Result<Model, &'static str> {
    let [first, second, gain] = control_scalars::<3>(version, body).ok_or(LAYOUT)?;
    if ![first, second].iter().all(|r| r.is_finite() && *r > 0.0) {
        return Err("both multiplier input resistances must be finite and positive");
    }
    // All verified native examples use equal input resistances. They do
    // not distinguish which saved field belongs to the upper terminal.
    if first.to_bits() != second.to_bits() {
        return Err("unequal multiplier input resistances have no verified terminal order");
    }
    if !gain.is_finite() {
        return Err("the multiplier gain must be finite");
    }
    Ok(Model {
        resistance: first,
        gain,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_document::{Point, Sheet};
    use crate::schematic_file::control_tests;

    fn body(r1: f64, r2: f64, gain: f64) -> Vec<u8> {
        control_tests::body(&[r1, r2, gain])
    }

    fn sheet(body: &[u8]) -> Sheet {
        control_tests::sheet(TAG, body, [(0, 3), (0, 5), (8, 4)])
    }

    #[test]
    fn multiplier_loads_each_input_and_drives_the_third_terminal() {
        let sheet = sheet(&body(4000., 4000., 0.25));
        let part = &sheet.document().parts()[0];
        assert_eq!(
            part.pin_places(),
            [
                ("1", Point::new(0, 3)),
                ("2", Point::new(0, 5)),
                ("3", Point::new(8, 4))
            ]
        );
        let deck = crate::spice_netlist::of(sheet.document(), "product");
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        let id = part.id.number();
        assert_eq!(
            &deck.lines[..3],
            [
                format!("R_TIARA_X1_{id} 1 0 4e3"),
                format!("R_TIARA_X2_{id} 2 0 4e3"),
                "B_U9 3 0 V=2.5e-1*V(1)*V(2)".into()
            ]
        );
    }

    #[test]
    fn multiplier_refuses_unknown_layouts_and_unverified_terminal_order() {
        let valid = body(1e4, 1e4, 1.);
        for n in 0..valid.len() {
            assert!(read(0x42, &valid[..n]).is_err());
        }
        for index in [27, 18, 9] {
            let mut altered = valid.clone();
            altered[valid.len() - index] = 2;
            assert!(read(0x42, &altered).is_err());
        }
        assert!(read(0x43, &valid).is_err());
        assert!(read(0x42, &[valid, vec![0]].concat()).is_err());
        for bad in [
            body(0., 0., 1.),
            body(2., f64::INFINITY, 1.),
            body(1., 1., f64::NAN),
        ] {
            assert!(read(0x42, &bad).is_err());
        }
        let broken = sheet(&body(100., 500., 2.));
        let deck = crate::spice_netlist::of(broken.document(), "unknown order");
        assert!(
            deck.wanting
                .iter()
                .any(|issue| issue.contains("unequal multiplier"))
        );
        assert!(
            !deck
                .lines
                .iter()
                .any(|line| line.contains("TIARA_X") || line.starts_with('B'))
        );
    }
}
