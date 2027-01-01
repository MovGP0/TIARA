//! Schematic image preprocessing and recognition. Pixels and boxes are bounded
//! by the browser's image-size limit and fit exactly in a JavaScript number.
#![allow(
    clippy::cast_precision_loss,
    reason = "The wasm32 pixel indices fit exactly into f64."
)]

mod associate;
mod letters;
mod templates;
#[path = "../scan_math/wires.rs"]
mod wires;

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Bounds {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

impl Bounds {
    const fn point(x: usize, y: usize) -> Self {
        Self {
            left: x,
            right: x,
            top: y,
            bottom: y,
        }
    }

    fn include(&mut self, other: Self) {
        self.left = self.left.min(other.left);
        self.top = self.top.min(other.top);
        self.right = self.right.max(other.right);
        self.bottom = self.bottom.max(other.bottom);
    }

    const fn width(self) -> usize {
        self.right - self.left + 1
    }
    const fn height(self) -> usize {
        self.bottom - self.top + 1
    }
    fn aspect(self) -> f64 {
        self.width() as f64 / self.height() as f64
    }

    fn distance(self, other: Self) -> f64 {
        let dx = self
            .left
            .max(other.left)
            .saturating_sub(self.right.min(other.right));
        let dy = self
            .top
            .max(other.top)
            .saturating_sub(self.bottom.min(other.bottom));
        (dx as f64).hypot(dy as f64)
    }
}

#[derive(Serialize, Deserialize)]
struct Reading {
    text: String,
    #[serde(rename = "box")]
    bounds: Bounds,
    score: f64,
}

fn mode(votes: &[usize]) -> usize {
    let count = votes.iter().max();
    votes
        .iter()
        .position(|v| Some(v) == count)
        .unwrap_or_default()
}

// Sample perpendicular to long ink runs so letters contribute less than traces.
fn estimate_stroke(ink: &[u8], width: usize) -> usize {
    let height = ink.len() / width;
    let mut votes = [0; 13];
    for (i, &pixel) in ink.iter().enumerate() {
        if pixel == 0 {
            continue;
        }
        let x = i % width;
        let y = i / width;
        for (along, across, stride, span, extent, depth) in [
            (x, y, 1, width, width, height),
            (y, x, width, 1, height, width),
        ] {
            if (along != 0 && ink[i - stride] != 0)
                || across < 8
                || across + 8 >= depth
                || ink[i - 8 * span] == 0
                || ink[i + 8 * span] == 0
            {
                continue;
            }
            let mut n = 1;
            while n < votes.len() && along + n < extent && ink[i + n * stride] != 0 {
                n += 1;
            }
            if let Some(vote) = votes.get_mut(n) {
                *vote += 1;
            }
        }
    }
    match mode(&votes) {
        0 => 2,
        n => n,
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::suboptimal_flops,
    reason = "Positive weighted RGB fits a byte. Preserve JS rounding at half brightness."
)]
fn brightness(pixel: &[u8]) -> u8 {
    (0.299 * f64::from(pixel[0]) + 0.587 * f64::from(pixel[1]) + 0.114 * f64::from(pixel[2]))
        .round() as u8
}

/// Fill a caller-owned mask and return its estimated trace width.
#[wasm_bindgen]
pub fn schematic_image_mask(width: usize, rgba: &[u8], ink: &mut [u8]) -> Result<usize, JsError> {
    if width == 0
        || ink.is_empty()
        || !ink.len().is_multiple_of(width)
        || ink.len().checked_mul(4) != Some(rgba.len())
    {
        return Err(JsError::new("Invalid image dimensions."));
    }
    let mut histogram = [0; 256];
    for (pixel, output) in rgba.as_chunks::<4>().0.iter().zip(ink.iter_mut()) {
        *output = brightness(pixel);
        histogram[usize::from(*output)] += 1;
    }
    let background = mode(&histogram);
    let inverted = background < 128;
    let mut extreme = if inverted { 255 } else { 0 };
    let mut count = 0;
    while extreme != background {
        count += histogram[extreme];
        if count >= ink.len().div_ceil(1000) {
            break;
        }
        if inverted {
            extreme -= 1;
        } else {
            extreme += 1;
        }
    }
    for pixel in ink.iter_mut() {
        let twice = 2 * usize::from(*pixel);
        let sum = background + extreme;
        *pixel = u8::from(if inverted { twice > sum } else { twice < sum });
    }
    Ok(estimate_stroke(ink, width))
}
