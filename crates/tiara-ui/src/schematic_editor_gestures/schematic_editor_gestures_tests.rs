use super::*;

#[test]
fn a_pinch_that_returns_to_its_start_returns_to_unit_scale() {
    assert_eq!(pinch_scale(100, 100, 1.0), Some(1.0));
    assert_eq!(pinch_scale(100, 200, 1.0), Some(2.0));
    assert_eq!(pinch_scale(100, 50, 1.0), Some(0.5));
}

#[test]
fn the_limits_are_checked_against_the_scale_not_the_ratio() {
    // Doubling from 6x would pass the maximum, so the preview holds.
    assert_eq!(pinch_scale(100, 200, 6.0), None);
    // Doubling from 2x is still inside it.
    assert!(pinch_scale(100, 200, 2.0).is_some());
    // Halving from 0.15x would pass the minimum.
    assert_eq!(pinch_scale(100, 50, 0.15), None);
}

#[test]
fn a_pinch_with_no_starting_distance_never_scales() {
    assert_eq!(pinch_scale(0, 100, 1.0), None);
}

#[test]
fn widening_clamps_up_and_narrowing_clamps_down() {
    assert!((settled_pinch_zoom(6.0, 2.0, true) - MAXIMUM_PINCH_ZOOM).abs() < f64::EPSILON);
    assert!((settled_pinch_zoom(0.15, 0.5, false) - MINIMUM_PINCH_ZOOM).abs() < f64::EPSILON);
    assert!((settled_pinch_zoom(2.0, 2.0, true) - 4.0).abs() < f64::EPSILON);
}

#[test]
fn the_pinch_centre_is_the_middle_of_its_own_travel() {
    assert_eq!(
        pinch_centre(Point { x: 10, y: 20 }, Point { x: 30, y: 60 }),
        Point { x: 20, y: 40 }
    );
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ZoomStep {
    Begin,
    Preview,
    Redraw(f64),
    Apply(f64),
    Repaint,
    End,
}

#[derive(Debug)]
#[allow(clippy::struct_field_names)]
struct Zoom {
    start_distance: i32,
    zoom: f64,
    scale: f64,
    inside: bool,
    steps: Vec<ZoomStep>,
}

impl Default for Zoom {
    fn default() -> Self {
        Self {
            start_distance: 100,
            zoom: 1.0,
            scale: 1.0,
            inside: true,
            steps: Vec::new(),
        }
    }
}

impl ZoomGestureHost for Zoom {
    fn begin_pinch(&mut self, _at: Point, distance: i32) {
        self.start_distance = distance;
        self.steps.push(ZoomStep::Begin);
    }

    fn show_preview(&mut self) {
        self.steps.push(ZoomStep::Preview);
    }

    fn canvas_zoom(&mut self) -> f64 {
        self.zoom
    }

    fn start_distance(&mut self) -> i32 {
        self.start_distance
    }

    fn set_preview_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn preview_scale(&mut self) -> f64 {
        self.scale
    }

    fn redraw_preview(&mut self, scale: f64) {
        self.steps.push(ZoomStep::Redraw(scale));
    }

    fn start_point(&mut self) -> Point {
        Point { x: 0, y: 0 }
    }

    fn inside_canvas(&mut self, _at: Point) -> bool {
        self.inside
    }

    fn apply_zoom(&mut self, zoom: f64, _centre: Point) {
        self.steps.push(ZoomStep::Apply(zoom));
    }

    fn repaint_canvas(&mut self) {
        self.steps.push(ZoomStep::Repaint);
    }

    fn end_preview(&mut self) {
        self.steps.push(ZoomStep::End);
    }
}

const ORIGIN: Point = Point { x: 0, y: 0 };

#[test]
fn a_pinch_only_previews_until_it_ends() {
    let mut host = Zoom::default();

    assert!(!pinch(GESTURE_BEGIN, ORIGIN, 100, &mut host));
    assert!(!pinch(0, ORIGIN, 150, &mut host));

    assert!(
        !host
            .steps
            .iter()
            .any(|step| matches!(step, ZoomStep::Apply(_)))
    );
    assert!(host.steps.contains(&ZoomStep::Redraw(1.5)));
}

#[test]
fn the_real_zoom_happens_once_at_the_end() {
    let mut host = Zoom::default();

    pinch(GESTURE_BEGIN, ORIGIN, 100, &mut host);
    assert!(pinch(GESTURE_END, Point { x: 40, y: 40 }, 200, &mut host));

    assert!(host.steps.contains(&ZoomStep::Apply(2.0)));
    assert!(host.steps.contains(&ZoomStep::Repaint));
    assert_eq!(host.steps.last(), Some(&ZoomStep::End));
}

#[test]
fn a_pinch_ending_off_the_canvas_is_abandoned() {
    let mut host = Zoom {
        inside: false,
        ..Zoom::default()
    };

    pinch(GESTURE_BEGIN, ORIGIN, 100, &mut host);
    assert!(!pinch(GESTURE_END, Point { x: 40, y: 40 }, 200, &mut host));

    assert!(
        !host
            .steps
            .iter()
            .any(|step| matches!(step, ZoomStep::Apply(_)))
    );
    assert_eq!(host.steps.last(), Some(&ZoomStep::End));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanStep {
    BeginPan,
    ViewFlag(bool),
    PanTo,
    Down,
    Move,
    Latch,
    Up,
}

#[derive(Debug, Default)]
struct Pan {
    occupied: bool,
    dragging: bool,
    saved_flag: bool,
    steps: Vec<PanStep>,
}

impl PanGestureHost for Pan {
    fn current_buttons(&mut self) -> u16 {
        1
    }

    fn save_view_flag(&mut self) -> bool {
        self.saved_flag
    }

    fn something_under(&mut self, _at: Point) -> bool {
        self.occupied
    }

    fn set_dragging(&mut self, dragging: bool) {
        self.dragging = dragging;
    }

    fn dragging(&mut self) -> bool {
        self.dragging
    }

    fn begin_pan(&mut self, _at: Point) {
        self.steps.push(PanStep::BeginPan);
    }

    fn set_view_flag(&mut self, value: bool) {
        self.steps.push(PanStep::ViewFlag(value));
    }

    fn pan_to(&mut self, _at: Point) {
        self.steps.push(PanStep::PanTo);
    }

    fn forward_down(&mut self, _buttons: u16, _at: Point) {
        self.steps.push(PanStep::Down);
    }

    fn forward_move(&mut self, _buttons: u16, _at: Point) {
        self.steps.push(PanStep::Move);
    }

    fn latch_wire_command(&mut self) {
        self.steps.push(PanStep::Latch);
    }

    fn forward_up(&mut self, _buttons: u16, _at: Point) {
        self.steps.push(PanStep::Up);
    }
}

#[test]
fn an_empty_canvas_pans_and_restores_the_view_flag() {
    let mut host = Pan {
        saved_flag: true,
        ..Pan::default()
    };

    assert!(pan(GESTURE_BEGIN, ORIGIN, &mut host));
    assert!(pan(GESTURE_END, Point { x: 10, y: 10 }, &mut host));

    assert_eq!(
        host.steps,
        [
            PanStep::BeginPan,
            PanStep::ViewFlag(false),
            PanStep::PanTo,
            PanStep::PanTo,
            PanStep::ViewFlag(true),
        ]
    );
}

#[test]
fn something_under_the_finger_makes_it_a_drag() {
    let mut host = Pan {
        occupied: true,
        ..Pan::default()
    };

    assert!(!pan(GESTURE_BEGIN, ORIGIN, &mut host));
    assert!(!pan(GESTURE_END, Point { x: 10, y: 10 }, &mut host));

    assert_eq!(
        host.steps,
        [
            PanStep::Down,
            PanStep::Move,
            PanStep::Move,
            PanStep::Latch,
            PanStep::Up,
        ]
    );
}

#[test]
fn the_decision_is_held_for_the_whole_gesture() {
    let mut host = Pan::default();

    assert!(pan(GESTURE_BEGIN, ORIGIN, &mut host));
    host.occupied = true;
    assert!(pan(0, Point { x: 10, y: 10 }, &mut host));

    assert!(!host.steps.contains(&PanStep::Move));
}
