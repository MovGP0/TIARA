//! Device names are only unique within one library. Keep the two identities
//! separate even when the visible pin names and geometry happen to match.
use super::Shape;
use std::collections::BTreeSet;
use tiara_circuit::symbol_library::{DEFAULT_LIBRARY, SymbolDrawing, SymbolLibrary};

fn eligible(drawing: &SymbolDrawing, count: usize) -> bool {
    let mut names = BTreeSet::new();
    let mut places = BTreeSet::new();
    drawing.pins.len() == count
        && !drawing.figures.is_empty()
        && drawing.pins.iter().all(|pin| {
            !pin.name.trim().is_empty()
                && names.insert(pin.name.to_ascii_lowercase())
                && places.insert(pin.offset)
        })
}

pub(super) fn choices(symbols: &SymbolLibrary, count: usize) -> Vec<Shape> {
    let mut shapes = Vec::new();
    symbols.visit_libraries(|name, drawings| {
        let library = (!name.eq_ignore_ascii_case(DEFAULT_LIBRARY)).then(|| name.to_owned());
        for (device, drawing) in drawings {
            if !device.is_empty() && eligible(drawing, count) {
                shapes.push(Shape {
                    library: library.clone(),
                    device: device.clone(),
                    pins: drawing.pins.iter().map(|pin| pin.name.clone()).collect(),
                    functions: Vec::new(),
                });
            }
        }
    });
    shapes
}

/// Check the actual installed drawing again before accepting a request.
pub(super) fn check(
    symbols: &mut SymbolLibrary,
    library: Option<&str>,
    device: &str,
    count: usize,
) -> Result<(), String> {
    let name = library.unwrap_or(DEFAULT_LIBRARY);
    if device.is_empty()
        || !symbols
            .library_names()
            .iter()
            .any(|n| n.eq_ignore_ascii_case(name))
        || !symbols
            .drawings_in(name)
            .get(device)
            .is_some_and(|drawing| eligible(drawing, count))
    {
        return Err("Choose a compatible macro shape.".into());
    }
    Ok(())
}
