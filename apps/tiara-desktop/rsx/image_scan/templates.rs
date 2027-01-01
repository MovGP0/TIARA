use super::Bounds;

const COLUMNS: usize = 12;
const ROWS: usize = 16;
type Shape = [f64; COLUMNS * ROWS];

// Project each source pixel onto a 12 by 16 grid. In units of 1/width
// horizontally and 1/height vertically, overlap areas are integer counts.
// The common scale cancels when normalizing for cosine similarity.
fn shape(mask: &[u8], stride: usize, bounds: Bounds) -> Shape {
    let mut cells = [0.0; COLUMNS * ROWS];
    let w = bounds.width();
    let h = bounds.height();
    for y in 0..h {
        let top = y * ROWS;
        let bottom = top + ROWS;
        let start = (y + bounds.top) * stride + bounds.left;
        for x in 0..w {
            if mask[start + x] == 0 {
                continue;
            }
            let left = x * COLUMNS;
            let right = left + COLUMNS;
            for row in top / h..bottom.div_ceil(h) {
                let overlap = bottom.min((row + 1) * h) - top.max(row * h);
                for col in left / w..right.div_ceil(w) {
                    let span = right.min((col + 1) * w) - left.max(col * w);
                    cells[row * COLUMNS + col] += (overlap * span) as f64;
                }
            }
        }
    }
    let norm = cells.iter().map(|v| v * v).sum::<f64>().sqrt();
    cells.map(|v| v / norm)
}

struct Glyph {
    text: char,
    vector: Shape,
    aspect: f64,
    relative_height: f64,
}

pub(super) struct Alphabet(Vec<Glyph>);

fn cell_bounds(
    mask: &[u8],
    stride: usize,
    row: usize,
    column: usize,
    cell: usize,
) -> Option<Bounds> {
    let mut bounds: Option<Bounds> = None;
    for y in row * cell..(row + 1) * cell {
        for x in column * cell..(column + 1) * cell {
            if mask[y * stride + x] != 0 {
                let pixel = Bounds::point(x, y);
                bounds.get_or_insert(pixel).include(pixel);
            }
        }
    }
    bounds
}

impl Alphabet {
    pub(super) fn from_canvas(chars: &str, cell: usize, rgba: &[u8]) -> Self {
        let mut glyphs = Vec::new();
        let stride = chars.chars().count().saturating_mul(cell);
        if stride == 0 || cell > 128 {
            return Self(glyphs);
        }
        // Keep both a light and a heavy cut of each antialiased glyph.
        for threshold in [100, 128] {
            let mask = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| u8::from(p[3] >= threshold))
                .collect::<Vec<_>>();
            for row in 0..mask.len() / stride / cell {
                let mut cap_height = 1;
                for (column, text) in chars.chars().enumerate() {
                    let Some(bounds) = cell_bounds(&mask, stride, row, column, cell) else {
                        continue;
                    };
                    if column == 0 {
                        cap_height = bounds.height();
                    }
                    glyphs.push(Glyph {
                        text,
                        vector: shape(&mask, stride, bounds),
                        aspect: bounds.aspect(),
                        relative_height: bounds.height() as f64 / cap_height as f64,
                    });
                }
            }
        }
        Self(glyphs)
    }

    pub(super) fn classify(
        &self,
        mask: &[u8],
        stride: usize,
        bounds: Bounds,
        word: Bounds,
        baseline: usize,
    ) -> Option<(char, f64)> {
        let aspect = bounds.aspect();
        let relative_height = bounds.height() as f64 / word.height() as f64;
        if relative_height <= 0.32 {
            // At small sizes a minus and a decimal can have identical pixel shapes.
            let level = (bounds.top + bounds.bottom + 1 - 2 * word.top) as f64
                / (2 * (baseline - word.top + 1)) as f64;
            return if level >= 0.76 && (0.45..=2.0).contains(&aspect) {
                Some(('.', 0.85))
            } else if (0.25..0.76).contains(&level) && aspect > 1.4 {
                Some(('-', 0.85))
            } else {
                None
            };
        }
        let vector = shape(mask, stride, bounds);
        let mut best = None;
        let mut score = 0.0;
        for glyph in &self.0 {
            let penalty = 0.28_f64.mul_add(
                (aspect / glyph.aspect).ln().abs(),
                0.35 * (relative_height - glyph.relative_height).abs(),
            );
            if 1.0 - penalty <= score {
                continue;
            }
            let similarity = glyph
                .vector
                .iter()
                .zip(&vector)
                .map(|(a, b)| a * b)
                .sum::<f64>();
            if similarity - penalty > score {
                score = (similarity - penalty).min(1.0);
                best = Some((glyph.text, score));
            }
        }
        best
    }
}
