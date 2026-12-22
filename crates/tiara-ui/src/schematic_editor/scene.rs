//! Absolute document layout, clipped camera drawing, and event-time input.

use iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, renderer,
    widget::{Tree, tree},
};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector, event, mouse};
use tiara_core::schematic_document::Id;

use super::Message;
use super::view_transform::{Camera, MARGIN, grid_point};

pub struct Item<'a> {
    pub at: Point,
    pub content: Element<'a, Message>,
    pub fit: bool,
    pub hit: Option<Id>,
    pub segment: Option<(Point, Point)>,
    pub primitives: Vec<super::primitive::Drawing>,
}

impl Item<'_> {
    pub fn translated(mut self, by: Vector) -> Self {
        self.at = self.at + by;
        for primitive in &mut self.primitives {
            primitive.translate(by);
        }
        self.segment = self.segment.map(|(from, to)| (from + by, to + by));
        self
    }
    pub const fn identified(mut self, id: Id) -> Self {
        self.hit = Some(id);
        self
    }
    pub const fn transient(mut self) -> Self {
        self.fit = false;
        self
    }
}

pub struct Scene<'a> {
    pub items: Vec<Item<'a>>,
    pub camera: Camera,
    pub grid: Option<iced::Color>,
    pub interactive: bool,
}

#[derive(Default)]
struct SceneState {
    contents: Rectangle,
    reported: Option<(Size, Rectangle)>,
    left_down: bool,
    pan_at: Option<Point>,
    pointer: Option<Point>,
    finger: Option<iced::touch::Finger>,
    interactive: bool,
}

#[derive(Clone, Copy)]
struct PointerSample<'a> {
    layout: Layout<'a>,
    world: Point,
    snapped: tiara_core::schematic_document::Point,
    local: Point,
    over: bool,
    size: Size,
    scale: f32,
}

impl Scene<'_> {
    fn hit(&self, layout: Layout<'_>, at: Point, tolerance: f32) -> Option<Id> {
        let world_at = at - Vector::new(layout.bounds().x, layout.bounds().y);
        self.items
            .iter()
            .rev()
            .zip(layout.children().rev())
            .find_map(|(item, layout)| {
                let id = item.hit?;
                let hit = item.segment.map_or_else(
                    || {
                        let bounds = layout.bounds();
                        Rectangle {
                            x: bounds.x - tolerance,
                            y: bounds.y - tolerance,
                            width: 2.0f32.mul_add(tolerance, bounds.width),
                            height: 2.0f32.mul_add(tolerance, bounds.height),
                        }
                        .contains(at)
                    },
                    |(from, to)| {
                        let vector = to - from;
                        let length = vector.x.mul_add(vector.x, vector.y * vector.y);
                        let along = if length > 0.0 {
                            ((world_at.x - from.x)
                                .mul_add(vector.x, (world_at.y - from.y) * vector.y)
                                / length)
                                .clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        world_at.distance(from + vector * along) <= tolerance
                    },
                );
                hit.then_some(id)
            })
    }
}

impl Widget<Message, iced::Theme, iced::Renderer> for Scene<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SceneState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(SceneState::default())
    }
    fn children(&self) -> Vec<Tree> {
        self.items
            .iter()
            .map(|item| Tree::new(item.content.as_widget()))
            .collect()
    }
    fn diff(&self, tree: &mut Tree) {
        let elements: Vec<_> = self.items.iter().map(|item| &item.content).collect();
        tree.diff_children(&elements);
    }
    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let nodes: Vec<_> = self
            .items
            .iter()
            .zip(&mut tree.children)
            .map(|(item, state)| {
                item.content
                    .as_widget()
                    .layout(
                        state,
                        renderer,
                        &layout::Limits::new(Size::ZERO, Size::INFINITY),
                    )
                    .move_to(item.at)
            })
            .collect();
        let contents = self
            .items
            .iter()
            .zip(&nodes)
            .filter(|(item, _)| item.fit)
            .map(|(_, node)| node.bounds())
            .reduce(|left, right| left.union(&right))
            .unwrap_or_default();
        tree.state.downcast_mut::<SceneState>().contents = contents;
        layout::Node::with_children(
            limits.resolve(Length::Fill, Length::Fill, Size::ZERO),
            nodes,
        )
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let transform = self.camera.resolve(
            bounds.size(),
            tree.state.downcast_ref::<SceneState>().contents,
        );
        if let Some(color) = self.grid {
            let inner = Rectangle {
                x: bounds.x + MARGIN,
                y: bounds.y + MARGIN,
                width: (bounds.width - MARGIN - MARGIN).max(0.0),
                height: (bounds.height - MARGIN - MARGIN).max(0.0),
            };
            super::grid::paint(
                renderer,
                inner,
                clip,
                transform.scale,
                transform.translation + Vector::new(bounds.x, bounds.y),
                color,
            );
        }
        let local = layout;
        let mut world = transform.visible(bounds.size());
        world.x += bounds.x;
        world.y += bounds.y;
        let world_cursor = cursor
            .position()
            .filter(|point| bounds.contains(*point))
            .map(|point| {
                transform.inverse(Point::new(point.x - bounds.x, point.y - bounds.y))
                    + Vector::new(bounds.x, bounds.y)
            })
            .map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
        renderer.with_layer(clip, |renderer| {
            for ((item, state), child_layout) in
                self.items.iter().zip(&tree.children).zip(local.children())
            {
                if !item.primitives.is_empty() {
                    super::primitive::Drawing::draw_all(
                        &item.primitives,
                        renderer,
                        bounds,
                        transform,
                    );
                    continue;
                }
                renderer.with_transformation(transform.matrix(bounds.position()), |renderer| {
                    item.content.as_widget().draw(
                        state,
                        renderer,
                        theme,
                        style,
                        child_layout,
                        world_cursor,
                        &world,
                    );
                });
            }
        });
    }
    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) -> event::Status {
        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<SceneState>();
        if !state.prepare(bounds, self.interactive, &event, shell) {
            return event::Status::Ignored;
        }
        let transform = self.camera.resolve(bounds.size(), state.contents);
        let event_position = state.event_position(&event, cursor);
        let over = event_position.is_some_and(|point| bounds.contains(point));
        let position =
            event_position.map(|point| Point::new(point.x - bounds.x, point.y - bounds.y));
        let Some(position) = position else {
            return event::Status::Ignored;
        };
        let at = transform.inverse(position);
        let snapped = grid_point(at);
        let local = layout;
        let world_at = at + Vector::new(bounds.x, bounds.y);
        let mut world = transform.visible(bounds.size());
        world.x += bounds.x;
        world.y += bounds.y;
        let world_event = remap_event(&event, world_at);
        if over {
            for ((item, child), child_layout) in self
                .items
                .iter_mut()
                .rev()
                .zip(tree.children.iter_mut().rev())
                .zip(local.children().rev())
            {
                if item.content.as_widget_mut().on_event(
                    child,
                    world_event.clone(),
                    child_layout,
                    mouse::Cursor::Available(world_at),
                    renderer,
                    clipboard,
                    shell,
                    &world,
                ) == event::Status::Captured
                {
                    return event::Status::Captured;
                }
            }
        }
        let sample = PointerSample {
            layout: local,
            world: world_at,
            snapped,
            local: position,
            over,
            size: bounds.size(),
            scale: transform.scale,
        };
        self.dispatch(
            tree.state.downcast_mut::<SceneState>(),
            &event,
            sample,
            shell,
        )
    }
}

impl Scene<'_> {
    fn dispatch(
        &self,
        state: &mut SceneState,
        event: &Event,
        sample: PointerSample<'_>,
        shell: &mut Shell<'_, Message>,
    ) -> event::Status {
        let PointerSample {
            layout: local,
            world: world_at,
            snapped,
            local: position,
            over,
            size,
            scale,
        } = sample;
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(previous) = state.pan_at {
                    shell.publish(Message::PanView(position - previous));
                    state.pan_at = Some(position);
                }
                if state.pan_at.is_none() && (over || state.left_down) {
                    shell.publish(Message::PointerMoved(snapped.x, snapped.y));
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) if over => {
                state.pan_at = Some(position);
                return event::Status::Captured;
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Middle)) => {
                state.pan_at = None;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                state.left_down = true;
                shell.publish(Message::PointerMoved(snapped.x, snapped.y));
                shell.publish(Message::SheetHitPressed(
                    snapped,
                    self.hit(local, world_at, 4.0 / scale),
                ));
                return event::Status::Captured;
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.left_down => {
                state.left_down = false;
                shell.publish(Message::PointerMoved(snapped.x, snapped.y));
                shell.publish(Message::SheetReleased(snapped.x, snapped.y));
                return event::Status::Captured;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if over => {
                shell.publish(Message::ContextMenuRequested(snapped.x, snapped.y));
                return event::Status::Captured;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if over => {
                let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) =
                    delta;
                if *y != 0.0 {
                    shell.publish(Message::ZoomWheel(*y, position, size, state.contents));
                }
                return event::Status::Captured;
            }
            Event::Touch(event) => return self.touch(state, *event, sample, shell),
            _ => {}
        }
        event::Status::Ignored
    }

    fn touch(
        &self,
        state: &mut SceneState,
        event: iced::touch::Event,
        sample: PointerSample<'_>,
        shell: &mut Shell<'_, Message>,
    ) -> event::Status {
        let PointerSample {
            layout: local,
            world: world_at,
            snapped,
            over,
            scale,
            ..
        } = sample;
        match event {
            iced::touch::Event::FingerPressed { id, .. } if over && state.finger.is_none() => {
                state.finger = Some(id);
                state.left_down = true;
                shell.publish(Message::PointerMoved(snapped.x, snapped.y));
                shell.publish(Message::SheetHitPressed(
                    snapped,
                    self.hit(local, world_at, 4.0 / scale),
                ));
                return event::Status::Captured;
            }
            iced::touch::Event::FingerMoved { id, .. } if state.finger == Some(id) => {
                shell.publish(Message::PointerMoved(snapped.x, snapped.y));
                return event::Status::Captured;
            }
            iced::touch::Event::FingerLifted { id, .. } if state.finger == Some(id) => {
                state.finger = None;
                state.left_down = false;
                shell.publish(Message::SheetReleased(snapped.x, snapped.y));
                return event::Status::Captured;
            }
            iced::touch::Event::FingerLost { id, .. } if state.finger == Some(id) => {
                state.finger = None;
                state.left_down = false;
                shell.publish(Message::CancelTool);
            }
            _ => {}
        }
        event::Status::Ignored
    }
}

impl SceneState {
    fn prepare(
        &mut self,
        bounds: Rectangle,
        interactive: bool,
        event: &Event,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        if self.reported != Some((bounds.size(), self.contents)) {
            self.reported = Some((bounds.size(), self.contents));
            shell.publish(Message::ViewportMeasured(bounds.size(), self.contents));
        }
        if self.interactive != interactive {
            self.interactive = interactive;
            self.pointer = None;
        }
        if let Event::Mouse(mouse::Event::CursorMoved { position }) = event {
            self.pointer = Some(*position);
        }
        if !interactive {
            self.left_down = false;
            self.pan_at = None;
            self.finger = None;
            self.pointer = None;
            return false;
        }
        if matches!(event, Event::Window(iced::window::Event::Unfocused)) {
            self.left_down = false;
            self.pan_at = None;
            self.finger = None;
            self.pointer = None;
            return false;
        }
        true
    }

    fn event_position(&mut self, event: &Event, cursor: mouse::Cursor) -> Option<Point> {
        match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                self.pointer = Some(*position);
                Some(*position)
            }
            Event::Touch(
                iced::touch::Event::FingerPressed { position, .. }
                | iced::touch::Event::FingerMoved { position, .. }
                | iced::touch::Event::FingerLifted { position, .. }
                | iced::touch::Event::FingerLost { position, .. },
            ) => Some(*position),
            _ => self.pointer.or_else(|| cursor.position()),
        }
    }
}

fn remap_event(event: &Event, world_at: Point) -> Event {
    match event {
        Event::Mouse(mouse::Event::CursorMoved { .. }) => {
            Event::Mouse(mouse::Event::CursorMoved { position: world_at })
        }
        Event::Touch(iced::touch::Event::FingerPressed { id, .. }) => {
            Event::Touch(iced::touch::Event::FingerPressed {
                id: *id,
                position: world_at,
            })
        }
        Event::Touch(iced::touch::Event::FingerMoved { id, .. }) => {
            Event::Touch(iced::touch::Event::FingerMoved {
                id: *id,
                position: world_at,
            })
        }
        Event::Touch(iced::touch::Event::FingerLifted { id, .. }) => {
            Event::Touch(iced::touch::Event::FingerLifted {
                id: *id,
                position: world_at,
            })
        }
        Event::Touch(iced::touch::Event::FingerLost { id, .. }) => {
            Event::Touch(iced::touch::Event::FingerLost {
                id: *id,
                position: world_at,
            })
        }
        _ => event.clone(),
    }
}
