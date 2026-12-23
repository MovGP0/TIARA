//! Typed native shape and text records. The field layouts are verified by
//! `FUN_01797160`, `FUN_017967B0`, `FUN_017B3AB0`, and `FUN_017B3BE0`.

use crate::ddb_device::Place;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ShapeMode {
    Rectangle,
    Ellipse,
    QuarterArc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub mode: ShapeMode,
    pub from: Place,
    pub to: Place,
    pub stroke: [u8; 3],
    pub fill: Option<[u8; 3]>,
    /// Native drawing units. Zero selects a cosmetic pen.
    pub width: u16,
}

/// Kind 104: a closed polygon with vertices relative to its stored origin.
/// `FUN_01a9ac70`, `FUN_01a9d640`, and `FUN_017967b0` establish the layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Polygon {
    pub points: Vec<Place>,
    pub stroke: [u8; 3],
    pub fill: Option<[u8; 3]>,
    pub width: u16,
}

impl Polygon {
    #[must_use]
    pub fn decode(body: &[u8]) -> Option<Self> {
        let count = usize::try_from(short(body, 18)?).ok()?;
        if 20 + 4 * count != body.len() || count == 0 {
            return None;
        }
        let origin = point(body, 0)?;
        let points = (0..count)
            .map(|index| {
                let relative = point(body, 20 + 4 * index)?;
                Some(Place {
                    x: origin.x.checked_add(relative.x)?,
                    y: origin.y.checked_add(relative.y)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let fill = number(body, 12)?;
        Some(Self {
            points,
            stroke: rgb(number(body, 8)?)?,
            fill: if fill == 0xffff_fffe {
                None
            } else {
                Some(rgb(fill)?)
            },
            width: u16::try_from(short(body, 16)?).ok()?,
        })
    }
}

impl Shape {
    #[must_use]
    pub fn decode(body: &[u8]) -> Option<Self> {
        if body.len() != 19 {
            return None;
        }
        let mode = match body[0] {
            0 => ShapeMode::Rectangle,
            1 => ShapeMode::Ellipse,
            2 => ShapeMode::QuarterArc,
            _ => return None,
        };
        let fill = number(body, 13)?;
        Some(Self {
            mode,
            from: point(body, 1)?,
            to: point(body, 5)?,
            stroke: rgb(number(body, 9)?)?,
            fill: if fill == 0xffff_fffe {
                None
            } else {
                Some(rgb(fill)?)
            },
            width: u16::try_from(short(body, 17)?).ok()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    /// Raw short-string bytes. The format has no per-record ANSI code page.
    pub bytes: Vec<u8>,
    pub font: String,
    pub at: Place,
    pub bold: bool,
    pub italic: bool,
    pub color: [u8; 3],
    scale_bits: u64,
    owned: Option<FormattedText>,
    right_center: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TextRange {
    /// Character indexes in the stripped display string, not UTF-8 bytes.
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedText {
    pub text: String,
    pub overbars: Vec<TextRange>,
}

impl Text {
    /// Creates Unicode text for a TIARA-owned symbol in native drawing units.
    #[must_use]
    pub fn owned(text: String, at: Place) -> Self {
        Self::owned_label(
            FormattedText {
                text,
                overbars: Vec::new(),
            },
            at,
            6.0,
        )
    }

    pub(crate) fn owned_label(text: FormattedText, at: Place, units: f64) -> Self {
        Self {
            bytes: Vec::new(),
            font: "Segoe UI".into(),
            at,
            bold: false,
            italic: false,
            color: [0, 0, 0],
            scale_bits: (units * 3.0 / 32.0).to_bits(),
            owned: Some(text),
            right_center: None,
        }
    }

    /// Native catalogue labels use a side anchor and vertical centering.
    /// TINA supplies the font through its drawing context. TIARA uses its
    /// default UI font at 90 percent of the six-unit symbol text size.
    pub(crate) fn catalogue(bytes: Vec<u8>, at: Place, right: bool) -> Self {
        Self {
            bytes,
            font: "Segoe UI".into(),
            at,
            bold: false,
            italic: false,
            color: [0, 0, 0],
            scale_bits: (6.0_f64 * 0.9 * 3.0 / 32.0).to_bits(),
            owned: None,
            right_center: Some(right),
        }
    }

    /// None for DDB top-left text; otherwise the catalogue's right-side flag.
    #[must_use]
    pub const fn right_center(&self) -> Option<bool> {
        self.right_center
    }
    #[must_use]
    pub fn decode(body: &[u8]) -> Option<Self> {
        let mut at = 0;
        let bytes = short_string(body, &mut at)?.to_vec();
        let font = short_string(body, &mut at)?;
        if !font.is_ascii() || font.iter().any(u8::is_ascii_control) {
            return None;
        }
        let font = std::str::from_utf8(font).ok()?.to_owned();
        let tail = body.get(at..)?;
        if tail.len() != 18 || tail[12] > 1 || tail[13] > 1 {
            return None;
        }
        let scale = f64::from_le_bytes(tail.get(4..12)?.try_into().ok()?);
        if !scale.is_finite() || scale <= 0.0 || scale * (32.0 / 3.0) > f64::from(i32::MAX) {
            return None;
        }
        Some(Self {
            bytes,
            font,
            at: point(tail, 0)?,
            bold: tail[12] != 0,
            italic: tail[13] != 0,
            color: rgb(number(tail, 14)?)?,
            scale_bits: scale.to_bits(),
            owned: None,
            right_center: None,
        })
    }

    #[must_use]
    pub const fn scale(&self) -> f64 {
        f64::from_bits(self.scale_bits)
    }

    /// The native draw context uses eight points at a 96-DPI logical base.
    #[must_use]
    pub fn em_size(&self) -> f64 {
        self.scale() * (32.0 / 3.0)
    }

    /// Place upright glyphs by transforming their measured center. The native
    /// draw caches rounded whole-unit extents, then halves them with integer
    /// division in `FUN_017B34E0` and `FUN_017B35D0`.
    #[must_use]
    pub fn anchor(
        &self,
        width: f64,
        height: f64,
        rotation: crate::schematic_document::Rotation,
        mirrored: bool,
    ) -> Option<(f64, f64)> {
        use crate::schematic_document::Rotation;
        if [width, height]
            .iter()
            .any(|size| !size.is_finite() || *size < 0.0 || *size > f64::from(i32::MAX))
        {
            return None;
        }
        let half_width = (width.round_ties_even() / 2.0).trunc();
        let half_height = (height.round_ties_even() / 2.0).trunc();
        let (x, y) = self.right_center.map_or_else(
            || {
                (
                    f64::from(self.at.x) + half_width,
                    f64::from(self.at.y) + half_height,
                )
            },
            |right| {
                (
                    f64::from(self.at.x) + if right { -half_width } else { half_width },
                    f64::from(self.at.y),
                )
            },
        );
        let x = x * if mirrored { -1.0 } else { 1.0 };
        let (x, y) = match rotation {
            Rotation::None => (x, y),
            Rotation::Quarter => (-y, x),
            Rotation::Half => (-x, -y),
            Rotation::ThreeQuarters => (y, -x),
        };
        Some((x - half_width, y - half_height))
    }

    /// Strip native overbar markers and map supported character encodings.
    /// Windows Symbol uses the U+F000 symbol cmap convention, not UTF-8.
    ///
    /// # Errors
    /// Refuses control bytes and untagged non-ASCII ANSI text. The original
    /// bytes remain available; no replacement character is invented.
    pub fn formatted(&self) -> Result<FormattedText, &'static str> {
        if let Some(text) = &self.owned {
            return Ok(text.clone());
        }
        let mut bytes = Vec::new();
        let mut marks = Vec::new();
        for &byte in &self.bytes {
            if byte == b'~' {
                marks.push(bytes.len());
            } else {
                bytes.push(byte);
            }
        }
        if bytes.iter().any(u8::is_ascii_control) {
            return Err("Native text control character is not supported.");
        }
        let symbol = self.font.eq_ignore_ascii_case("Symbol");
        if !symbol && !bytes.is_ascii() {
            return Err("Native ANSI text code page is not specified.");
        }
        let text = bytes
            .into_iter()
            .map(|byte| {
                if symbol {
                    char::from_u32(0xf000 + u32::from(byte))
                } else {
                    Some(char::from(byte))
                }
            })
            .collect::<Option<String>>()
            .ok_or("Native symbol character is invalid.")?;
        let overbars = if marks.len() % 2 == 0 {
            marks
                .as_chunks::<2>()
                .0
                .iter()
                .filter_map(|pair| {
                    (pair[0] < pair[1]).then_some(TextRange {
                        start: pair[0],
                        end: pair[1],
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(FormattedText { text, overbars })
    }
}

fn short_string<'a>(body: &'a [u8], at: &mut usize) -> Option<&'a [u8]> {
    let count = usize::from(*body.get(*at)?);
    let from = at.checked_add(1)?;
    let end = from.checked_add(count)?;
    if *body.get(end)? != 0 {
        return None;
    }
    *at = end + 1;
    body.get(from..end)
}

fn short(body: &[u8], at: usize) -> Option<i16> {
    Some(i16::from_le_bytes(body.get(at..at + 2)?.try_into().ok()?))
}

fn point(body: &[u8], at: usize) -> Option<Place> {
    Some(Place {
        x: short(body, at)?,
        y: short(body, at + 2)?,
    })
}

fn number(body: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?))
}

const fn rgb(value: u32) -> Option<[u8; 3]> {
    let bytes = value.to_le_bytes();
    if bytes[3] == 0 {
        Some([bytes[0], bytes[1], bytes[2]])
    } else {
        None
    }
}

#[cfg(test)]
#[path = "ddb_graphics_tests.rs"]
mod ddb_graphics_tests;
