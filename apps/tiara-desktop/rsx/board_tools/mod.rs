mod annotation;
mod artwork;
mod print;
mod projection;
mod route;

use serde::Deserialize;

type Point = [f64; 2];

#[derive(Deserialize)]
struct Layout {
    width: f64,
    height: f64,
    parts: Vec<Part>,
    tracks: Vec<Track>,
    #[serde(default)]
    legends: Vec<artwork::Legend>,
}

#[derive(Deserialize)]
struct Part {
    #[serde(default)]
    footprint: String,
    reference: String,
    value: String,
    at: Option<Point>,
    rotation: i32,
    pads: Vec<Pad>,
    #[serde(default)]
    graphics: Vec<artwork::Graphic>,
}

#[derive(Deserialize)]
struct Track {
    net: String,
    width: f64,
    points: Vec<Point>,
    layer: Option<Side>,
}

#[derive(Deserialize)]
struct Pad {
    number: String,
    at: Point,
    size: Point,
    angle: f64,
    kind: String,
    shape: String,
    drill: Option<Point>,
    radius: Option<f64>,
    net: Option<String>,
    layers: Vec<String>,
    stack: Option<Stack>,
}

#[derive(Deserialize)]
struct Stack {
    back: Face,
}

#[derive(Deserialize)]
struct Face {
    shape: String,
    size: Point,
    offset: Point,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Side {
    Front,
    Back,
}

impl Side {
    const fn label(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Back => "back",
        }
    }
}

fn xy([x, y]: Point) -> String {
    format!("{x:.3}, {y:.3} mm")
}

#[path = "../pcb_board/drawing.rs"]
mod drawing;
