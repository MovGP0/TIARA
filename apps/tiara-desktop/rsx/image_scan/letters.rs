use super::{Bounds, Reading, templates::Alphabet};
use wasm_bindgen::prelude::*;

fn exclude(mask: &mut [u8], width: usize, stroke: usize, excluded: &[Bounds]) {
    let pad = stroke.div_ceil(2);
    let height = mask.len() / width;
    for bounds in excluded {
        let left = bounds.left.saturating_sub(pad);
        let right = bounds.right.saturating_add(pad + 1).min(width);
        if left >= right {
            continue;
        }
        let bottom = bounds.bottom.saturating_add(pad + 1).min(height);
        for y in bounds.top.saturating_sub(pad)..bottom {
            mask[y * width + left..y * width + right].fill(0);
        }
    }
}

// Eight-connected ink preserves narrow diagonals. Mark visited ink with 2 so
// the same mask can serve both flood fill and shape comparison.
fn components(mask: &mut [u8], width: usize) -> Vec<Bounds> {
    let height = mask.len() / width;
    let mut stack = Vec::new();
    let mut boxes = Vec::new();
    for start in 0..mask.len() {
        if mask[start] != 1 {
            continue;
        }
        mask[start] = 2;
        stack.push(start);
        let mut bounds = Bounds::point(start % width, start / width);
        while let Some(index) = stack.pop() {
            let (x, y) = (index % width, index / width);
            bounds.include(Bounds::point(x, y));
            for row in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for col in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    let neighbor = row * width + col;
                    if mask[neighbor] == 1 {
                        mask[neighbor] = 2;
                        stack.push(neighbor);
                    }
                }
            }
        }
        let (w, h) = (bounds.width(), bounds.height());
        if h > 96 || w > 128 || w > 10 * h || h > 14 * w {
            continue;
        }
        boxes.push(bounds);
        if boxes.len() > 2048 {
            return Vec::new();
        }
    }
    boxes
}

struct Word {
    bounds: Bounds,
    letters: Vec<Bounds>,
}

impl Word {
    fn distance(&self, next: Bounds) -> Option<f64> {
        let last = self.letters.last()?;
        let height = self.bounds.height().max(next.height()) as f64;
        let gap = next.left as f64 - self.bounds.right as f64 - 1.0;
        let offset = self.bounds.bottom.abs_diff(next.bottom) as f64;
        // A proportional space may be just 0.4 cap heights. Allow wider gaps
        // only for narrow glyphs and decimal points in fixed-pitch fonts.
        let separation = if (last.height().min(next.height()) as f64) < 0.35 * height {
            0.63
        } else if (last.width().min(next.width()) as f64) < 0.4 * height {
            0.50
        } else {
            0.375
        };
        let sign = last.aspect() >= 2.5 && last.width() as f64 <= height;
        let tolerance = if sign { 0.6 } else { 0.4 };
        (gap >= -0.15 * height && gap <= separation * height && offset <= tolerance * height)
            .then_some(gap + offset)
    }

    fn read(&self, alphabet: &Alphabet, mask: &[u8], stride: usize) -> Option<Reading> {
        if self.bounds.height() < 7 || self.letters.len() > 48 {
            return None;
        }
        // Descenders such as the p in 2.2pF fall below the line of digits.
        let mut bottoms = self
            .letters
            .iter()
            .filter(|b| b.height() * 2 >= self.bounds.height())
            .map(|b| b.bottom)
            .collect::<Vec<_>>();
        bottoms.sort_unstable();
        let baseline = *bottoms.get(bottoms.len().checked_sub(1)? / 2)?;
        let mut text = String::new();
        let mut total = 0.0;
        for &letter in &self.letters {
            let (ch, score) = alphabet.classify(mask, stride, letter, self.bounds, baseline)?;
            if score < 0.55 {
                return None;
            }
            text.push(ch);
            total += score;
        }
        let score = total / self.letters.len() as f64;
        let number = text.strip_prefix(['+', '-']).unwrap_or(&text);
        let digits = number.strip_prefix('.').unwrap_or(number);
        let valid = text.starts_with(|c: char| c.is_ascii_alphabetic())
            || digits.starts_with(|c: char| c.is_ascii_digit());
        (score >= 0.70 && valid).then_some(Reading {
            text,
            score,
            bounds: self.bounds,
        })
    }
}

fn words(mut boxes: Vec<Bounds>) -> Vec<Word> {
    boxes.sort_by_key(|b| b.left);
    let mut result = Vec::<Word>::new();
    for bounds in boxes {
        let best = result
            .iter_mut()
            .filter_map(|word| word.distance(bounds).map(|d| (word, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((word, _)) = best {
            word.bounds.include(bounds);
            word.letters.push(bounds);
        } else {
            result.push(Word {
                bounds,
                letters: vec![bounds],
            });
        }
    }
    result
}

#[wasm_bindgen]
pub struct SchematicLabelReader(Alphabet);

#[wasm_bindgen]
impl SchematicLabelReader {
    #[wasm_bindgen(constructor)]
    pub fn new(chars: &str, cell: usize, rgba: &[u8]) -> Self {
        Self(Alphabet::from_canvas(chars, cell, rgba))
    }

    // Taking ownership of the copied WASM buffer leaves the original scan intact.
    pub fn read(
        &self,
        width: usize,
        height: usize,
        stroke: usize,
        ink: Vec<u8>,
        excluded: &str,
    ) -> Result<String, JsError> {
        if width == 0 || height == 0 || width.checked_mul(height) != Some(ink.len()) {
            return Ok("[]".to_owned());
        }
        let boxes: Vec<Bounds> = serde_json::from_str(excluded)?;
        Ok(serde_json::to_string(
            &self.recognize(width, stroke, ink, &boxes),
        )?)
    }

    /// Keep the raster and intermediate detections in WebAssembly. Only the
    /// final editable circuit and its warnings cross the browser boundary.
    pub fn scan(&self, width: usize, height: usize, rgba: &[u8]) -> Result<String, JsError> {
        use super::associate::{Detection, associate_schematic_labels};
        if !(16..=2048).contains(&width)
            || !(16..=2048).contains(&height)
            || width * height * 4 != rgba.len()
        {
            return Err(JsError::new(
                "Choose a circuit image between 16 and 2048 pixels per side.",
            ));
        }
        let mut ink = vec![0; width * height];
        let stroke = super::schematic_image_mask(width, rgba, &mut ink)?;
        let symbols: Vec<Detection> =
            serde_json::from_str(&crate::image_symbols::detect_image_symbols(
                i32::try_from(width)?,
                i32::try_from(height)?,
                stroke as f64,
                &ink,
            )?)?;
        if symbols.len() > 128 {
            return Err(JsError::new("Crop to a circuit with up to 128 components."));
        }
        let wires = super::wires::detect(
            width,
            height,
            stroke,
            &ink,
            symbols
                .iter()
                .map(|symbol| (symbol.bounds, symbol.a, symbol.b)),
        )?;
        let excluded = symbols
            .iter()
            .map(|symbol| symbol.bounds)
            .chain(wires.iter().map(|wire| Bounds {
                left: wire.a.x,
                right: wire.b.x,
                top: wire.a.y,
                bottom: wire.b.y,
            }))
            .collect::<Vec<_>>();
        let readings = self.recognize(width, stroke, ink, &excluded);
        associate_schematic_labels(&symbols, wires, readings)
    }
}

impl SchematicLabelReader {
    fn recognize(
        &self,
        width: usize,
        stroke: usize,
        ink: Vec<u8>,
        boxes: &[Bounds],
    ) -> Vec<Reading> {
        let mut mask = ink.into_boxed_slice();
        exclude(&mut mask, width, stroke, boxes);
        let mut results = words(components(&mut mask, width))
            .iter()
            .filter_map(|word| word.read(&self.0, &mask, width))
            .collect::<Vec<_>>();
        results.sort_by_key(|reading| reading.bounds.top);
        let mut rest = results.as_mut_slice();
        while let Some(first) = rest.first() {
            let line = first.bounds;
            let end = rest.partition_point(|r| {
                ((r.bounds.top - line.top) as f64) < 0.35 * line.height() as f64
            });
            let (row, tail) = rest.split_at_mut(end);
            row.sort_by_key(|reading| reading.bounds.left);
            rest = tail;
        }
        results
    }
}
