//! Drive the real widget layout and event tree without a desktop or GPU.

use iced::{Element, Event, Point, Size};
use iced_runtime::core::{clipboard, mouse};
use iced_runtime::user_interface::{Cache, UserInterface};

pub struct WidgetTestHost {
    renderer: iced::Renderer,
    cache: Cache,
    size: Size,
}

impl WidgetTestHost {
    pub fn bounds<Message>(
        &mut self,
        view: Element<'_, Message>,
        name: &'static str,
    ) -> Option<iced::Rectangle> {
        let mut ui = UserInterface::build(
            view,
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut operation = WidgetBounds {
            id: iced_runtime::core::widget::Id::new(name),
            found: None,
        };
        ui.operate(&self.renderer, &mut operation);
        self.cache = ui.into_cache();
        operation.found
    }
    pub fn resize(&mut self, size: Size) {
        self.size = size;
    }

    pub fn new(size: Size) -> Self {
        Self {
            renderer: iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
                iced::Font::default(),
                iced::Pixels(16.0),
            )),
            cache: Cache::default(),
            size,
        }
    }

    pub fn event<Message>(
        &mut self,
        view: Element<'_, Message>,
        event: Event,
        at: Point,
    ) -> Vec<Message> {
        self.events(view, &[event], at)
    }

    pub fn events<Message>(
        &mut self,
        view: Element<'_, Message>,
        events: &[Event],
        at: Point,
    ) -> Vec<Message> {
        let mut ui = UserInterface::build(
            view,
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let _ = ui.update(
            events,
            mouse::Cursor::Available(at),
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        messages
    }

    /// Runs the actual widget draw route into memory, with no window or input.
    pub fn raster<Message>(
        &mut self,
        view: Element<'_, Message>,
        theme: &iced::Theme,
        physical_size: Size<u32>,
        dpi: f64,
    ) -> Result<tiny_skia::Pixmap, String> {
        let mut ui = UserInterface::build(
            view,
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let _ = ui.draw(
            &mut self.renderer,
            theme,
            &iced::advanced::renderer::Style {
                text_color: iced::Color::WHITE,
            },
            mouse::Cursor::Unavailable,
        );
        self.cache = ui.into_cache();
        let iced::Renderer::Secondary(renderer) = &mut self.renderer else {
            return Err("The test must use the software renderer".into());
        };
        let mut pixels = tiny_skia::Pixmap::new(physical_size.width, physical_size.height)
            .ok_or("Cannot allocate the test image")?;
        let mut mask = tiny_skia::Mask::new(physical_size.width, physical_size.height)
            .ok_or("Cannot allocate the test mask")?;
        renderer.draw(
            &mut pixels.as_mut(),
            &mut mask,
            &iced_tiny_skia::graphics::Viewport::with_physical_size(physical_size, dpi),
            &[iced::Rectangle::with_size(self.size)],
            iced::Color::BLACK,
            &[] as &[&str],
        );
        Ok(pixels)
    }
}

struct WidgetBounds {
    id: iced_runtime::core::widget::Id,
    found: Option<iced::Rectangle>,
}

impl iced_runtime::core::widget::Operation for WidgetBounds {
    fn container(
        &mut self,
        id: Option<&iced_runtime::core::widget::Id>,
        bounds: iced::Rectangle,
        children: &mut dyn FnMut(&mut dyn iced_runtime::core::widget::Operation),
    ) {
        if id == Some(&self.id) {
            self.found = Some(bounds);
        }
        children(self);
    }
}
