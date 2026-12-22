use iced::{Point as PixelPoint, Rectangle, Size, Vector};

use super::{
    Point, SchematicEditor,
    view_transform::{self, Camera, MARGIN, ViewTransform},
    zoom,
};

impl SchematicEditor {
    pub(super) fn camera(&self) -> Camera {
        let (width, height) = self.page().size_in_units();
        Camera {
            zoom: self.zoom,
            origin: Vector::new(
                view_transform::pixels(self.view_origin.x),
                view_transform::pixels(self.view_origin.y),
            ),
            offset: self.view_offset,
            window_scale: self.window_scale,
            page: Size::new(width, height),
        }
    }

    pub(super) fn transform(&self) -> ViewTransform {
        self.camera()
            .resolve(self.viewport_size, self.viewport_contents)
    }

    pub(super) fn change_zoom(&mut self, choice: &'static str, anchor: Option<PixelPoint>) {
        let anchor = anchor.unwrap_or_else(|| {
            PixelPoint::new(
                self.viewport_size.width / 2.0,
                self.viewport_size.height / 2.0,
            )
        });
        let world = self.transform().inverse(anchor);
        self.zoom = choice;
        self.window_scale = None;
        if !zoom::is_fitted(choice) {
            let shifted = self.transform().project(world);
            self.view_offset = self.view_offset + (anchor - shifted);
        }
    }

    pub(super) fn wheel_zoom(
        &mut self,
        delta: f32,
        at: PixelPoint,
        size: Size,
        contents: Rectangle,
    ) {
        if !delta.is_finite() || delta == 0.0 {
            return;
        }
        self.viewport_size = size;
        self.viewport_contents = contents;
        let current = if zoom::is_fitted(self.zoom) || self.window_scale.is_some() {
            zoom::nearest(percentage(self.transform().scale))
        } else {
            self.zoom
        };
        let choice = if delta > 0.0 {
            zoom::closer(current)
        } else {
            zoom::further(current)
        };
        self.change_zoom(choice, Some(at));
    }

    pub(super) fn pan_view(&mut self, delta: Vector) {
        if !delta.x.is_finite() || !delta.y.is_finite() {
            return;
        }
        if zoom::is_fitted(self.zoom) {
            let transform = self.transform();
            self.zoom = zoom::nearest(percentage(transform.scale));
            self.window_scale = Some(transform.scale);
            self.view_origin = Point::new(0, 0);
            self.view_offset = transform.translation - Vector::new(MARGIN, MARGIN);
        }
        self.view_offset = self.view_offset + delta;
    }

    pub(super) fn fit_zoom_window(&mut self, from: Point, to: Point) {
        if from.x == to.x || from.y == to.y {
            return;
        }
        let bounds = Rectangle::new(
            PixelPoint::new(
                view_transform::pixels(from.x.min(to.x)),
                view_transform::pixels(from.y.min(to.y)),
            ),
            Size::new(
                view_transform::span(from.x.abs_diff(to.x)),
                view_transform::span(from.y.abs_diff(to.y)),
            ),
        );
        let transform = view_transform::fit(self.viewport_size, bounds, false);
        self.zoom = zoom::nearest(percentage(transform.scale));
        self.window_scale = Some(transform.scale);
        self.view_origin = Point::new(0, 0);
        self.view_offset = transform.translation - Vector::new(MARGIN, MARGIN);
    }

    pub(super) fn visible_content(&self) -> Rectangle {
        let transform = self.transform();
        Rectangle::new(
            transform.inverse(PixelPoint::new(MARGIN, MARGIN)),
            Size::new(
                (self.viewport_size.width - MARGIN - MARGIN).max(0.0) / transform.scale,
                (self.viewport_size.height - MARGIN - MARGIN).max(0.0) / transform.scale,
            ),
        )
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the percentage is rounded, nonnegative, and saturates at the integer limit"
)]
fn percentage(scale: f32) -> u32 {
    (scale * 100.0).round().max(1.0) as u32
}
