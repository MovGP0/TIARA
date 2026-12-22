//! Drawing a diagram's curves.
//!
//! A recorded curve can hold far more points than the strip of screen it is
//! drawn on has pixels, and drawing them all would put several points on
//! every column to no visible effect. The decisions here are about noticing
//! that and about not drawing what is off screen.

/// The setting that allows the decimating fast path at all.
pub const QUICK_DRAW_SETTING: &str = "QuickDraw";

/// How many points per pixel of width the fast path needs before it is worth
/// taking.
///
/// Part of Ghidra function `FUN_01d2b960` at `0x01D2B960`.
///
/// The recovered test is `width * 2 < points`, so the fast path waits until
/// there is more than one point for every half-pixel. Below that the careful
/// path is used, because decimating a curve that is not actually crowded
/// would drop detail the user could see.
pub const POINTS_PER_PIXEL_THRESHOLD: i32 = 2;

/// The colour a selected curve is drawn in, as a Windows `COLORREF`.
///
/// The bytes run blue, green, red, so this is red.
pub const SELECTED_CURVE_COLOUR: u32 = 0x0000_00ff;

/// The colour every curve takes when the diagram is drawn without colour.
pub const MONOCHROME_CURVE_COLOUR: u32 = 0x0000_0000;

/// What a curve is about to be drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurvePen {
    /// The colour to draw in.
    pub colour: u32,
}

/// Which colour one curve is drawn in.
///
/// Part of Ghidra function `FUN_01d2b960` at `0x01D2B960`.
///
/// Three rules apply in order and the later ones simply overwrite: the
/// curve's own colour, then red if it is selected, then black if the diagram
/// is being drawn without colour. So a selected curve in a monochrome drawing
/// comes out black like the rest — the monochrome rule is last because it has
/// to win over everything.
#[must_use]
pub const fn curve_pen(own_colour: u32, selected: bool, monochrome: bool) -> CurvePen {
    let selected_colour = if selected {
        SELECTED_CURVE_COLOUR
    } else {
        own_colour
    };
    let colour = if monochrome {
        MONOCHROME_CURVE_COLOUR
    } else {
        selected_colour
    };
    CurvePen { colour }
}

/// Whether one curve is worth drawing at all.
///
/// Part of Ghidra function `FUN_01d2b960` at `0x01D2B960`.
///
/// Four things have to hold: at least two points to join, somewhere to put
/// them, and a destination rectangle with both a width and a height. A curve
/// failing any of them is skipped entirely rather than drawn as nothing,
/// which is what keeps a collapsed diagram from spending time on its
/// contents.
#[must_use]
pub const fn curve_is_drawable(points: i32, has_points: bool, width: i32, height: i32) -> bool {
    points > 1 && has_points && width > 0 && height > 0
}

/// Which way one curve is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawPath {
    /// Not at all.
    Skipped,
    /// Point by point, each segment clipped against the visible rectangle.
    Clipped,
    /// Decimated to about one point per column.
    Decimated,
}

/// Which path one curve takes.
///
/// Part of Ghidra function `FUN_01d2b960` at `0x01D2B960`.
///
/// The fast path needs three things at once — the curve must allow it, the
/// setting must be on, and the curve must actually be crowded. Requiring all
/// three means the setting speeds up the drawings that are slow without
/// changing the ones that are not.
#[must_use]
pub const fn draw_path(
    points: i32,
    has_points: bool,
    width: i32,
    height: i32,
    curve_allows_quick_draw: bool,
    quick_draw_enabled: bool,
) -> DrawPath {
    if !curve_is_drawable(points, has_points, width, height) {
        return DrawPath::Skipped;
    }

    if curve_allows_quick_draw && quick_draw_enabled && width * POINTS_PER_PIXEL_THRESHOLD < points
    {
        return DrawPath::Decimated;
    }

    DrawPath::Clipped
}

/// What drawing one object that knows how to draw itself needs.
pub trait SelfDrawingHost {
    /// Marks the object as being drawn.
    fn begin(&mut self);

    /// Whether it has anything to draw.
    fn has_content(&mut self) -> bool;

    /// Draws it.
    fn draw(&mut self);
}

/// Implements Ghidra function `FUN_01d2b0a0` at `0x01D2B0A0`.
///
/// Draws one object, if it has anything to draw.
///
/// The object is marked *before* it is asked whether it has content, because
/// the mark is what makes it work that out — asking first would get the
/// previous answer.
///
/// Returns whether anything was drawn.
pub fn draw_if_present(host: &mut impl SelfDrawingHost) -> bool {
    host.begin();
    if !host.has_content() {
        return false;
    }
    host.draw();
    true
}

/// Implements Ghidra function `FUN_01d7c760` at `0x01D7C760`.
///
/// Answers one query with nothing.
///
/// The recovered handler writes zero to its out-parameter and looks at
/// neither of its other two arguments. It is a deliberate refusal rather than
/// an unfinished one: the caller expects an answer and this is the answer
/// that means "none", so leaving the handler off entirely would not do the
/// same thing.
///
/// Ghidra functions `FUN_01d7c770` at `0x01D7C770` and `FUN_01d7c780` at
/// `0x01D7C780` are the same body again. Three separate handlers compiled
/// identically, each hooked to a different event — so the refusal is declared
/// per event rather than one handler being shared between them.
#[must_use]
pub const fn empty_response() -> u16 {
    0
}

#[cfg(test)]
#[path = "curve_drawing_tests.rs"]
mod curve_drawing_tests;

/// The value a column's span starts at before anything has been put in it.
///
/// Part of Ghidra function `FUN_01d27ab0` at `0x01D27AB0`.
///
/// Far enough outside any real coordinate that the first point always wins,
/// and symmetric with [`EMPTY_SPAN_BOTTOM`] so an untouched column is
/// recognisable by its top being above its bottom.
pub const EMPTY_SPAN_TOP: i32 = 0x0700_0000;

/// The matching value for the bottom of an untouched column.
pub const EMPTY_SPAN_BOTTOM: i32 = -0x0700_0000;

/// The widest pen the fast path will build a profile for.
///
/// Part of Ghidra function `FUN_01d27ab0` at `0x01D27AB0`.
///
/// A wider pen is drawn as if it were this wide rather than being refused, so
/// an absurd width degrades the drawing instead of breaking it.
pub const MAX_PEN_WIDTH: i32 = 2000;

/// The vertical extent one column of a curve occupies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnSpan {
    /// The topmost row.
    pub top: i32,
    /// The bottom-most row.
    pub bottom: i32,
}

impl ColumnSpan {
    /// A column nothing has been put into yet.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            top: EMPTY_SPAN_TOP,
            bottom: EMPTY_SPAN_BOTTOM,
        }
    }

    /// Whether anything has been put into it.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.top > self.bottom
    }

    /// Widens the span to take in a row.
    pub const fn include(&mut self, row: i32) {
        if row < self.top {
            self.top = row;
        }
        if row > self.bottom {
            self.bottom = row;
        }
    }
}

impl Default for ColumnSpan {
    fn default() -> Self {
        Self::empty()
    }
}

/// How far a round pen of one width reaches above and below, column by
/// column.
///
/// Part of Ghidra function `FUN_01d27ab0` at `0x01D27AB0`.
///
/// Each entry is the chord of a circle of that diameter at that horizontal
/// offset, so a thick curve is widened by the shape of the pen rather than by
/// a constant — which is what makes its ends round rather than square.
///
/// The offsets run from `1 - width/2` to `width/2` and the circle is centred
/// half a pixel along, so an even width comes out symmetric about the gap
/// between two columns rather than about a column.
#[must_use]
pub fn pen_profile(width: i32) -> Vec<i32> {
    let width = width.min(MAX_PEN_WIDTH);
    if width <= 0 {
        return Vec::new();
    }

    let half = width / 2;
    let first = half - width + 1;
    let centre = f64::from(first + half) / 2.0;
    let radius = f64::from(width) / 2.0;

    (first..=half)
        .map(|offset| {
            let along = f64::from(offset) - centre;
            let squared = radius.mul_add(radius, -(along * along));
            let chord = if squared > 0.0 { squared.sqrt() } else { 0.0 };
            // The chord of a circle whose diameter is the clamped pen
            // width, so it cannot exceed MAX_PEN_WIDTH.
            #[allow(clippy::cast_possible_truncation)]
            let doubled = (chord * 2.0).round() as i32;
            doubled
        })
        .collect()
}

/// Widens every column's span by the pen's profile.
///
/// Part of Ghidra function `FUN_01d27ab0` at `0x01D27AB0`.
///
/// A column that holds nothing spreads nothing, so a gap in the curve stays a
/// gap however thick the pen is.
///
/// The chord is split unevenly on purpose: half of it goes above and half of
/// `chord - 1` below, so an odd chord puts its extra row on top. Doing it the
/// same way everywhere is what stops a thick horizontal line looking one row
/// thicker in some columns than others.
#[must_use]
pub fn spread_pen(raw: &[ColumnSpan], width: i32) -> Vec<ColumnSpan> {
    let profile = pen_profile(width);
    if profile.is_empty() {
        return raw.to_vec();
    }

    let half = width.min(MAX_PEN_WIDTH) / 2;
    let first = half - width.min(MAX_PEN_WIDTH) + 1;

    let mut spread = vec![ColumnSpan::empty(); raw.len()];
    let last = i32::try_from(raw.len()).unwrap_or(i32::MAX) - 1;

    for (index, column) in raw.iter().enumerate() {
        if column.is_empty() {
            continue;
        }

        let here = i32::try_from(index).unwrap_or(i32::MAX);
        let from = (here + first).max(0);
        let to = (here + half).min(last);

        for target in from..=to {
            let Ok(slot) = usize::try_from(target) else {
                continue;
            };
            let Ok(offset) = usize::try_from(target - here - first) else {
                continue;
            };
            let Some(chord) = profile.get(offset) else {
                continue;
            };

            let top = column.top - (chord / 2);
            let bottom = column.bottom + ((chord - 1) / 2);

            if top < spread[slot].top {
                spread[slot].top = top;
            }
            if bottom > spread[slot].bottom {
                spread[slot].bottom = bottom;
            }
        }
    }

    spread
}

/// Clips every column's span to the drawing's own top and bottom.
///
/// Part of Ghidra function `FUN_01d27ab0` at `0x01D27AB0`.
///
/// A column whose span falls entirely outside becomes empty rather than being
/// clamped to a single row at the edge, so a curve that leaves the plot does
/// not leave a line along its border.
#[must_use]
pub fn clip_columns(spans: &[ColumnSpan], top: i32, bottom: i32) -> Vec<Option<ColumnSpan>> {
    spans
        .iter()
        .map(|span| {
            if span.is_empty() {
                return None;
            }
            let clipped = ColumnSpan {
                top: span.top.max(top),
                bottom: span.bottom.min(bottom),
            };
            (!clipped.is_empty()).then_some(clipped)
        })
        .collect()
}

/// Joins columns whose spans do not meet.
///
/// Part of Ghidra function `FUN_01d27ab0` at `0x01D27AB0`.
///
/// Drawing one vertical bar per column is what makes the fast path fast, and
/// it is also what would make a steeply rising curve come out as a dotted
/// stair. Where one column's bar starts more than a row past where its
/// neighbour's ended, the two are met in the middle — the gap is split
/// between them rather than either being stretched to cover it, so neither
/// bar is drawn further from its own data than it has to be.
pub fn close_gaps(columns: &mut [Option<ColumnSpan>], raw: &[ColumnSpan]) {
    for index in 1..columns.len() {
        let (Some(previous), Some(current)) = (columns[index - 1], columns[index]) else {
            continue;
        };

        if previous.bottom + 1 < current.top {
            let meeting = (raw[index].top + raw[index - 1].bottom + 1) / 2;
            columns[index] = Some(ColumnSpan {
                top: meeting,
                ..current
            });
            columns[index - 1] = Some(ColumnSpan {
                bottom: meeting - 1,
                ..previous
            });
        } else if current.bottom < previous.top - 1 {
            let meeting = (raw[index].bottom + raw[index - 1].top - 1) / 2;
            columns[index] = Some(ColumnSpan {
                bottom: meeting,
                ..current
            });
            columns[index - 1] = Some(ColumnSpan {
                top: meeting + 1,
                ..previous
            });
        }
    }
}

/// What drawing the rasterised columns needs.
pub trait ColumnDrawHost {
    /// Draws one column's bar, from its top row to one past its bottom.
    fn draw_column(&mut self, x: i32, top: i32, bottom_exclusive: i32);
}

/// Implements Ghidra function `FUN_01d27ab0` at `0x01D27AB0`.
///
/// Draws a crowded curve as one vertical bar per column.
///
/// This is what the fast path buys: a curve with tens of thousands of points
/// becomes as many bars as the plot is wide, and the drawing takes time
/// proportional to the *screen* rather than to the data. The result is
/// identical wherever more than one point falls in a column, because a column
/// can only show the range its points covered anyway.
///
/// The three stages that follow accumulation each earn their place — the pen
/// profile makes a thick curve round rather than square, the clip keeps a
/// curve that leaves the plot from drawing along its border, and the
/// gap-closing keeps a steep curve from coming out as a dotted stair.
///
/// Returns how many columns were drawn.
pub fn draw_columns(
    host: &mut impl ColumnDrawHost,
    raw: &[ColumnSpan],
    pen_width: i32,
    left: i32,
    top: i32,
    bottom: i32,
) -> usize {
    let spread = spread_pen(raw, pen_width);
    let mut columns = clip_columns(&spread, top, bottom);
    close_gaps(&mut columns, &spread);

    let mut drawn = 0;
    for (index, column) in columns.iter().enumerate() {
        let Some(span) = column else {
            continue;
        };
        let clamped = ColumnSpan {
            top: span.top.max(top),
            bottom: span.bottom.min(bottom),
        };
        if clamped.is_empty() {
            continue;
        }

        let x = left + i32::try_from(index).unwrap_or(i32::MAX);
        host.draw_column(x, clamped.top, clamped.bottom + 1);
        drawn += 1;
    }
    drawn
}
