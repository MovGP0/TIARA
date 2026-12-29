//! Native analog summer. Both inputs see the same resistance to virtual ground.
use super::properties::control_scalars;

pub const TAG: u16 = 0x044e;

#[derive(Debug, Clone)]
pub struct Model {
    pub(crate) resistance: f64,
    pub(crate) gain: f64,
}

pub(super) fn read(version: u16, body: &[u8]) -> Result<Model, &'static str> {
    let [resistance, feedback] = control_scalars::<2>(version, body)
        .ok_or("its native adder property layout is incomplete or unsupported")?;
    if ![resistance, feedback]
        .iter()
        .all(|r| r.is_finite() && *r > 0.0)
    {
        return Err("the adder input and feedback resistances must be finite and positive");
    }
    // Registry 0x24d (FUN_01d4b160) feeds an inverting summer into a
    // unity-gain inverter. Both input voltages contribute with a plus sign.
    let gain = feedback / resistance;
    if !gain.is_finite() || gain <= 0.0 {
        return Err("the adder gain must be finite and positive");
    }
    Ok(Model { resistance, gain })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_document::Point;
    use crate::schematic_file::control_tests::{body, sheet};

    const TERMINALS: [(i32, i32); 3] = [(0, 2), (2, 4), (4, 2)];

    #[test]
    fn adder_loads_both_inputs_and_scales_the_sum_by_the_resistance_ratio() {
        let circuit = sheet(TAG, &body(&[4000., 10_000.]), TERMINALS);
        let part = &circuit.document().parts()[0];
        assert_eq!(part.kind, "Adder");
        assert_eq!(
            part.pin_places(),
            [
                ("1", Point::new(0, 2)),
                ("2", Point::new(2, 4)),
                ("3", Point::new(4, 2)),
            ]
        );
        let deck = crate::spice_netlist::of(circuit.document(), "sum");
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        let id = part.id.number();
        assert_eq!(
            &deck.lines[..4],
            [
                format!("R_TIARA_ADD1_{id} 1 0 4e3"),
                format!("R_TIARA_ADD2_{id} 2 0 4e3"),
                format!("E_TIARA_ADD_{id} tiara_add_{id} 0 1 0 2.5e0"),
                format!("E_U9 3 tiara_add_{id} 2 0 2.5e0"),
            ]
        );
    }

    #[test]
    fn adder_uses_body_rotation_and_mirror_independently_of_the_caption() {
        let mut bytes = body(&[100_000., 100_000.]);
        bytes[..2].copy_from_slice(&[1, 1]);
        let circuit = sheet(TAG, &bytes, [(2, 0), (4, 2), (2, 4)]);
        assert_eq!(
            circuit.document().parts()[0].pin_places(),
            [
                ("1", Point::new(2, 0)),
                ("2", Point::new(4, 2)),
                ("3", Point::new(2, 4)),
            ]
        );
    }

    #[test]
    fn adder_rejects_unknown_layouts_and_invalid_ratios_without_stamping() {
        let valid = body(&[100., 500.]);
        for n in 0..valid.len() {
            assert!(read(0x42, &valid[..n]).is_err());
        }
        for index in [18, 9] {
            let mut altered = valid.clone();
            altered[valid.len() - index] = 2;
            assert!(read(0x42, &altered).is_err());
        }
        assert!(read(0x43, &valid).is_err());
        assert!(read(0x42, &[valid, vec![0]].concat()).is_err());
        for invalid in [
            [0., 1.],
            [1., -1.],
            [f64::NAN, 1.],
            [1., f64::INFINITY],
            [f64::MIN_POSITIVE, f64::MAX],
            [f64::MAX, f64::MIN_POSITIVE],
        ] {
            assert!(read(0x42, &body(&invalid)).is_err());
        }
        let circuit = sheet(TAG, &body(&[100., 0.]), TERMINALS);
        let deck = crate::spice_netlist::of(circuit.document(), "bad adder");
        assert!(deck.wanting.iter().any(|issue| issue.contains("adder")));
        assert!(
            !deck
                .lines
                .iter()
                .any(|line| line.contains("TIARA_ADD") || line.starts_with('E'))
        );
    }
}
