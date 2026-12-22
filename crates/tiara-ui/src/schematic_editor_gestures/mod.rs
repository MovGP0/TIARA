//! Iced state for the recovered Schematic Editor touch gestures.
//!
//! The canvas handles two gestures: a pinch that zooms, and a one-finger drag
//! that either pans the sheet or is handed straight to the ordinary mouse
//! handlers. Which of the two a drag becomes is decided once, when the finger
//! goes down, from whatever is under it.

/// The form the recovered handlers belong to.
pub const FORM_RESOURCE: &str = "SchematicEditor";

/// The recovered gesture message for a pinch.
pub const ZOOM_GESTURE: u16 = 0x0103;

/// The recovered gesture message for a one-finger drag.
pub const PAN_GESTURE: u16 = 0x0104;

/// The gesture flag that marks the first event of a gesture.
pub const GESTURE_BEGIN: u8 = 0x01;

/// The gesture flag that marks the last event of a gesture.
pub const GESTURE_END: u8 = 0x04;

/// The largest zoom a pinch may reach.
pub const MAXIMUM_PINCH_ZOOM: f64 = 10.0;

/// The smallest zoom a pinch may reach.
pub const MINIMUM_PINCH_ZOOM: f64 = 0.1;

/// A point in the canvas's own coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Decides what a pinch's new preview scale should be.
///
/// Part of Ghidra function `FUN_01c6e1e0` at `0x01C6E1E0`.
///
/// The ratio is taken against the distance the pinch *started* at rather than
/// the previous event, so the preview follows the fingers absolutely and a
/// pinch that returns to where it began returns to the original scale.
///
/// The limits are checked against the scale the pinch would leave the canvas
/// at, not against the ratio, which is why a canvas already near a limit
/// accepts only a small further pinch.
///
/// Returns `None` when the new scale would pass a limit, in which case the
/// preview keeps the scale it had.
#[must_use]
pub fn pinch_scale(start_distance: i32, current_distance: i32, canvas_zoom: f64) -> Option<f64> {
    if start_distance == 0 {
        return None;
    }

    let ratio = f64::from(current_distance) / f64::from(start_distance);
    let projected = canvas_zoom * ratio;

    let widening = current_distance > start_distance;
    if widening && projected < MAXIMUM_PINCH_ZOOM {
        return Some(ratio);
    }
    if !widening && projected > MINIMUM_PINCH_ZOOM {
        return Some(ratio);
    }
    None
}

/// Clamps a pinch's final zoom the way the recovered handler does.
///
/// Part of Ghidra function `FUN_01c6e1e0` at `0x01C6E1E0`.
///
/// Widening clamps against the maximum and narrowing against the minimum, so a
/// pinch can always be undone by pinching back even from a clamped scale.
#[must_use]
pub fn settled_pinch_zoom(canvas_zoom: f64, ratio: f64, widening: bool) -> f64 {
    let projected = canvas_zoom * ratio;
    if widening {
        projected.min(MAXIMUM_PINCH_ZOOM)
    } else {
        projected.max(MINIMUM_PINCH_ZOOM)
    }
}

/// The midpoint a pinch settles on.
///
/// Part of Ghidra function `FUN_01c6e1e0` at `0x01C6E1E0`.
///
/// It is the midpoint of where the pinch *started* and where it ended, not the
/// current finger position, so a pinch that drifts across the sheet zooms about
/// the middle of its own travel.
#[must_use]
pub const fn pinch_centre(start: Point, end: Point) -> Point {
    Point {
        x: i32::midpoint(start.x, end.x),
        y: i32::midpoint(start.y, end.y),
    }
}

pub trait ZoomGestureHost {
    /// Records where the pinch started and how far apart the fingers were.
    fn begin_pinch(&mut self, at: Point, distance: i32);

    /// Captures the canvas into the preview bitmap and shows the overlay over
    /// it.
    fn show_preview(&mut self);

    /// The canvas's current zoom.
    fn canvas_zoom(&mut self) -> f64;

    /// The distance the pinch started at.
    fn start_distance(&mut self) -> i32;

    /// Records the preview's current scale.
    fn set_preview_scale(&mut self, scale: f64);

    /// The preview's current scale.
    fn preview_scale(&mut self) -> f64;

    /// Redraws the preview bitmap at one scale, centred in the overlay.
    fn redraw_preview(&mut self, scale: f64);

    /// Where the pinch started.
    fn start_point(&mut self) -> Point;

    /// Reports whether a point lies inside the canvas.
    fn inside_canvas(&mut self, at: Point) -> bool;

    /// Applies one zoom and re-centres the view on one point.
    fn apply_zoom(&mut self, zoom: f64, centre: Point);

    /// Repaints the schematic canvas.
    fn repaint_canvas(&mut self);

    /// Hides the overlay and frees the preview bitmap.
    fn end_preview(&mut self);
}

/// Implements part of Ghidra function `FUN_01c6e1e0` at `0x01C6E1E0`.
///
/// Handles the pinch half of `EditorPanel.SchEditBox.OnGesture`.
///
/// Zooms the canvas with a two-finger pinch.
///
/// Nothing is actually zoomed while the fingers are moving: the canvas is
/// captured into a bitmap at the start and that *picture* is scaled under them,
/// so a pinch across a dense schematic stays smooth. The real zoom happens once
/// at the end.
///
/// A pinch that ends outside the canvas is abandoned — the preview is dropped
/// and the canvas keeps the zoom it had.
///
/// Returns whether the zoom was applied.
pub fn pinch(flags: u8, at: Point, distance: i32, host: &mut impl ZoomGestureHost) -> bool {
    if flags & GESTURE_BEGIN != 0 {
        host.begin_pinch(at, distance);
        host.set_preview_scale(1.0);
        host.show_preview();
    }

    let start_distance = host.start_distance();
    let canvas_zoom = host.canvas_zoom();

    if let Some(ratio) = pinch_scale(start_distance, distance, canvas_zoom) {
        host.set_preview_scale(ratio);
    }
    let ratio = host.preview_scale();
    host.redraw_preview(ratio);

    if flags & GESTURE_END == 0 {
        return false;
    }

    let centre = pinch_centre(host.start_point(), at);
    let applied = if host.inside_canvas(centre) {
        let widening = distance > start_distance;
        host.apply_zoom(settled_pinch_zoom(canvas_zoom, ratio, widening), centre);
        host.repaint_canvas();
        true
    } else {
        false
    };

    host.end_preview();
    applied
}

pub trait PanGestureHost {
    /// The modifier and button flags currently held.
    fn current_buttons(&mut self) -> u16;

    /// Saves the view's own scroll flag so it can be put back.
    fn save_view_flag(&mut self) -> bool;

    /// Reports whether anything is under the point the gesture started on.
    ///
    /// The recovered test is a selection, an object, or a pin index other than
    /// `-1` — any of the three means the drag belongs to the mouse handlers.
    fn something_under(&mut self, at: Point) -> bool;

    /// Records that this gesture is a drag rather than a pan.
    fn set_dragging(&mut self, dragging: bool);

    /// Reports whether this gesture is a drag.
    fn dragging(&mut self) -> bool;

    /// Records where a pan started and the scroll positions it started from.
    fn begin_pan(&mut self, at: Point);

    /// Suppresses the view's scroll bookkeeping while the pan runs.
    fn set_view_flag(&mut self, value: bool);

    /// Scrolls the canvas to follow the finger.
    fn pan_to(&mut self, at: Point);

    /// Hands the event to the ordinary pointer-down handler.
    fn forward_down(&mut self, buttons: u16, at: Point);

    /// Hands the event to the ordinary pointer-move handler.
    fn forward_move(&mut self, buttons: u16, at: Point);

    /// Latches the click on a wire command that armed itself.
    fn latch_wire_command(&mut self);

    /// Hands the event to the ordinary pointer-up handler.
    fn forward_up(&mut self, buttons: u16, at: Point);
}

/// Implements part of Ghidra function `FUN_01c6e1e0` at `0x01C6E1E0`.
///
/// Handles the one-finger half of `EditorPanel.SchEditBox.OnGesture`.
///
/// Either pans the sheet or hands the drag to the ordinary mouse handlers.
///
/// Which it becomes is decided once, when the finger goes down, from whatever
/// is under it: empty canvas pans, anything else is a drag. That decision is
/// then held for the whole gesture rather than re-tested, so a pan that crosses
/// a component keeps panning.
///
/// A pan suppresses the view's own scroll bookkeeping while it runs and puts it
/// back at the end, which is what stops every intermediate scroll position
/// being recorded.
///
/// Returns whether the gesture panned rather than dragged.
pub fn pan(flags: u8, at: Point, host: &mut impl PanGestureHost) -> bool {
    let buttons = host.current_buttons();
    let saved = host.save_view_flag();

    if flags & GESTURE_BEGIN != 0 {
        let dragging = host.something_under(at);
        host.set_dragging(dragging);

        if dragging {
            host.forward_down(buttons, at);
        } else {
            host.begin_pan(at);
            host.set_view_flag(false);
        }
    }

    let dragging = host.dragging();

    if dragging {
        host.forward_move(buttons, at);
    } else {
        host.pan_to(at);
    }

    if flags & GESTURE_END != 0 {
        if dragging {
            host.latch_wire_command();
            host.forward_up(buttons, at);
        } else {
            host.set_view_flag(saved);
        }
    }

    !dragging
}

#[cfg(test)]
mod schematic_editor_gestures_tests;
