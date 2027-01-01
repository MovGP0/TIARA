use super::{Point, xy};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Camera {
    pan: Point,
    zoom: f64,
}

#[derive(Serialize, Deserialize)]
struct Preview {
    reference: String,
    at: Point,
}

#[derive(Serialize, Deserialize)]
struct Gesture {
    id: i32,
    start: Point,
    pan: Point,
    part: Option<Preview>,
    scale: f64,
}

#[derive(Default, Serialize, Deserialize)]
struct Motion {
    gesture: Option<Gesture>,
    ignore: bool,
    preview: Option<Preview>,
    cursor: Option<Point>,
}

#[derive(Deserialize)]
struct CameraQuery {
    camera: Camera,
    size: Point,
    grid: f64,
}
#[derive(Serialize)]
struct CameraResponse {
    spacing: f64,
    radius: f64,
    viewport: String,
}

#[wasm_bindgen]
pub fn pcb_viewport(source: &str) -> Result<String, JsError> {
    let CameraQuery {
        camera: Camera { pan, zoom },
        size: [width, height],
        grid,
    } = serde_json::from_str(source)?;
    let extent = width.max(height);
    let margin = 0.11 * extent;
    let w = (width + margin) / zoom;
    let h = (height + margin) / zoom;
    let x = (width - w) / 2.0 + pan[0];
    let y = (height - h) / 2.0 + pan[1];
    let response = CameraResponse {
        spacing: grid * (extent / (zoom * 70.0 * grid)).ceil().max(1.0),
        radius: extent / (700.0 * zoom),
        viewport: format!("{x} {y} {w} {h}"),
    };
    Ok(serde_json::to_string(&response)?)
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum ZoomCommand {
    In,
    Out,
    Fit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum CameraEvent {
    Begin {
        button: i16,
        part: Option<Preview>,
        select: bool,
    },
    Move,
    Finish {
        commit: bool,
    },
    Leave,
    Wheel(f64),
    Zoom(ZoomCommand),
    Focus(Camera),
    Click,
}

#[derive(Deserialize)]
struct Input {
    motion: Option<Motion>,
    camera: Camera,
    event: CameraEvent,
    grid: f64,
    busy: bool,
    #[serde(default)]
    id: i32,
    #[serde(default)]
    client: Point,
    matrix: Option<[f64; 4]>,
}

#[derive(Serialize)]
struct Output {
    motion: Motion,
    camera: Camera,
    capture: bool,
    moved: Option<Preview>,
    point: Option<Point>,
}

impl Camera {
    fn adjust(&mut self, command: ZoomCommand) {
        match command {
            ZoomCommand::In => self.zoom = (self.zoom * 1.25).min(64.0),
            ZoomCommand::Out => self.zoom = (self.zoom * 0.8).max(0.5),
            ZoomCommand::Fit => {
                *self = Self {
                    pan: [0.0, 0.0],
                    zoom: 1.0,
                }
            }
        }
    }
}

fn snap(point: Point, grid: f64) -> Point {
    point.map(|value| js_sys::Math::round(value / grid) * grid)
}

#[wasm_bindgen]
pub fn pcb_gesture(source: &str) -> Result<String, JsError> {
    let Input {
        motion,
        mut camera,
        event,
        grid,
        busy,
        id,
        client,
        matrix,
    } = serde_json::from_str(source)?;
    let mut motion = motion.unwrap_or_default();
    let mut moved = None;
    let mut capture = false;
    let mut point = None;
    let [sx, sy, ex, ey] = matrix.unwrap_or([1.0, 1.0, 0.0, 0.0]);
    let position = || snap([(client[0] - ex) / sx, (client[1] - ey) / sy], grid);
    match event {
        CameraEvent::Focus(next) => {
            motion.gesture = None;
            motion.preview = None;
            camera = next;
        }
        CameraEvent::Begin {
            button,
            part,
            select,
        } => {
            motion.ignore = false;
            if !busy && motion.gesture.is_none() && (button == 1 || button == 0 && select) {
                motion.gesture = Some(Gesture {
                    id,
                    start: client,
                    pan: camera.pan,
                    part,
                    scale: sx,
                });
            }
        }
        CameraEvent::Move => {
            motion.cursor = Some(position());
            if let Some(drag) = motion
                .gesture
                .as_ref()
                .filter(|drag| !busy && drag.id == id)
            {
                let dx = client[0] - drag.start[0];
                let dy = client[1] - drag.start[1];
                if motion.ignore || dx.hypot(dy) >= 4.0 {
                    capture = !motion.ignore;
                    motion.ignore = true;
                    let delta = [dx / drag.scale, dy / drag.scale];
                    if let Some(part) = &drag.part {
                        motion.preview = Some(Preview {
                            reference: part.reference.clone(),
                            at: snap([part.at[0] + delta[0], part.at[1] + delta[1]], grid),
                        });
                    } else {
                        camera.pan = [drag.pan[0] - delta[0], drag.pan[1] - delta[1]];
                    }
                }
            }
        }
        CameraEvent::Finish { commit } => {
            if motion.gesture.as_ref().is_some_and(|drag| drag.id == id) {
                motion.gesture = None;
                let preview = motion.preview.take();
                if commit && !busy {
                    moved = preview;
                }
            }
        }
        CameraEvent::Leave => {
            if !motion.ignore {
                motion.gesture = None;
            }
            motion.cursor = None;
        }
        CameraEvent::Wheel(delta) => {
            if motion.gesture.is_none() {
                camera.adjust(if delta < 0.0 {
                    ZoomCommand::In
                } else {
                    ZoomCommand::Out
                });
            }
        }
        CameraEvent::Zoom(command) => camera.adjust(command),
        CameraEvent::Click => point = Some(position()),
    }
    Ok(serde_json::to_string(&Output {
        motion,
        camera,
        capture,
        moved,
        point,
    })?)
}

#[derive(Deserialize)]
struct Zoom {
    cursor: Option<Point>,
    zoom: f64,
}
crate::instrument_view!(BoardZoom, Zoom, ZoomCommand, zoom_controls);

fn zoom_controls(view: &Zoom, send: Callback<ZoomCommand>) -> Element {
    let percent = (view.zoom * 100.0).round();
    rsx! {
        div{
            class:"pcb-zoom",
            if let Some(cursor)=view.cursor{
                span{{xy(cursor)}}
            }
            button{
                aria_label:"Zoom out",
                onclick:move |_|send.call(ZoomCommand::Out),
                "−"
            }
            span{"{percent}%"}
            button{
                aria_label:"Zoom in",
                onclick:move |_|send.call(ZoomCommand::In),
                "+"
            }
            button{
                onclick:move |_|send.call(ZoomCommand::Fit),
                "Fit"
            }
        }
    }
}
