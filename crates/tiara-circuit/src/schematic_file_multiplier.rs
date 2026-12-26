//! Three-terminal analog multiplier. The two inputs load their sources
//! independently, even when both inputs are tied to the same signal.
use super::properties::{NominalValue, scalar_offset};

pub const TAG: u16 = 0x044a;
const LAYOUT: &str = "its native multiplier property layout is incomplete or unsupported";

#[derive(Debug, Clone)]
pub struct Model {
    pub(crate) resistance: f64,
    pub(crate) gain: f64,
}

pub(super) fn read(version: u16, body: &[u8]) -> Result<Model, &'static str> {
    // Revision 0x42 stores three state-prefixed doubles. The common reader
    // already stepped past the state byte of the first input resistance.
    if version != 0x42 {
        return Err(LAYOUT);
    }
    let start = scalar_offset(version, body)
        .and_then(|n| n.checked_sub(1))
        .ok_or(LAYOUT)?;
    let mut fields = &body[start..];
    let mut field = |state| {
        let bytes = fields.strip_prefix(&[state]).ok_or(LAYOUT)?;
        let (value, _, rest) = NominalValue::read_scalar(version, bytes, false).ok_or(LAYOUT)?;
        fields = rest;
        Ok::<_, &'static str>(value.number)
    };
    let first = field(1)?;
    let second = field(0)?;
    let gain = field(0)?;
    if !fields.is_empty() {
        return Err(LAYOUT);
    }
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
    use crate::schematic_document::{Pin, Point, Sheet, WireKind};
    use crate::schematic_file::{NativeRecord, load_component_record};
    use crate::symbol_library::SymbolLibrary;

    fn body(r1: f64, r2: f64, gain: f64) -> Vec<u8> {
        // Empty instance, package, name, swap and metadata tables.
        let mut bytes = vec![0; 6];
        bytes.extend([1, 0, 1, 0]);
        bytes.extend([0; 1 + 5 + 2 + 4 + 1 + 4 + 1 + 4 + 21]);
        bytes.extend([1, 0]);
        bytes.extend([0; 4 + 2]);
        bytes.extend([1, 0]);
        for (state, value) in [(1, r1), (0, r2), (0, gain)] {
            bytes.push(state);
            bytes.extend(value.to_le_bytes());
        }
        bytes
    }

    fn sheet(body: &[u8]) -> Sheet {
        let mut data = vec![0; 9];
        data.extend([3, b'U', b'9', 0]);
        data.extend(body);
        let record = NativeRecord {
            tag: TAG,
            version: 0x42,
            data,
        };
        let mut symbols = SymbolLibrary::default();
        let mut sheet = Sheet::default();
        load_component_record(&mut sheet, &record, 0, Some(&mut symbols)).unwrap();
        assert_eq!(symbols.cached_native_drawing(TAG).unwrap().pins.len(), 3);
        let origin = Point::new(0, 0);
        sheet.place_pinned("GND", origin, vec![Pin::new("1", origin)]);
        sheet.draw_wire(origin, Point::new(-1, 0), WireKind::Wire);
        for (x, y) in [(0, 3), (0, 5), (8, 4)] {
            sheet.draw_wire(Point::new(x, y), Point::new(x + 1, y), WireKind::Wire);
            sheet.place_pinned_with_value(
                "R",
                origin,
                vec![
                    Pin::new("1", Point::new(x + 1, y)),
                    Pin::new("2", Point::new(-1, 0)),
                ],
                "1k",
            );
        }
        sheet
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
