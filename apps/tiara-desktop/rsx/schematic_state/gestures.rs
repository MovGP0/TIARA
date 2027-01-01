use super::{Camera, Point, Rectangle};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Deserialize, Serialize)]
enum Marker {
    Input,
    Output,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Object {
    Part,
    Shape,
    Picture,
    TitleBlock,
    Label,
}

#[derive(Deserialize)]
struct Target {
    id: i64,
    at: Point,
    kind: Object,
    selected: Vec<i64>,
    child: bool,
}

impl Target {
    fn ids(&self) -> Vec<i64> {
        if self.selected.contains(&self.id) {
            self.selected.clone()
        } else {
            vec![self.id]
        }
    }

    const fn delayed(&self) -> bool {
        matches!(
            self.kind,
            Object::Picture | Object::TitleBlock | Object::Label
        )
    }

    fn edit(&self, delta: Point) -> EditCommand {
        let id = self.id;
        let from = [self.at.x, self.at.y];
        let selected = self.selected.clone();
        let Point { x: dx, y: dy } = delta;
        match self.kind {
            Object::Picture => EditCommand::DragPicture {
                id,
                from,
                dx,
                dy,
                selected,
            },
            Object::TitleBlock => EditCommand::DragTitleBlock {
                id,
                from,
                dx,
                dy,
                selected,
            },
            _ => EditCommand::Drag {
                id,
                from: self.at,
                to: Point {
                    x: self.at.x + dx,
                    y: self.at.y + dy,
                },
                selected,
            },
        }
    }
}

#[derive(Deserialize)]
enum Start {
    Pan,
    Window,
    Marker(Marker),
    Select(bool),
    Component(Target),
}

#[derive(Deserialize)]
struct Origin {
    pointer: i32,
    screen: Point,
    camera: Camera,
    grid: f64,
    start: Start,
}

impl Origin {
    const fn world(&self, point: Point) -> Point {
        Point {
            x: (point.x - self.camera.x) / self.camera.scale / self.grid,
            y: (point.y - self.camera.y) / self.camera.scale / self.grid,
        }
    }

    const fn region(&self, screen: Point) -> Rectangle {
        Rectangle {
            from: self.world(self.screen),
            to: self.world(screen),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
enum EditCommand {
    Select {
        id: Option<i64>,
    },
    Drag {
        id: i64,
        from: Point,
        to: Point,
        selected: Vec<i64>,
    },
    DragPicture {
        id: i64,
        from: [f64; 2],
        dx: f64,
        dy: f64,
        selected: Vec<i64>,
    },
    DragTitleBlock {
        id: i64,
        from: [f64; 2],
        dx: f64,
        dy: f64,
        selected: Vec<i64>,
    },
    AnalysisMarker {
        kind: Marker,
        at: Point,
        reference: Point,
    },
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum GestureCommand {
    Capture {
        pointer: i32,
    },
    Release {
        pointer: i32,
    },
    Clear,
    Pan {
        delta: Point,
    },
    Marker {
        at: Point,
        reference: Point,
    },
    Window {
        region: Rectangle,
    },
    Fit {
        region: Rectangle,
    },
    Select {
        region: Rectangle,
    },
    SelectMany {
        region: Rectangle,
        add: bool,
    },
    Preview {
        ids: Vec<i64>,
        delta: Point,
        #[serde(skip_serializing_if = "Option::is_none")]
        edit: Option<EditCommand>,
    },
    Commit {
        edit: EditCommand,
        pin: Option<Point>,
    },
    Assign {
        ids: Vec<i64>,
    },
    Edit {
        edit: EditCommand,
    },
    Escape,
}

#[derive(Default)]
struct State {
    origin: Option<Origin>,
    moving: bool,
    waiting: bool,
    delta: Point,
}

type Commands = Vec<GestureCommand>;

impl State {
    fn clear(&mut self, commands: &mut Commands) {
        if let Some(origin) = self.origin.take() {
            commands.push(GestureCommand::Clear);
            if !self.waiting {
                commands.push(GestureCommand::Release {
                    pointer: origin.pointer,
                });
            }
        }
        *self = Self::default();
    }

    fn begin(&mut self, origin: Origin, commands: &mut Commands) {
        use GestureCommand::{Capture, Fit, Marker, Preview, Window};
        let at = origin.world(origin.screen);
        if matches!(origin.start, Start::Window)
            && let Some(previous) = &self.origin
        {
            let from = previous.world(previous.screen).snap();
            self.clear(commands);
            commands.push(Fit {
                region: Rectangle {
                    from,
                    to: at.snap(),
                },
            });
            return;
        }
        self.clear(commands);
        match &origin.start {
            Start::Window => commands.push(Window {
                region: Rectangle {
                    from: at.snap(),
                    to: at.snap(),
                },
            }),
            Start::Marker(_) => commands.push(Marker {
                at: at.marker(),
                reference: at.marker(),
            }),
            Start::Component(item) => commands.push(Preview {
                ids: item.ids(),
                delta: Point::default(),
                edit: None,
            }),
            _ => {}
        }
        if !matches!(&origin.start, Start::Component(item) if item.delayed()) {
            commands.push(Capture {
                pointer: origin.pointer,
            });
        }
        self.origin = Some(origin);
    }

    fn motion(&mut self, pointer: i32, point: Point, primary: bool, commands: &mut Commands) {
        let Some(origin) = &mut self.origin else {
            return;
        };
        if !self.waiting && pointer != origin.pointer {
            return;
        }
        let region = origin.region(point);
        let distance = point.offset(origin.screen);
        self.moving |= distance.x.hypot(distance.y) >= 3.0;
        match &origin.start {
            Start::Pan => {
                commands.push(GestureCommand::Pan { delta: distance });
                origin.screen = point;
            }
            Start::Window if primary => commands.push(GestureCommand::Window {
                region: Rectangle {
                    from: region.from.snap(),
                    to: region.to.snap(),
                },
            }),
            Start::Marker(_) => commands.push(GestureCommand::Marker {
                at: region.from.marker(),
                reference: region.to.marker(),
            }),
            Start::Select(_) if self.moving => commands.push(GestureCommand::Select { region }),
            Start::Component(item) if self.moving => {
                if item.delayed() {
                    commands.push(GestureCommand::Capture { pointer });
                }
                let delta = region.to.offset(region.from).snap();
                if self.delta != delta {
                    self.delta = delta;
                    let route = item.kind == Object::Part && delta != Point::default();
                    commands.push(GestureCommand::Preview {
                        ids: item.ids(),
                        delta,
                        edit: route.then(|| item.edit(delta)),
                    });
                }
            }
            _ => {}
        }
    }

    fn end(
        &mut self,
        pointer: i32,
        point: Point,
        cancel: bool,
        dropped: bool,
        commands: &mut Commands,
    ) {
        if self.waiting
            || self
                .origin
                .as_ref()
                .is_none_or(|origin| origin.pointer != pointer)
        {
            return;
        }
        if cancel {
            self.clear(commands);
            return;
        }
        let Some(origin) = self.origin.take() else {
            return;
        };
        let distance = point.offset(origin.screen);
        let moved = self.moving || distance.x.hypot(distance.y) >= 3.0;
        let region = origin.region(point);
        commands.push(GestureCommand::Release { pointer });
        match &origin.start {
            Start::Window => {
                let region = Rectangle {
                    from: region.from.snap(),
                    to: region.to.snap(),
                };
                if region.from == region.to {
                    // A first click waits for the second corner without capture.
                    self.origin = Some(origin);
                    self.waiting = true;
                    return;
                }
                commands.push(GestureCommand::Clear);
                commands.push(GestureCommand::Fit { region });
            }
            Start::Marker(kind) => {
                let at = region.from.marker();
                let reference = region.to.marker();
                commands.push(GestureCommand::Clear);
                if at != reference {
                    commands.push(GestureCommand::Edit {
                        edit: EditCommand::AnalysisMarker {
                            kind: *kind,
                            at,
                            reference,
                        },
                    });
                    commands.push(GestureCommand::Escape);
                }
            }
            Start::Select(add) => {
                commands.push(GestureCommand::Clear);
                if moved {
                    commands.push(GestureCommand::SelectMany { region, add: *add });
                } else if !add {
                    commands.push(GestureCommand::Edit {
                        edit: EditCommand::Select { id: None },
                    });
                }
            }
            Start::Component(item) => finish_component(item, region, moved, dropped, commands),
            Start::Pan => {}
        }
        *self = Self::default();
    }
}

fn finish_component(
    item: &Target,
    region: Rectangle,
    moved: bool,
    dropped: bool,
    commands: &mut Commands,
) {
    let delta = region.to.offset(region.from).snap();
    if moved && dropped {
        commands.push(GestureCommand::Clear);
        commands.push(GestureCommand::Assign { ids: item.ids() });
    } else if moved && delta != Point::default() {
        commands.push(GestureCommand::Commit {
            edit: item.edit(delta),
            pin: None,
        });
    } else if item.child || (item.delayed() && item.selected == [item.id]) {
        commands.push(GestureCommand::Clear);
    } else {
        commands.push(GestureCommand::Commit {
            edit: EditCommand::Select { id: Some(item.id) },
            pin: (!matches!(item.kind, Object::Picture | Object::TitleBlock))
                .then(|| region.from.snap()),
        });
    }
}

#[derive(Deserialize)]
enum GestureEvent {
    Begin(Origin),
    Motion {
        pointer: i32,
        point: Point,
        primary: bool,
    },
    End {
        pointer: i32,
        point: Point,
        cancel: bool,
        dropped: bool,
    },
    Camera(Camera),
    Leave,
    Cancel,
}

#[wasm_bindgen]
#[derive(Default)]
pub struct SheetGestures(State);

#[wasm_bindgen]
impl SheetGestures {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const methods"
    )]
    pub fn active(&self) -> bool {
        self.0.origin.is_some()
    }

    pub fn capturing(&self) -> bool {
        self.active() && !self.0.waiting
    }

    pub fn kind(&self) -> Option<String> {
        self.0.origin.as_ref().map(|origin| {
            match origin.start {
                Start::Pan => "pan",
                Start::Window => "window",
                Start::Marker(_) => "marker",
                Start::Select(_) => "selection",
                Start::Component(_) => "component",
            }
            .into()
        })
    }

    pub fn dispatch(&mut self, input: &str) -> Result<String, JsError> {
        let mut commands = Commands::new();
        let state = &mut self.0;
        match serde_json::from_str(input)? {
            GestureEvent::Begin(origin) => state.begin(origin, &mut commands),
            GestureEvent::Motion {
                pointer,
                point,
                primary,
            } => state.motion(pointer, point, primary, &mut commands),
            GestureEvent::End {
                pointer,
                point,
                cancel,
                dropped,
            } => state.end(pointer, point, cancel, dropped, &mut commands),
            GestureEvent::Camera(camera) => {
                if state
                    .origin
                    .as_ref()
                    .is_some_and(|o| !matches!(o.start, Start::Pan) && o.camera != camera)
                {
                    state.clear(&mut commands);
                }
            }
            GestureEvent::Leave => {
                if !state.moving
                    && state.origin.as_ref().is_some_and(
                        |o| matches!(&o.start,Start::Component(item) if item.delayed()),
                    )
                {
                    state.clear(&mut commands);
                }
            }
            GestureEvent::Cancel => state.clear(&mut commands),
        }
        Ok(serde_json::to_string(&commands)?)
    }
}
