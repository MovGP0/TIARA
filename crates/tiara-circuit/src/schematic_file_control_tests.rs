//! Synthetic revision 0x42 controls. Each terminal has its own load to ground.
use super::{NativeRecord, load_component_record};
use crate::schematic_document::{Pin, Point, Sheet, WireKind};
use crate::symbol_library::SymbolLibrary;

pub(super) fn body(values: &[f64]) -> Vec<u8> {
    // Empty instance, package, name, swap and metadata tables.
    let mut bytes = vec![0; 6];
    bytes.extend([1, 0, 1, 0]);
    bytes.extend([0; 1 + 5 + 2 + 4 + 1 + 4 + 1 + 4 + 21]);
    bytes.extend([1, 0]);
    bytes.extend([0; 4 + 2]);
    bytes.extend([1, 0]);
    for (index, value) in values.iter().enumerate() {
        bytes.push(u8::from(index == 0));
        bytes.extend(value.to_le_bytes());
    }
    bytes
}

pub(super) fn sheet(tag: u16, body: &[u8], terminals: [(i32, i32); 3]) -> Sheet {
    let mut data = vec![0; 9];
    data.extend([3, b'U', b'9', 0]);
    data.extend(body);
    let record = NativeRecord {
        tag,
        version: 0x42,
        data,
    };
    let mut symbols = SymbolLibrary::default();
    let mut sheet = Sheet::default();
    load_component_record(&mut sheet, &record, 0, Some(&mut symbols)).unwrap();
    assert_eq!(symbols.cached_native_drawing(tag).unwrap().pins.len(), 3);
    let origin = Point::new(0, 0);
    sheet.place_pinned("GND", origin, vec![Pin::new("1", origin)]);
    sheet.draw_wire(origin, Point::new(-1, 0), WireKind::Wire);
    for (x, y) in terminals {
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
