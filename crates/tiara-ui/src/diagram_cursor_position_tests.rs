use super::{
    CursorBinding, CursorDomain, CursorMoveResult, DataPoint, DiagramCursorHandle,
    DiagramCursorPositionHost, move_diagram_cursor,
};
use iced::Point;

struct Host {
    cursor: Option<DiagramCursorHandle>,
    binding: CursorBinding,
    events: Vec<String>,
}

impl DiagramCursorPositionHost for Host {
    fn cursor_for_selector(&mut self, selector: u8) -> Option<DiagramCursorHandle> {
        self.events.push(format!("select:{selector}"));
        self.cursor
    }

    fn binding(&mut self, cursor: DiagramCursorHandle) -> CursorBinding {
        self.events.push(format!("binding:{}", cursor.0));
        self.binding
    }

    fn erase_cursor(&mut self, cursor: DiagramCursorHandle) {
        self.events.push(format!("erase:{}", cursor.0));
    }

    fn evaluate_standard_curve(&mut self, cursor: DiagramCursorHandle, x: f64) -> f64 {
        self.events.push(format!("evaluate:{}:{x}", cursor.0));
        x * 2.0
    }

    fn convert_curve_coordinate(&mut self, cursor: DiagramCursorHandle, x: f64) -> DataPoint {
        self.events.push(format!("convert:{}:{x}", cursor.0));
        DataPoint { x: x + 1.0, y: 9.0 }
    }

    fn store_data_position(&mut self, cursor: DiagramCursorHandle, position: DataPoint) {
        self.events
            .push(format!("data:{}:{}:{}", cursor.0, position.x, position.y));
    }

    fn map_curve_position(&mut self, cursor: DiagramCursorHandle, _position: DataPoint) -> Point {
        self.events.push(format!("map:{}", cursor.0));
        Point::new(12.0, 13.0)
    }

    fn store_screen_position(&mut self, cursor: DiagramCursorHandle, position: Point) {
        self.events
            .push(format!("screen:{}:{}:{}", cursor.0, position.x, position.y));
    }

    fn map_axis_x(&mut self, cursor: DiagramCursorHandle, x: f64) -> f32 {
        self.events.push(format!("axis-map:{}:{x}", cursor.0));
        5.0
    }

    fn store_axis_position(&mut self, cursor: DiagramCursorHandle, x: f64, screen_x: f32) {
        self.events
            .push(format!("axis:{}:{x}:{screen_x}", cursor.0));
    }

    fn update_cursor(&mut self, cursor: DiagramCursorHandle) {
        self.events.push(format!("update:{}", cursor.0));
    }

    fn redraw_cursor(&mut self, cursor: DiagramCursorHandle) {
        self.events.push(format!("redraw:{}", cursor.0));
    }

    fn refresh_cursor_readouts(&mut self) {
        self.events.push("readouts".to_owned());
    }

    fn refresh_cursor_pair(&mut self) {
        self.events.push("pair".to_owned());
    }
}

fn host(binding: CursorBinding) -> Host {
    Host {
        cursor: Some(DiagramCursorHandle(8)),
        binding,
        events: Vec::new(),
    }
}

#[test]
fn standard_curve_clamps_evaluates_maps_and_redraws_in_order() {
    let mut host = host(CursorBinding::StandardCurve(CursorDomain {
        lower_x: 2.0,
        upper_x: 5.0,
    }));

    assert_eq!(
        move_diagram_cursor(0, 10.0, &mut host),
        CursorMoveResult::CurveMoved
    );
    assert_eq!(
        host.events,
        [
            "select:0",
            "binding:8",
            "erase:8",
            "evaluate:8:5",
            "data:8:5:10",
            "map:8",
            "screen:8:12:13",
            "update:8",
            "redraw:8",
            "readouts",
            "pair",
        ]
    );
}

#[test]
fn converted_curve_uses_provider_conversion_after_lower_clamp() {
    let mut host = host(CursorBinding::ConvertedCurve(CursorDomain {
        lower_x: 2.0,
        upper_x: 5.0,
    }));

    assert_eq!(
        move_diagram_cursor(1, -4.0, &mut host),
        CursorMoveResult::CurveMoved
    );
    assert!(host.events.iter().any(|event| event == "convert:8:2"));
    assert!(host.events.iter().any(|event| event == "data:8:3:9"));
    assert_eq!(host.events.last().map(String::as_str), Some("pair"));
}

#[test]
fn axis_fallback_maps_only_x_and_still_redraws() {
    let mut host = host(CursorBinding::AxisOnly(CursorDomain {
        lower_x: -1.0,
        upper_x: 1.0,
    }));

    assert_eq!(
        move_diagram_cursor(2, 0.5, &mut host),
        CursorMoveResult::AxisCursorMoved
    );
    assert!(host.events.iter().any(|event| event == "axis-map:8:0.5"));
    assert!(host.events.iter().any(|event| event == "axis:8:0.5:5"));
    assert!(!host.events.iter().any(|event| event.starts_with("data:")));
}

#[test]
fn missing_and_unbound_cursors_only_refresh_shared_state() {
    let mut missing = host(CursorBinding::None);
    missing.cursor = None;
    let mut unbound = host(CursorBinding::None);

    assert_eq!(
        move_diagram_cursor(0, 3.0, &mut missing),
        CursorMoveResult::MissingCursor
    );
    assert_eq!(missing.events, ["select:0", "readouts", "pair"]);

    assert_eq!(
        move_diagram_cursor(1, 3.0, &mut unbound),
        CursorMoveResult::UnboundCursor
    );
    assert_eq!(
        unbound.events,
        ["select:1", "binding:8", "readouts", "pair"]
    );
}
