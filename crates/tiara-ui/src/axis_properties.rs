//! Typed staging and commit flow for diagram axis properties.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisDialogKind {
    Standard,
    Secondary,
    Signal,
    Phase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomaticAxisGroup {
    X,
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectedAxisHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AxisOwnerHandle(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramAxisEntry {
    pub handle: SelectedAxisHandle,
    pub caption: String,
    pub linked_secondary: Option<SelectedAxisHandle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinateSystemAxes {
    pub owner: AxisOwnerHandle,
    pub x_axes: Vec<DiagramAxisEntry>,
    pub y_axes: Vec<DiagramAxisEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisRange {
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoRangeOrientation {
    X,
    Y,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomaticRangeInput {
    pub owner_type: Option<u8>,
    pub orientation: AutoRangeOrientation,
    pub attached_ranges: Vec<AxisRange>,
    pub figure_ranges: Vec<AxisRange>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomaticAxisRange {
    pub current: AxisRange,
    pub allowed: AxisRange,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisProperties {
    pub axis_type: u8,
    pub range: Option<AxisRange>,
    pub scale_mode: u8,
    pub division_count: u32,
    pub precision: u8,
    pub title: String,
    pub axis_font: String,
    pub number_font: String,
    pub manual_scale: bool,
    pub automatic_adjustment: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AxisDialogResult {
    Cancelled,
    Accepted(AxisProperties),
}

pub trait AxisPropertiesDialogHost {
    fn show_axis_properties(
        &mut self,
        dialog: AxisDialogKind,
        staged: AxisProperties,
    ) -> AxisDialogResult;
    fn store_automatic_axis_adjustment(&mut self, group: AutomaticAxisGroup, enabled: bool);
    fn recalculate_diagram_layout(&mut self);
    fn render_diagram(&mut self);
    fn refresh_axis(&mut self);
}

pub trait SelectedAxisAutoRangeHost {
    fn apply_automatic_range(&mut self, axis: SelectedAxisHandle, reset_stored_options: bool);
    fn resolve_axis_owner(&mut self, axis: SelectedAxisHandle) -> Option<AxisOwnerHandle>;
    fn recalculate_axis_owner(&mut self, owner: AxisOwnerHandle);
    fn queue_axis_owner_refresh(&mut self, owner: AxisOwnerHandle);
    fn process_refresh_queue(&mut self);
}

pub trait AutomaticRangeHost {
    fn remove_stored_division_options(&mut self);
    fn normalize_range(&mut self, orientation: AutoRangeOrientation, range: AxisRange)
    -> AxisRange;
}

pub trait DiagramRangeResetHost {
    fn reset_axis_range(&mut self, axis: SelectedAxisHandle, reset_stored_options: bool);
    fn correct_proportional_spans(&mut self, owner: AxisOwnerHandle);
    fn recalculate_diagram_layout(&mut self);
    fn repaint_diagram(&mut self);
}

/// Implements Ghidra function `FUN_01ad4310` at `0x01AD4310`.
///
/// Stages a snapshot of the selected axis in the dialog for its recovered type.
/// Cancellation leaves the live axis and diagram unchanged. Acceptance commits
/// the staged fields, separates equal range endpoints, stores an applicable
/// automatic-axis option, and then refreshes the diagram and selected axis.
pub fn edit_selected_axis_properties(
    axis: &mut AxisProperties,
    host: &mut impl AxisPropertiesDialogHost,
) -> bool {
    let dialog = dialog_kind(axis.axis_type);
    let AxisDialogResult::Accepted(mut staged) = host.show_axis_properties(dialog, axis.clone())
    else {
        return false;
    };

    if let Some(range) = &mut staged.range
        && matches!(
            range.lower.partial_cmp(&range.upper),
            Some(std::cmp::Ordering::Equal)
        )
    {
        range.upper = range.lower + 1e-9;
    }

    if let (Some(group), Some(enabled)) = (
        automatic_axis_group(staged.axis_type),
        staged.automatic_adjustment,
    ) {
        host.store_automatic_axis_adjustment(group, enabled);
    }

    *axis = staged;
    host.recalculate_diagram_layout();
    host.render_diagram();
    host.refresh_axis();
    true
}

/// Implements Ghidra function `FUN_01ad8540` at `0x01AD8540`.
///
/// Applies automatic-range calculation without resetting stored options to
/// selection item zero. It then resolves that axis's coordinate system,
/// recalculates it, queues it once, and processes the targeted refresh. A
/// category mismatch or empty selection is a silent no-op. Failed owner lookup
/// keeps the range calculation but skips all refresh work.
pub fn restore_first_selected_axis_automatic_range(
    selection_category: u8,
    selected: &[SelectedAxisHandle],
    host: &mut impl SelectedAxisAutoRangeHost,
) -> bool {
    if selection_category != 1 {
        return false;
    }
    let Some(axis) = selected.first().copied() else {
        return false;
    };

    host.apply_automatic_range(axis, false);
    let Some(owner) = host.resolve_axis_owner(axis) else {
        return false;
    };
    host.recalculate_axis_owner(owner);
    host.queue_axis_owner_refresh(owner);
    host.process_refresh_queue();
    true
}

/// Implements Ghidra function `FUN_01ad85f0` at `0x01AD85F0`.
///
/// Resolves the supplied owner input, optionally removes stored division
/// options, and derives the axis range from compatible curve or figure bounds.
/// Owner type five uses fixed `-1..1`, type six uses a range symmetric around
/// zero, and type seven adds ten percent padding to the figure extent. Other
/// supported types aggregate attached ranges. Eligible numeric ranges pass
/// through the host normalizer. The result is copied to current and allowed
/// endpoints. An unresolved or unsupported owner leaves the axis unchanged.
pub fn derive_automatic_axis_range(
    axis: &mut AutomaticAxisRange,
    input: &AutomaticRangeInput,
    reset_stored_options: bool,
    host: &mut impl AutomaticRangeHost,
) -> bool {
    let Some(owner_type) = input.owner_type else {
        return false;
    };
    if reset_stored_options {
        host.remove_stored_division_options();
    }

    let (range, normalize) = match owner_type {
        0..=4 => {
            let Some(range) = aggregate_ranges(&input.attached_ranges) else {
                return false;
            };
            (range, true)
        }
        5 => (
            AxisRange {
                lower: -1.0,
                upper: 1.0,
            },
            false,
        ),
        6 => {
            let Some(range) = aggregate_ranges(&input.attached_ranges) else {
                return false;
            };
            let magnitude = range.lower.abs().max(range.upper.abs());
            (
                AxisRange {
                    lower: -magnitude,
                    upper: magnitude,
                },
                false,
            )
        }
        7 => {
            let Some(mut range) = aggregate_ranges(&input.figure_ranges) else {
                return false;
            };
            let padding = (range.upper - range.lower) * 0.1;
            range.lower -= padding;
            range.upper += padding;
            (range, true)
        }
        _ => return false,
    };
    let range = if normalize {
        host.normalize_range(input.orientation, range)
    } else {
        range
    };
    axis.current = range;
    axis.allowed = range;
    true
}

fn aggregate_ranges(ranges: &[AxisRange]) -> Option<AxisRange> {
    let first = *ranges.first()?;
    Some(
        ranges
            .iter()
            .skip(1)
            .fold(first, |range, candidate| AxisRange {
                lower: range.lower.min(candidate.lower),
                upper: range.upper.max(candidate.upper),
            }),
    )
}

/// Implements Ghidra function `FUN_01ad9580` at `0x01AD9580`.
///
/// Walks every coordinate system, its X axes, its Y axes, and each linked
/// secondary Y axis. A missing caption filter accepts every axis. A supplied
/// filter accepts captions that contain it as a complete space-delimited term;
/// a matched primary Y axis also includes its linked secondary axis. Each
/// coordinate system receives proportional-span correction after its walk.
/// Optional flags control stored-option reset and final diagram repaint.
pub fn reset_diagram_axis_ranges(
    coordinate_systems: &[CoordinateSystemAxes],
    reset_stored_options: bool,
    redraw: bool,
    caption_filter: Option<&str>,
    host: &mut impl DiagramRangeResetHost,
) {
    for coordinate_system in coordinate_systems {
        for axis in &coordinate_system.x_axes {
            if caption_matches_filter(&axis.caption, caption_filter) {
                host.reset_axis_range(axis.handle, reset_stored_options);
            }
        }
        for axis in &coordinate_system.y_axes {
            if caption_matches_filter(&axis.caption, caption_filter) {
                host.reset_axis_range(axis.handle, reset_stored_options);
                if let Some(linked) = axis.linked_secondary {
                    host.reset_axis_range(linked, reset_stored_options);
                }
            }
        }
        host.correct_proportional_spans(coordinate_system.owner);
    }

    if redraw {
        host.recalculate_diagram_layout();
        host.repaint_diagram();
    }
}

fn caption_matches_filter(caption: &str, filter: Option<&str>) -> bool {
    let Some(filter) = filter else {
        return true;
    };
    format!(" {caption} ").contains(&format!(" {filter} "))
}

#[must_use]
pub const fn dialog_kind(axis_type: u8) -> AxisDialogKind {
    match axis_type {
        3 => AxisDialogKind::Secondary,
        4 | 5 => AxisDialogKind::Signal,
        6 | 7 => AxisDialogKind::Phase,
        _ => AxisDialogKind::Standard,
    }
}

#[must_use]
pub const fn automatic_axis_group(axis_type: u8) -> Option<AutomaticAxisGroup> {
    match axis_type {
        0 | 5 => Some(AutomaticAxisGroup::X),
        1 | 2 | 4 => Some(AutomaticAxisGroup::Y),
        _ => None,
    }
}

#[cfg(test)]
#[path = "axis_properties_tests.rs"]
mod axis_properties_tests;
