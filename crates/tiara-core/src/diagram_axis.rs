//! The recovered diagram axis: its scale, its extent, and how it zooms and
//! scrolls.
//!
//! An axis carries a range and a way of dividing it. Everything here has to
//! work the same for a logarithmic axis as for a linear one, and the
//! recovered code does that by doing the arithmetic in log space and coming
//! back — so a logarithmic axis scrolls by a constant *ratio* where a linear
//! one scrolls by a constant difference.
//!
//! The axis's orientation is a small number the symbols do not name. Two of
//! the three recovered operations group it the same way — one value on its
//! own against two others — but nothing recovered says which is which, so the
//! groups are kept as recovered masks rather than given names.

/// How an axis divides its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AxisScale {
    /// Recovered value 2: the range is divided by ratio.
    Logarithmic,
    /// Recovered value 3, and the value every unrecognised code falls to:
    /// the range is divided by difference.
    #[default]
    Linear,
}

impl AxisScale {
    /// Recovers a scale from the byte the axis stores.
    ///
    /// Part of Ghidra function `FUN_01cd3cd0` at `0x01CD3CD0`.
    ///
    /// Only one value means logarithmic. Everything else — including the two
    /// below it, which the recovered code lets fall through — behaves
    /// linearly, so an axis with an unset or unknown scale still works.
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        if code == 2 {
            Self::Logarithmic
        } else {
            Self::Linear
        }
    }
}

/// The orientations whose items contribute their stored range to the extent.
///
/// Part of Ghidra function `FUN_01cd3400` at `0x01CD3400`.
///
/// Recovered as a bit mask over the orientation, selecting orientations one
/// and two.
pub const PAIRED_ORIENTATIONS: u8 = 0x06;

/// The orientation that stands alone.
///
/// Part of Ghidra function `FUN_01cd3400` at `0x01CD3400`.
pub const SINGLE_ORIENTATION: u8 = 0x01;

/// The highest orientation the recovered masks can describe.
pub const ORIENTATION_LIMIT: u8 = 8;

/// Whether one orientation is in one of the recovered masks.
///
/// Part of Ghidra function `FUN_01cd3400` at `0x01CD3400`.
///
/// An orientation at or above the limit matches nothing, which is the guard
/// the recovered code puts in front of every one of these tests.
#[must_use]
pub const fn orientation_in(orientation: u8, mask: u8) -> bool {
    orientation < ORIENTATION_LIMIT && (1_u8 << orientation) & mask != 0
}

/// A closed range on an axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisRange {
    /// The low end.
    pub minimum: f64,
    /// The high end.
    pub maximum: f64,
}

impl AxisRange {
    /// Builds a range.
    #[must_use]
    pub const fn new(minimum: f64, maximum: f64) -> Self {
        Self { minimum, maximum }
    }

    /// How wide it is.
    #[must_use]
    pub fn span(self) -> f64 {
        self.maximum - self.minimum
    }

    /// How wide it is measured by ratio rather than difference.
    #[must_use]
    pub fn log_span(self) -> f64 {
        self.maximum.log10() - self.minimum.log10()
    }

    /// Whether this range already shows every part of another.
    ///
    /// Part of Ghidra function `FUN_01cd3740` at `0x01CD3740`.
    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.minimum <= other.minimum && other.maximum <= self.maximum
    }

    /// Widens this range to take in another.
    ///
    /// Part of Ghidra function `FUN_01cd3400` at `0x01CD3400`.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            minimum: self.minimum.min(other.minimum),
            maximum: self.maximum.max(other.maximum),
        }
    }
}

/// Where one item's range comes from.
///
/// Part of Ghidra function `FUN_01cd3400` at `0x01CD3400`.
///
/// Which of the three an item offers depends on what kind of item it is and
/// which way the axis runs — a curve measured along the axis contributes a
/// different pair of numbers from one measured across it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtentSource {
    /// The item's own stored range.
    Stored,
    /// Its range across the axis.
    Crossing,
    /// A range it computes rather than stores.
    Computed,
}

/// What one item of the axis looks like to the extent scan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtentItem {
    /// Whether the item is of the kind that offers a crossing or computed
    /// range rather than a stored one.
    pub measured: bool,
    /// The item's stored range.
    pub stored: AxisRange,
    /// Its range across the axis.
    pub crossing: AxisRange,
    /// The range it computes.
    pub computed: AxisRange,
}

impl ExtentItem {
    /// Which range this item offers an axis of one orientation, if any.
    ///
    /// Part of Ghidra function `FUN_01cd3400` at `0x01CD3400`.
    #[must_use]
    pub const fn source_for(self, orientation: u8) -> Option<ExtentSource> {
        if self.measured {
            if orientation_in(orientation, PAIRED_ORIENTATIONS) {
                return Some(ExtentSource::Crossing);
            }
            if orientation_in(orientation, SINGLE_ORIENTATION) {
                return Some(ExtentSource::Computed);
            }
            return None;
        }
        if orientation_in(orientation, SINGLE_ORIENTATION) {
            return Some(ExtentSource::Stored);
        }
        None
    }

    /// The range this item contributes, if any.
    #[must_use]
    pub const fn range_for(self, orientation: u8) -> Option<AxisRange> {
        match self.source_for(orientation) {
            Some(ExtentSource::Stored) => Some(self.stored),
            Some(ExtentSource::Crossing) => Some(self.crossing),
            Some(ExtentSource::Computed) => Some(self.computed),
            None => None,
        }
    }
}

/// Implements Ghidra function `FUN_01cd3400` at `0x01CD3400`.
///
/// Works out the range every item on the axis needs to be visible.
///
/// The first item to contribute *seeds* the range rather than being merged
/// into an empty one, which is what lets the scan work without a sentinel
/// that a real measurement could clash with. Items that contribute nothing
/// are passed over entirely, so an axis whose items all decline ends up with
/// no extent at all rather than with a zero-width one at the origin.
#[must_use]
pub fn data_extent(items: &[ExtentItem], orientation: u8) -> Option<AxisRange> {
    items
        .iter()
        .filter_map(|item| item.range_for(orientation))
        .fold(None, |extent: Option<AxisRange>, range| {
            Some(extent.map_or(range, |current| current.union(range)))
        })
}

/// How much of the range one zoom-out step adds at each end.
///
/// Part of Ghidra function `FUN_01cd3740` at `0x01CD3740`.
pub const ZOOM_OUT_FRACTION: f64 = 4.0;

/// Implements Ghidra function `FUN_01cd3740` at `0x01CD3740`.
///
/// Widens the axis by one step towards showing all of its data.
///
/// The step is a quarter of the current range at each end, and each end is
/// clamped to the data rather than overshooting it — so repeated steps
/// approach the data's own bounds and settle exactly on them instead of
/// growing past. An axis that already shows everything is left alone, which
/// is what makes repeating this safe.
///
/// A logarithmic axis takes its quarter in log space, so it grows by a
/// constant ratio rather than a constant amount.
///
/// Returns the new range, or `None` when the axis already showed everything.
#[must_use]
pub fn zoom_out_step(range: AxisRange, extent: AxisRange, scale: AxisScale) -> Option<AxisRange> {
    if range.contains(extent) {
        return None;
    }

    Some(match scale {
        AxisScale::Logarithmic => {
            let step = range.log_span() / ZOOM_OUT_FRACTION;
            AxisRange {
                minimum: extent
                    .minimum
                    .max(10_f64.powf(range.minimum.log10() - step)),
                maximum: extent
                    .maximum
                    .min(10_f64.powf(range.maximum.log10() + step)),
            }
        }
        AxisScale::Linear => {
            let step = range.span() / ZOOM_OUT_FRACTION;
            AxisRange {
                minimum: extent.minimum.max(range.minimum - step),
                maximum: extent.maximum.min(range.maximum + step),
            }
        }
    })
}

/// What one scroll step did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollStep {
    /// The range after the step.
    pub range: AxisRange,
    /// Whether the axis actually moved.
    pub moved: bool,
}

/// Implements Ghidra function `FUN_01cd3cd0` at `0x01CD3CD0`.
///
/// Scrolls the axis one step towards its lower limit.
///
/// The step is the range divided by the axis's own division count, so an axis
/// showing more scrolls further — the view moves by a constant fraction of
/// itself rather than by a constant amount.
///
/// Hitting the limit does not shorten the step: the range is slid back so its
/// low end sits exactly on the limit and its width is kept, so scrolling into
/// the limit parks the view against it rather than squeezing it. The
/// logarithmic path keeps the *ratio* instead of the width, which is the same
/// idea measured the way that axis measures.
///
/// The two paths disagree about what they report. The linear one answers
/// `false` when the clamp cancelled the step exactly — nothing moved — while
/// the logarithmic one always answers `true`, even when it did not move.
/// That asymmetry is recovered, not introduced here.
#[must_use]
pub fn scroll_down(range: AxisRange, limit: f64, divisions: i32, scale: AxisScale) -> ScrollStep {
    match scale {
        AxisScale::Logarithmic => {
            let step = range.log_span() / f64::from(divisions);
            let minimum = 10_f64.powf(range.minimum.log10() - step);
            let maximum = 10_f64.powf(range.maximum.log10() - step);

            if minimum >= limit {
                return ScrollStep {
                    range: AxisRange::new(minimum, maximum),
                    moved: true,
                };
            }

            ScrollStep {
                range: AxisRange::new(limit, 10_f64.powf(limit.log10() + range.log_span())),
                moved: true,
            }
        }
        AxisScale::Linear => {
            let step = range.span() / f64::from(divisions);
            let stepped = range.minimum - step;
            let overshoot = if stepped >= limit {
                0.0
            } else {
                limit - stepped
            };

            ScrollStep {
                range: AxisRange::new(stepped + overshoot, range.maximum - step + overshoot),
                moved: overshoot - step != 0.0,
            }
        }
    }
}

/// Where the repainted strip sits relative to the axis's anchor.
///
/// Part of Ghidra functions `FUN_01cd3b70` at `0x01CD3B70` and `FUN_01cd3ef0`
/// at `0x01CD3EF0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelPlacement {
    /// Ending at the point, on the same line: the label runs back from it.
    Before,
    /// Starting just past the point, one line down.
    After,
}

/// The orientations whose labels run back from the point.
pub const BEFORE_ORIENTATIONS: [u8; 3] = [0, 4, 6];

/// The orientations whose labels start after it.
pub const AFTER_ORIENTATIONS: [u8; 4] = [1, 2, 5, 7];

/// Where one orientation's strip goes, if it can be repainted at all.
///
/// Part of Ghidra functions `FUN_01cd3b70` at `0x01CD3B70` and `FUN_01cd3ef0`
/// at `0x01CD3EF0`.
///
/// One orientation answers `None`, and so does anything above the eight the
/// recovered code names. That is not only a drawing gap: the recovered
/// handlers give up before scrolling at all, so an axis in one of those
/// states cannot be scrolled by these controls.
#[must_use]
pub fn label_placement(orientation: u8) -> Option<LabelPlacement> {
    if BEFORE_ORIENTATIONS.contains(&orientation) {
        return Some(LabelPlacement::Before);
    }
    if AFTER_ORIENTATIONS.contains(&orientation) {
        return Some(LabelPlacement::After);
    }
    None
}

/// A point on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LabelOrigin {
    /// The horizontal position.
    pub x: i32,
    /// The vertical one.
    pub y: i32,
}

/// Where the repainted strip starts, given the size of one measured glyph.
///
/// Part of Ghidra functions `FUN_01cd3b70` at `0x01CD3B70` and `FUN_01cd3ef0`
/// at `0x01CD3EF0`.
///
/// The offsets come from measuring a sample string rather than the axis's own
/// text, so the strip is the same size however long the labels are. The two
/// handlers measure *different* sample strings, so each direction clears a
/// strip sized for its own arrow.
#[must_use]
pub const fn label_origin(
    placement: LabelPlacement,
    anchor: LabelOrigin,
    glyph_width: i32,
    glyph_height: i32,
) -> LabelOrigin {
    match placement {
        LabelPlacement::Before => LabelOrigin {
            x: anchor.x - glyph_width,
            y: anchor.y,
        },
        LabelPlacement::After => LabelOrigin {
            x: anchor.x + 1,
            y: anchor.y + glyph_height,
        },
    }
}

/// Implements Ghidra function `FUN_01cd3950` at `0x01CD3950`.
///
/// Scrolls the axis one step towards its upper limit.
///
/// The mirror of [`scroll_down`] in every respect, including the clamp: the
/// range slides forward so its high end sits exactly on the upper limit and
/// its width — or its ratio, on a logarithmic axis — is kept, so scrolling
/// into the limit parks the view against it rather than squeezing it.
///
/// The upper limit is a field of its own rather than being derived from the
/// lower one, so an axis can be free to scroll in one direction and pinned in
/// the other.
///
/// The same reporting asymmetry as [`scroll_down`] is recovered here: only
/// the linear path answers `false` when the clamp cancelled the step.
#[must_use]
pub fn scroll_up(range: AxisRange, limit: f64, divisions: i32, scale: AxisScale) -> ScrollStep {
    match scale {
        AxisScale::Logarithmic => {
            let step = range.log_span() / f64::from(divisions);
            let minimum = 10_f64.powf(range.minimum.log10() + step);
            let maximum = 10_f64.powf(range.maximum.log10() + step);

            if maximum <= limit {
                return ScrollStep {
                    range: AxisRange::new(minimum, maximum),
                    moved: true,
                };
            }

            ScrollStep {
                range: AxisRange::new(10_f64.powf(limit.log10() - range.log_span()), limit),
                moved: true,
            }
        }
        AxisScale::Linear => {
            let step = range.span() / f64::from(divisions);
            let stepped = range.maximum + step;
            let overshoot = if stepped <= limit {
                0.0
            } else {
                limit - stepped
            };

            ScrollStep {
                range: AxisRange::new(range.minimum + step + overshoot, stepped + overshoot),
                moved: step + overshoot != 0.0,
            }
        }
    }
}

/// Which way one of the axis's scroll controls moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDirection {
    /// Towards the upper limit.
    Up,
    /// Towards the lower one.
    Down,
}

/// What a scroll control needs from the axis around it.
pub trait ScrollControlHost {
    /// Which way the axis runs.
    fn orientation(&mut self) -> u8;

    /// Scrolls one step, answering whether the axis moved.
    fn scroll(&mut self, direction: ScrollDirection) -> bool;

    /// The size of the sample string this direction's control measures.
    fn sample_size(&mut self, direction: ScrollDirection) -> (i32, i32);

    /// Where the strip is anchored.
    fn anchor(&mut self) -> LabelOrigin;

    /// Clears the strip to the background before it is redrawn.
    fn clear_strip(&mut self, origin: LabelOrigin);

    /// Redraws the axis over the cleared strip.
    fn redraw(&mut self);
}

/// Implements Ghidra functions `FUN_01cd3b70` at `0x01CD3B70` and
/// `FUN_01cd3ef0` at `0x01CD3EF0`.
///
/// Scrolls the axis with one of its controls and repaints what moved.
///
/// The two recovered handlers differ only in which way they scroll and which
/// sample string they measure, so they are one function here taking the
/// direction.
///
/// Only the strip the axis's labels occupy is cleared and redrawn rather than
/// the whole axis, which is why the strip's size comes from a sample string:
/// the clear has to happen before anything is known about the new labels.
///
/// Two things stop it. An orientation with no placement gives up *before*
/// scrolling, so such an axis cannot be scrolled by these controls at all;
/// and an axis that did not move is left alone rather than being cleared and
/// redrawn identically.
///
/// Returns whether anything was repainted.
pub fn scroll_control(host: &mut impl ScrollControlHost, direction: ScrollDirection) -> bool {
    let Some(placement) = label_placement(host.orientation()) else {
        return false;
    };

    let (glyph_width, glyph_height) = host.sample_size(direction);
    if !host.scroll(direction) {
        return false;
    }

    let anchor = host.anchor();
    host.clear_strip(label_origin(placement, anchor, glyph_width, glyph_height));
    host.redraw();
    true
}

#[cfg(test)]
#[path = "diagram_axis_tests.rs"]
mod diagram_axis_tests;

/// What an operation across all of a diagram's axes needs from the diagram.
pub trait DiagramAxesHost {
    /// How many axes the first collection holds.
    fn primary_count(&mut self) -> usize;

    /// How many the second holds.
    fn secondary_count(&mut self) -> usize;

    /// Whether one axis of the second collection has a linked axis of its
    /// own.
    fn linked_axis(&mut self, index: usize) -> bool;

    /// Applies the operation to one axis of the first collection.
    fn visit_primary(&mut self, index: usize);

    /// Applies it to one of the second.
    fn visit_secondary(&mut self, index: usize);

    /// Applies it to one secondary axis's linked axis.
    fn visit_linked(&mut self, index: usize);
}

/// Implements Ghidra function `FUN_01ce1ae0` at `0x01CE1AE0`.
///
/// Widens every axis of the diagram one step towards showing all its data.
///
/// Every axis takes a single step rather than being run to convergence, so
/// one invocation of this moves the whole diagram out by the same proportion
/// — the axes stay in step with one another instead of some reaching their
/// data before others.
///
/// An axis of the second collection may have a linked axis riding on it, and
/// that one is stepped too; the first collection's axes never have one.
pub fn zoom_all_axes(host: &mut impl DiagramAxesHost) {
    let primary = host.primary_count();
    for index in 0..primary {
        host.visit_primary(index);
    }

    let secondary = host.secondary_count();
    for index in 0..secondary {
        host.visit_secondary(index);
        if host.linked_axis(index) {
            host.visit_linked(index);
        }
    }
}

/// What setting one flag across a diagram needs from it.
pub trait DiagramFlagHost {
    /// How many axes the first collection holds.
    fn primary_count(&mut self) -> usize;

    /// How many the second holds.
    fn secondary_count(&mut self) -> usize;

    /// How many items the grid collection holds.
    fn grid_count(&mut self) -> usize;

    /// Sets the flag on one axis of the first collection.
    fn set_primary(&mut self, index: usize, value: bool);

    /// Sets it on one of the second.
    fn set_secondary(&mut self, index: usize, value: bool);

    /// Sets it on one grid item.
    fn set_grid(&mut self, index: usize, value: bool);
}

/// Implements Ghidra function `FUN_01ce88c0` at `0x01CE88C0`.
///
/// Sets one flag on every axis and every grid item of the diagram.
///
/// The grid items are of a different class from the axes but carry the flag
/// at the same offset, which is why one operation can reach all three
/// collections — and why the flag has to mean the same thing to a grid as it
/// does to an axis.
///
/// Nothing is skipped and nothing is conditional: every item is written
/// whatever it held before, so the diagram cannot end up half-set.
pub fn set_flag_on_all(host: &mut impl DiagramFlagHost, value: bool) {
    let primary = host.primary_count();
    for index in 0..primary {
        host.set_primary(index, value);
    }

    let secondary = host.secondary_count();
    for index in 0..secondary {
        host.set_secondary(index, value);
    }

    let grid = host.grid_count();
    for index in 0..grid {
        host.set_grid(index, value);
    }
}

/// Which collection one of the diagram's items belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramCollection {
    /// The first axis collection.
    Primary,
    /// The second, whose items may carry a linked axis.
    Secondary,
    /// The linked axis riding on one of the second collection's.
    Linked,
    /// The third collection, whose items are of a different class.
    Auxiliary,
}

/// What offering something to every enabled item needs from the diagram.
pub trait DiagramOfferHost {
    /// How many items one collection holds.
    fn count(&mut self, collection: DiagramCollection) -> usize;

    /// Whether one item is enabled.
    fn enabled(&mut self, collection: DiagramCollection, index: usize) -> bool;

    /// Whether one secondary item carries a linked axis.
    fn linked_axis(&mut self, index: usize) -> bool;

    /// Offers the subject to one item.
    fn offer(&mut self, collection: DiagramCollection, index: usize);
}

/// Implements Ghidra function `FUN_01ce2600` at `0x01CE2600`.
///
/// Offers one thing to every enabled item of the diagram and reports whether
/// any took it.
///
/// The caller passes in a flag meaning "nobody wanted this", and each item
/// that accepts clears it — so the answer is not which item took the subject
/// but only whether *any* did. That is what lets the caller fall back to its
/// own handling when the diagram ignored something, without knowing anything
/// about the diagram's contents.
///
/// Disabled items are passed over rather than offered and declining, so an
/// item that is switched off cannot claim the subject at all.
///
/// A linked axis is offered the subject on its own account, right after the
/// axis it rides on, and its own enabled state decides — a linked axis can
/// take something its host declined.
///
/// Returns whether anything accepted.
pub fn offer_to_enabled_items(host: &mut impl DiagramOfferHost) -> bool {
    let mut accepted = false;

    let primary = host.count(DiagramCollection::Primary);
    for index in 0..primary {
        if host.enabled(DiagramCollection::Primary, index) {
            host.offer(DiagramCollection::Primary, index);
            accepted = true;
        }
    }

    let secondary = host.count(DiagramCollection::Secondary);
    for index in 0..secondary {
        if host.enabled(DiagramCollection::Secondary, index) {
            host.offer(DiagramCollection::Secondary, index);
            accepted = true;
        }
        if host.linked_axis(index) && host.enabled(DiagramCollection::Linked, index) {
            host.offer(DiagramCollection::Linked, index);
            accepted = true;
        }
    }

    let auxiliary = host.count(DiagramCollection::Auxiliary);
    for index in 0..auxiliary {
        if host.enabled(DiagramCollection::Auxiliary, index) {
            host.offer(DiagramCollection::Auxiliary, index);
            accepted = true;
        }
    }

    accepted
}

/// The span ratio above which the second axis is widened to match the first.
pub const ASPECT_UPPER_BOUND: f64 = 2.0;

/// The ratio below which the first axis is widened to match the second.
pub const ASPECT_LOWER_BOUND: f64 = 0.5;

/// Which axis one aspect adjustment widens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AspectAdjustment {
    /// The spans are close enough; neither axis changes.
    None,
    /// The first axis is widened to this range.
    WidenPrimary(AxisRange),
    /// The second is.
    WidenSecondary(AxisRange),
}

/// Widens a range symmetrically until its span matches another's.
///
/// Part of Ghidra function `FUN_01ce27e0` at `0x01CE27E0`.
///
/// Half the difference goes on at each end, so the range keeps its centre —
/// what the user was looking at stays in the middle.
#[must_use]
pub fn widened_to_match(range: AxisRange, target_span: f64) -> AxisRange {
    let half = (target_span - range.span()) / 2.0;
    AxisRange {
        minimum: range.minimum - half,
        maximum: range.maximum + half,
    }
}

/// Implements Ghidra function `FUN_01ce27e0` at `0x01CE27E0`.
///
/// Brings the two axes' spans back together when they have drifted too far
/// apart.
///
/// The check is a *ratio*, not a difference, and it has a dead zone: spans
/// within a factor of two of each other are left alone entirely. Only when
/// one is more than twice the other does the smaller grow, and then it grows
/// all the way to match rather than just back inside the band — so the
/// correction happens rarely and completely instead of constantly and
/// partially.
///
/// Growing the smaller rather than shrinking the larger is what keeps the
/// correction from hiding data: nothing that was visible stops being visible.
#[must_use]
pub fn equalise_spans(primary: AxisRange, secondary: AxisRange) -> AspectAdjustment {
    let ratio = primary.span() / secondary.span();

    if ratio <= ASPECT_UPPER_BOUND {
        if ratio < ASPECT_LOWER_BOUND {
            return AspectAdjustment::WidenPrimary(widened_to_match(primary, secondary.span()));
        }
        return AspectAdjustment::None;
    }

    AspectAdjustment::WidenSecondary(widened_to_match(secondary, primary.span()))
}

/// What applying an aspect adjustment needs from the diagram.
pub trait AspectHost {
    /// Whether the diagram keeps its axes' spans in proportion at all.
    fn spans_are_linked(&mut self) -> bool;

    /// The first axis's range.
    fn primary_range(&mut self) -> AxisRange;

    /// The second's.
    fn secondary_range(&mut self) -> AxisRange;

    /// Applies a new range to one axis, re-lays it out, and pins its scroll
    /// limits to it.
    fn apply(&mut self, adjustment: AspectAdjustment);
}

/// Implements Ghidra function `FUN_01ce27e0` at `0x01CE27E0`.
///
/// Keeps the diagram's two axes in proportion, when it is set to.
///
/// Applying an adjustment also pins the widened axis's scroll limits to its
/// new range, so the axis cannot afterwards be scrolled past what the
/// correction decided it should show. That is why the correction is safe to
/// leave in place: it cannot be undone by scrolling.
///
/// Returns what it did.
pub fn keep_spans_in_proportion(host: &mut impl AspectHost) -> AspectAdjustment {
    if !host.spans_are_linked() {
        return AspectAdjustment::None;
    }

    let adjustment = equalise_spans(host.primary_range(), host.secondary_range());
    if adjustment != AspectAdjustment::None {
        host.apply(adjustment);
    }
    adjustment
}

/// The name the rebuilt grid is registered under.
pub const MERGED_GRID_NAME: &str = "Grid";

/// The diagram modes in which the axes can be collapsed to one.
///
/// Part of Ghidra function `FUN_01ce74d0` at `0x01CE74D0`.
///
/// Recovered as a bit mask over the diagram's mode byte, selecting modes zero
/// and two.
pub const MERGEABLE_MODES: u8 = 0x05;

/// Whether one diagram mode allows the axes to be collapsed.
///
/// Part of Ghidra function `FUN_01ce74d0` at `0x01CE74D0`.
#[must_use]
pub const fn mode_allows_merge(mode: u8) -> bool {
    mode < ORIENTATION_LIMIT && (1_u8 << mode) & MERGEABLE_MODES != 0
}

/// What collapsing the diagram's axes needs from it.
pub trait AxisMergeHost {
    /// Whether the diagram is in a state where this can be done at all.
    fn can_merge(&mut self) -> bool;

    /// Which mode the diagram is in.
    fn mode(&mut self) -> u8;

    /// How many axes the second collection holds.
    fn secondary_count(&mut self) -> usize;

    /// How many items the third collection holds.
    fn auxiliary_count(&mut self) -> usize;

    /// How many grid items there are.
    fn grid_count(&mut self) -> usize;

    /// Enables one secondary axis and marks it shown.
    fn enable_secondary(&mut self, index: usize);

    /// Enables one auxiliary item.
    fn enable_auxiliary(&mut self, index: usize);

    /// Puts the item window back to the top and clears the mode's own flag.
    fn reset_window(&mut self);

    /// Whether the first secondary axis carries a linked axis.
    fn first_has_linked_axis(&mut self) -> bool;

    /// Drops that linked axis and tells whatever was listing it.
    fn drop_linked_axis(&mut self);

    /// Drops the secondary axis at one index and tells whatever was listing
    /// it.
    fn drop_secondary(&mut self, index: usize);

    /// Gives the surviving axis the whole diagram's extent and clears its
    /// pen.
    fn adopt_combined_extent(&mut self);

    /// Re-lays-out one surviving secondary axis.
    fn relayout_secondary(&mut self, index: usize);

    /// Frees one grid item.
    fn free_grid_item(&mut self, index: usize);

    /// Empties the grid collection.
    fn clear_grids(&mut self);

    /// Builds one grid under this name, owns it, and binds it to the first
    /// axis of each collection.
    fn build_grid(&mut self, name: &str);
}

/// The index the collapse repeatedly removes.
///
/// Part of Ghidra function `FUN_01ce74d0` at `0x01CE74D0`.
///
/// The recovered loop always removes index one rather than counting
/// downwards, so each removal slides the next axis into the same place. That
/// is what makes the loop terminate on the count rather than on an index.
pub const COLLAPSE_REMOVAL_INDEX: usize = 1;

/// Implements Ghidra function `FUN_01ce74d0` at `0x01CE74D0`.
///
/// Collapses the diagram onto a single axis and rebuilds one grid over it.
///
/// This is the diagram's "everything on one scale" view. Getting there means
/// throwing axes away, so two things have to happen first: every axis and
/// item is switched back on, because one that was hidden would otherwise
/// vanish along with the axis it belonged to; and the item window goes back
/// to the top, because the list it indexes into is about to be much shorter.
///
/// Axes are then removed one at a time, always the second one — each removal
/// slides the next into its place — until only the first is left. That axis
/// takes the extent of everything that was on the others, so no curve ends up
/// outside the scale it is now drawn against.
///
/// The grid is not adjusted but rebuilt: every existing grid item is freed
/// and exactly one new one is made, bound to the first axis of each
/// collection. A grid belongs to an axis pair, and after the collapse there
/// is only one pair for it to belong to.
///
/// Returns whether the collapse happened.
pub fn merge_to_single_axis(host: &mut impl AxisMergeHost) -> bool {
    if !host.can_merge() {
        return false;
    }

    let mode = host.mode();
    if !mode_allows_merge(mode) {
        return false;
    }

    let secondary = host.secondary_count();
    for index in 0..secondary {
        host.enable_secondary(index);
    }

    let auxiliary = host.auxiliary_count();
    for index in 0..auxiliary {
        host.enable_auxiliary(index);
    }

    host.reset_window();

    if host.first_has_linked_axis() {
        host.drop_linked_axis();
    }

    while host.secondary_count() > 1 {
        host.drop_secondary(COLLAPSE_REMOVAL_INDEX);
    }

    host.adopt_combined_extent();

    let surviving = host.secondary_count();
    for index in 0..surviving {
        host.relayout_secondary(index);
    }

    let grids = host.grid_count();
    for index in 0..grids {
        host.free_grid_item(index);
    }
    if grids > 0 {
        host.clear_grids();
    }
    host.build_grid(MERGED_GRID_NAME);

    true
}

/// The diagram modes in which the axes can be split apart.
///
/// Part of Ghidra function `FUN_01ce6ab0` at `0x01CE6AB0`.
///
/// Only one mode allows it, against the two that allow the collapse — so a
/// diagram can be in a state it can be collapsed from but not split, and
/// [`merge_to_single_axis`] is the only way out of it.
pub const SPLITTABLE_MODES: u8 = 0x01;

/// The device modes that suppress the unit on a split axis's label.
///
/// Part of Ghidra function `FUN_01ce6ab0` at `0x01CE6AB0`.
pub const UNITLESS_DEVICE_MODES: u8 = 0x09;

/// The resource string a split axis is named with when its curve has no name.
pub const UNNAMED_CURVE_RESOURCE: u32 = 0x0820;

/// Whether one diagram mode allows the axes to be split.
///
/// Part of Ghidra function `FUN_01ce6ab0` at `0x01CE6AB0`.
#[must_use]
pub const fn mode_allows_split(mode: u8) -> bool {
    mode < ORIENTATION_LIMIT && (1_u8 << mode) & SPLITTABLE_MODES != 0
}

/// Whether a device in one mode wants the unit left off its axis label.
///
/// Part of Ghidra function `FUN_01ce6ab0` at `0x01CE6AB0`.
#[must_use]
pub const fn device_mode_hides_unit(mode: u8) -> bool {
    mode < ORIENTATION_LIMIT && (1_u8 << mode) & UNITLESS_DEVICE_MODES != 0
}

/// Which curves move onto one new axis together.
///
/// Part of Ghidra function `FUN_01ce6ab0` at `0x01CE6AB0`.
///
/// The curve at `first` always goes. When the caller asked for grouping and
/// the curve's owner is of the kind that has units, every *later* curve
/// sharing its unit goes with it — so a split by unit leaves one axis per
/// unit rather than one per curve, which is the point of drawing them
/// together in the first place.
///
/// A curve with no unit of its own never joins a group, not even another
/// curve that also has none: the recovered test refuses the sentinel
/// explicitly rather than comparing it like any other value.
#[must_use]
pub fn curves_moving_together(
    units: &[Option<u32>],
    first: usize,
    group_by_unit: bool,
) -> Vec<usize> {
    let mut moving = vec![first];
    if !group_by_unit {
        return moving;
    }

    let Some(Some(unit)) = units.get(first).copied() else {
        return moving;
    };

    for (index, candidate) in units.iter().enumerate().skip(first + 1) {
        if *candidate == Some(unit) {
            moving.push(index);
        }
    }
    moving
}

/// The range covering every one of a set.
///
/// Part of Ghidra function `FUN_01ce6ab0` at `0x01CE6AB0`.
///
/// The first range seeds the result, as everywhere else in this module, so an
/// axis whose curves all sit far from zero is not dragged back towards it.
#[must_use]
pub fn range_covering(ranges: &[AxisRange]) -> Option<AxisRange> {
    ranges.iter().copied().reduce(AxisRange::union)
}

/// What splitting the diagram's axes needs from it.
pub trait AxisSplitHost {
    /// Whether the diagram is in a state where this can be done at all.
    fn can_split(&mut self) -> bool;

    /// Which mode the diagram is in.
    fn mode(&mut self) -> u8;

    /// Puts the item window back to the top and sets the mode's own flag.
    fn reset_window(&mut self);

    /// How many axes the second collection holds.
    fn axis_count(&mut self) -> usize;

    /// How many curves one axis carries.
    fn curve_count(&mut self, axis: usize) -> usize;

    /// The name of one of an axis's curves, empty when it has none.
    fn curve_name(&mut self, axis: usize, curve: usize) -> String;

    /// The resource string used in place of an empty name.
    fn resource_string(&mut self, id: u32) -> String;

    /// The unit each of an axis's curves carries, in order.
    fn curve_units(&mut self, axis: usize) -> Vec<Option<u32>>;

    /// Whether the device behind an axis wants the unit left off its label.
    fn device_hides_unit(&mut self, axis: usize) -> bool;

    /// Names an axis, appending the diagram's unit unless it is suppressed.
    fn name_axis(&mut self, axis: usize, name: &str, with_unit: bool);

    /// Gives an axis the colour of one of its curves.
    fn take_curve_colour(&mut self, axis: usize, curve: usize);

    /// Moves these curves of one axis onto a new axis of their own,
    /// answering whether a new axis could be made for them.
    fn move_curves_out(&mut self, axis: usize, curves: &[usize]) -> bool;

    /// The ranges of one axis's remaining curves.
    fn curve_ranges(&mut self, axis: usize) -> Vec<AxisRange>;

    /// Gives an axis a range and pins its scroll limits to it.
    fn set_range_and_pin(&mut self, axis: usize, range: AxisRange);
}

/// Implements Ghidra function `FUN_01ce6ab0` at `0x01CE6AB0`.
///
/// Gives each curve — or each group of curves sharing a unit — an axis of its
/// own.
///
/// This is the opposite of [`merge_to_single_axis`], and it is the harder
/// direction: collapsing throws information away, while splitting has to
/// decide what belongs with what. `group_by_unit` is that decision. With it,
/// curves measured in the same unit stay together, which is the whole reason
/// they were drawn on one scale; without it, every curve gets its own scale
/// whatever it measures.
///
/// An axis takes its name and its colour from the curve left on it, so the
/// user can tell which scale belongs to which trace without a legend. A curve
/// with no name of its own falls back to a resource string rather than
/// leaving the axis blank.
///
/// Each axis finally takes the range covering its own remaining curves, and
/// its scroll limits are pinned to that range — so a split axis shows exactly
/// its curves and cannot be scrolled away from them.
///
/// The loop stops when the curves that would move are all the curves there
/// are, because moving them would leave the axis empty and produce nothing
/// new.
///
/// Returns whether the split happened.
pub fn split_to_one_axis_per_curve(host: &mut impl AxisSplitHost, group_by_unit: bool) -> bool {
    if !host.can_split() {
        return false;
    }

    let mode = host.mode();
    if !mode_allows_split(mode) {
        return false;
    }

    host.reset_window();

    let axes = host.axis_count();
    for axis in 0..axes {
        if host.curve_count(axis) == 0 {
            continue;
        }

        label_axis_from_curve(host, axis, 0);
        split_curves_off(host, axis, group_by_unit);

        if host.curve_count(axis) > 0 {
            if let Some(range) = range_covering(&host.curve_ranges(axis)) {
                host.set_range_and_pin(axis, range);
            }
        }
    }

    true
}

fn label_axis_from_curve(host: &mut impl AxisSplitHost, axis: usize, curve: usize) {
    let name = host.curve_name(axis, curve);
    if name.is_empty() {
        let fallback = host.resource_string(UNNAMED_CURVE_RESOURCE);
        host.name_axis(axis, &fallback, false);
        return;
    }

    let with_unit = !host.device_hides_unit(axis);
    host.name_axis(axis, &name, with_unit);
    host.take_curve_colour(axis, curve);
}

fn split_curves_off(host: &mut impl AxisSplitHost, axis: usize, group_by_unit: bool) {
    let mut first = 0;

    while host.curve_count(axis) >= 2 {
        let units = host.curve_units(axis);
        let moving = curves_moving_together(&units, first, group_by_unit);

        if moving.len() == host.curve_count(axis) {
            break;
        }

        if !host.move_curves_out(axis, &moving) {
            first += 1;
        }

        if first >= host.curve_count(axis) {
            break;
        }
    }

    let remaining = host.curve_count(axis).saturating_sub(1);
    label_axis_from_curve(host, axis, first.min(remaining));
}
