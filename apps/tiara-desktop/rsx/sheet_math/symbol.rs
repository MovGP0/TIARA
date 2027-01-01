use super::{Bounds, GRID, Point};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Default, Deserialize)]
pub(super) enum Rotation {
    #[default]
    None,
    Quarter,
    Half,
    ThreeQuarters,
}

impl From<u16> for Rotation {
    fn from(degrees: u16) -> Self {
        match degrees {
            90 => Self::Quarter,
            180 => Self::Half,
            270 => Self::ThreeQuarters,
            _ => Self::None,
        }
    }
}

impl Rotation {
    pub(super) const fn orient(self, point: Point, mirrored: bool) -> Point {
        let x = if mirrored { -point.x } else { point.x };
        let y = point.y;
        match self {
            Self::None => Point { x, y },
            Self::Quarter => Point { x: -y, y: x },
            Self::Half => Point { x: -x, y: -y },
            Self::ThreeQuarters => Point { x: y, y: -x },
        }
    }

    const fn bounds(self, area: Bounds, mirrored: bool) -> Bounds {
        // A quarter-turn preserves axis alignment, so the two opposite
        // corners still span both axes after mirroring and rotation.
        Bounds::between(
            self.orient(
                Point {
                    x: area.left,
                    y: area.top,
                },
                mirrored,
            ),
            self.orient(
                Point {
                    x: area.right,
                    y: area.bottom,
                },
                mirrored,
            ),
        )
    }
}

#[wasm_bindgen]
pub fn symbol_orientation(degrees: u16, mirrored: bool, x: f64, y: f64) -> Vec<f64> {
    let point = Rotation::from(degrees).orient(Point { x, y }, mirrored);
    vec![point.x, point.y]
}

#[wasm_bindgen]
pub fn symbol_oriented_bounds(
    degrees: u16,
    mirrored: bool,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) -> Vec<f64> {
    Rotation::from(degrees)
        .bounds(
            Bounds {
                left,
                top,
                right,
                bottom,
            },
            mirrored,
        )
        .coordinates()
}

// Compact coordinate buffers avoid serializing native symbol primitives,
// text metadata and catalogue records on each zoom or drag.
#[wasm_bindgen]
pub fn symbol_extent(
    body: &[f64],
    draft: bool,
    pins: &[f64],
    degrees: u16,
    mirrored: bool,
    x: f64,
    y: f64,
) -> Vec<f64> {
    let mut bounds = match *body {
        [left, top, right, bottom] => {
            let area = Bounds {
                left,
                top,
                right,
                bottom,
            };
            if draft { area.units(GRID) } else { area }
        }
        _ => Bounds {
            left: -3.5,
            top: -3.5,
            right: 3.5,
            bottom: 3.5,
        },
    };
    for &[pin_x, pin_y] in pins.as_chunks::<2>().0 {
        let at = Point { x: pin_x, y: pin_y };
        bounds = bounds.merge(Bounds::between(at, at));
    }
    let area = Rotation::from(degrees).bounds(bounds, mirrored);
    vec![area.left + x, area.top + y, area.right + x, area.bottom + y]
}

#[wasm_bindgen]
pub fn symbol_measurement(
    source: &[f64],
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    at_x: f64,
    at_y: f64,
) -> Result<Vec<f64>, JsError> {
    let [left, top, right, bottom] = *source else {
        return Err(JsError::new("Expected a complete symbol extent"));
    };
    let painted = Bounds {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    }
    .units(GRID);
    let bounds = painted.merge(Bounds {
        left,
        top,
        right,
        bottom,
    });
    Ok(vec![
        bounds.left,
        bounds.top,
        bounds.right,
        bounds.bottom,
        bounds.left + at_x,
        bounds.top + at_y,
        bounds.right + at_x,
        bounds.bottom + at_y,
    ])
}
