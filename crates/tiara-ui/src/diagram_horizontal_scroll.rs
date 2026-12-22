//! Horizontal diagram-axis scroll coordination.

use std::time::Duration;

const AXIS_SELECTION: u8 = 1;
const CURVE_SELECTION: u8 = 2;
const DEFERRED_REFRESH_DELAY: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollMemberHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollCoordinateSystemHandle(pub u64);

pub trait DiagramHorizontalScrollHost {
    fn axis_orientation(&mut self, axis: ScrollMemberHandle) -> Option<u8>;
    fn sole_x_axis(&mut self) -> Option<(ScrollCoordinateSystemHandle, ScrollMemberHandle)>;
    fn curve_x_axis(
        &mut self,
        curve: ScrollMemberHandle,
    ) -> Option<(ScrollCoordinateSystemHandle, ScrollMemberHandle)>;
    fn coordinate_system_for_member(
        &mut self,
        member: ScrollMemberHandle,
    ) -> Option<ScrollCoordinateSystemHandle>;
    fn cursor_members(&mut self) -> [Option<ScrollMemberHandle>; 2];
    fn scroll_axis_left(&mut self, axis: ScrollMemberHandle);
    fn scroll_axis_right(&mut self, axis: ScrollMemberHandle);
    fn queue_refresh(&mut self, member: ScrollMemberHandle);
    fn redraw_first_grid(&mut self, coordinate_system: ScrollCoordinateSystemHandle);
    fn restart_deferred_refresh(&mut self, delay: Duration);
}

/// Implements Ghidra function `FUN_01ae2ab0` at `0x01AE2AB0`.
///
/// Selects one applicable X axis from an axis, curve, or empty selection and
/// applies one left-scroll operation. It queues the affected members, redraws
/// the first grid when an owning coordinate system is available, and restarts
/// the Iced-facing deferred refresh for 500 ms after every request. Mixed or
/// unsupported selections do not move an axis but still restart the timer.
pub fn scroll_diagram_left(
    selection_category: u8,
    selected: &[ScrollMemberHandle],
    host: &mut impl DiagramHorizontalScrollHost,
) -> Option<ScrollMemberHandle> {
    scroll_diagram(
        selection_category,
        selected,
        HorizontalScrollDirection::Left,
        host,
    )
}

/// Implements Ghidra function `FUN_01ae2e30` at `0x01AE2E30`.
///
/// Selects one applicable X axis from an axis, curve, or empty selection and
/// applies one right-scroll operation. Queueing, grid redraw, unsupported
/// selection behavior, and the 500 ms Iced-facing deferred refresh are shared
/// with [`scroll_diagram_left`].
pub fn scroll_diagram_right(
    selection_category: u8,
    selected: &[ScrollMemberHandle],
    host: &mut impl DiagramHorizontalScrollHost,
) -> Option<ScrollMemberHandle> {
    scroll_diagram(
        selection_category,
        selected,
        HorizontalScrollDirection::Right,
        host,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HorizontalScrollDirection {
    Left,
    Right,
}

fn scroll_diagram(
    selection_category: u8,
    selected: &[ScrollMemberHandle],
    direction: HorizontalScrollDirection,
    host: &mut impl DiagramHorizontalScrollHost,
) -> Option<ScrollMemberHandle> {
    let first = selected.first().copied();
    let mut coordinate_system = None;
    let target_axis = match selection_category {
        AXIS_SELECTION => first.filter(|axis| {
            host.axis_orientation(*axis)
                .is_some_and(is_horizontal_orientation)
        }),
        CURVE_SELECTION => first.and_then(|curve| {
            let (owner, axis) = host.curve_x_axis(curve)?;
            coordinate_system = Some(owner);
            Some(axis)
        }),
        0 => host.sole_x_axis().map(|(owner, axis)| {
            coordinate_system = Some(owner);
            for cursor in host.cursor_members().into_iter().flatten() {
                host.queue_refresh(cursor);
            }
            axis
        }),
        _ => None,
    };

    if let Some(axis) = target_axis {
        match direction {
            HorizontalScrollDirection::Left => host.scroll_axis_left(axis),
            HorizontalScrollDirection::Right => host.scroll_axis_right(axis),
        }
        host.queue_refresh(axis);
    } else if selection_category == AXIS_SELECTION
        && let Some(axis) = first
    {
        host.queue_refresh(axis);
    }

    if coordinate_system.is_none()
        && let Some(member) = first
    {
        coordinate_system = host.coordinate_system_for_member(member);
    }
    if let Some(owner) = coordinate_system {
        host.redraw_first_grid(owner);
    }

    host.restart_deferred_refresh(DEFERRED_REFRESH_DELAY);
    target_axis
}

const fn is_horizontal_orientation(orientation: u8) -> bool {
    matches!(orientation, 0 | 4 | 6)
}

#[cfg(test)]
#[path = "diagram_horizontal_scroll_tests.rs"]
mod diagram_horizontal_scroll_tests;
