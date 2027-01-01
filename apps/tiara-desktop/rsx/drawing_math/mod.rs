//! Shared drawing interactions for plot rows and complex phasor planes.
mod edits;
mod gestures;
mod placement;
mod view;

use crate::result_annotations::shape::{self, Kind, Pen};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

type Point = [f64; 2];

#[derive(Deserialize)]
struct Tool {
    kind: Kind,
    pen: Pen,
}

#[derive(Deserialize)]
struct Item {
    id: usize,
    key: usize,
    kind: Kind,
    pen: Pen,
    points: Vec<Point>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Plane {
    Curve {
        anchor: Option<usize>,
        free: bool,
    },
    Phasor {
        scale: f64,
        width: f64,
        height: f64,
        step: f64,
        labels_armed: bool,
    },
}

impl Plane {
    const fn curve(self) -> bool {
        matches!(self, Self::Curve { .. })
    }

    const fn size(self) -> Point {
        match self {
            Self::Curve { .. } => [880., 400.],
            Self::Phasor { width, height, .. } => [width, height],
        }
    }

    const fn inverse(self, [x, y]: Point) -> Point {
        match self {
            Self::Curve { .. } => [x, y],
            Self::Phasor {
                scale,
                width,
                height,
                ..
            } => [(x - width / 2.) / scale, (height / 2. - y) / scale],
        }
    }

    fn project(self, [x, y]: Point) -> [Option<f64>; 2] {
        let point = match self {
            Self::Curve { .. } => [x, y],
            Self::Phasor {
                scale,
                width,
                height,
                ..
            } => [
                x.mul_add(scale, width / 2.),
                (-y).mul_add(scale, height / 2.),
            ],
        };
        point.map(|value| value.is_finite().then_some(value))
    }
}

#[derive(Deserialize)]
struct Layer {
    items: Vec<Item>,
    tool: Option<Tool>,
    plane: Plane,
}

impl Layer {
    const fn editable(&self) -> bool {
        self.tool.is_none()
            && !matches!(
                self.plane,
                Plane::Phasor {
                    labels_armed: true,
                    ..
                }
            )
    }

    fn item(&self, id: usize) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum DrawingCommand {
    Start,
    Reject,
    Finish,
    Write {
        id: usize,
        points: Vec<Point>,
    },
    Insert {
        anchor: Option<usize>,
        points: Vec<Point>,
    },
    Move {
        id: usize,
        points: Vec<Point>,
        vertex: Option<usize>,
    },
    Delete {
        id: usize,
    },
    Edit {
        id: usize,
    },
    Menu {
        id: usize,
        point: Option<Point>,
    },
    Focus {
        id: usize,
    },
    Blur {
        id: usize,
    },
}

struct Placement {
    id: usize,
    pointer: Option<i32>,
    points: Vec<Point>,
    preview: Point,
    anchor: Option<usize>,
}

#[derive(Clone, Copy)]
struct Motion {
    id: usize,
    pointer: i32,
    start: Point,
    delta: Point,
    vertex: Option<usize>,
}

#[derive(Clone, Copy)]
struct Actions {
    model: Signal<Layer>,
    send: Callback<DrawingCommand>,
    placement: Signal<Option<Placement>>,
    motion: Signal<Option<Motion>>,
    focus: Signal<Option<usize>>,
}

fn translated(points: &[Point], [dx, dy]: Point, vertex: Option<usize>) -> Vec<Point> {
    points
        .iter()
        .enumerate()
        .map(|(index, &[x, y])| {
            if vertex.is_none_or(|v| v == index) {
                [x + dx, y + dy]
            } else {
                [x, y]
            }
        })
        .collect()
}
