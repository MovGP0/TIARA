//! Diagram cursor positioning and display refresh coordination.

use iced::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagramCursorHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DataPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CursorDomain {
    pub lower_x: f64,
    pub upper_x: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CursorBinding {
    StandardCurve(CursorDomain),
    ConvertedCurve(CursorDomain),
    AxisOnly(CursorDomain),
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMoveResult {
    MissingCursor,
    UnboundCursor,
    CurveMoved,
    AxisCursorMoved,
}

pub trait DiagramCursorPositionHost {
    fn cursor_for_selector(&mut self, selector: u8) -> Option<DiagramCursorHandle>;
    fn binding(&mut self, cursor: DiagramCursorHandle) -> CursorBinding;
    fn erase_cursor(&mut self, cursor: DiagramCursorHandle);
    fn evaluate_standard_curve(&mut self, cursor: DiagramCursorHandle, x: f64) -> f64;
    fn convert_curve_coordinate(&mut self, cursor: DiagramCursorHandle, x: f64) -> DataPoint;
    fn store_data_position(&mut self, cursor: DiagramCursorHandle, position: DataPoint);
    fn map_curve_position(&mut self, cursor: DiagramCursorHandle, position: DataPoint) -> Point;
    fn store_screen_position(&mut self, cursor: DiagramCursorHandle, position: Point);
    fn map_axis_x(&mut self, cursor: DiagramCursorHandle, x: f64) -> f32;
    fn store_axis_position(&mut self, cursor: DiagramCursorHandle, x: f64, screen_x: f32);
    fn update_cursor(&mut self, cursor: DiagramCursorHandle);
    fn redraw_cursor(&mut self, cursor: DiagramCursorHandle);
    fn refresh_cursor_readouts(&mut self);
    fn refresh_cursor_pair(&mut self);
}

/// Implements Ghidra function `FUN_01ae24a0` at `0x01AE24A0`.
///
/// Selects one of the diagram cursors, erases its old display, clamps the
/// requested X coordinate to the bound provider domain, and rebuilds its data
/// and screen positions. Provider-specific curves use their coordinate
/// converter. A cursor without a curve can still move on its owning axis.
/// Diagram readouts and paired-cursor state refresh after every request,
/// including requests that cannot move a cursor.
pub fn move_diagram_cursor(
    selector: u8,
    requested_x: f64,
    host: &mut impl DiagramCursorPositionHost,
) -> CursorMoveResult {
    let result = host
        .cursor_for_selector(selector)
        .map_or(CursorMoveResult::MissingCursor, |cursor| {
            move_resolved_cursor(cursor, requested_x, host)
        });

    host.refresh_cursor_readouts();
    host.refresh_cursor_pair();
    result
}

fn move_resolved_cursor(
    cursor: DiagramCursorHandle,
    requested_x: f64,
    host: &mut impl DiagramCursorPositionHost,
) -> CursorMoveResult {
    match host.binding(cursor) {
        CursorBinding::StandardCurve(domain) => {
            host.erase_cursor(cursor);
            let x = clamp_to_domain(requested_x, domain);
            let position = DataPoint {
                x,
                y: host.evaluate_standard_curve(cursor, x),
            };
            finish_curve_move(cursor, position, host);
            CursorMoveResult::CurveMoved
        }
        CursorBinding::ConvertedCurve(domain) => {
            host.erase_cursor(cursor);
            let x = clamp_to_domain(requested_x, domain);
            let position = host.convert_curve_coordinate(cursor, x);
            finish_curve_move(cursor, position, host);
            CursorMoveResult::CurveMoved
        }
        CursorBinding::AxisOnly(domain) => {
            host.erase_cursor(cursor);
            let x = clamp_to_domain(requested_x, domain);
            let screen_x = host.map_axis_x(cursor, x);
            host.store_axis_position(cursor, x, screen_x);
            host.update_cursor(cursor);
            host.redraw_cursor(cursor);
            CursorMoveResult::AxisCursorMoved
        }
        CursorBinding::None => CursorMoveResult::UnboundCursor,
    }
}

fn finish_curve_move(
    cursor: DiagramCursorHandle,
    position: DataPoint,
    host: &mut impl DiagramCursorPositionHost,
) {
    host.store_data_position(cursor, position);
    let screen_position = host.map_curve_position(cursor, position);
    host.store_screen_position(cursor, screen_position);
    host.update_cursor(cursor);
    host.redraw_cursor(cursor);
}

const fn clamp_to_domain(value: f64, domain: CursorDomain) -> f64 {
    value.max(domain.lower_x).min(domain.upper_x)
}

#[cfg(test)]
#[path = "diagram_cursor_position_tests.rs"]
mod diagram_cursor_position_tests;
