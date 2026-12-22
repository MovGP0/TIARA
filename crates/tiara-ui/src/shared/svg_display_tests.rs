//! SE-SVG-DISPLAY-SCALE-001: actual SVG widget output without a window.

use iced::widget::{container, svg};
use iced::{Color, ContentFit, Element, Length, Padding, Radians, Size, Theme};

use crate::widget_test_host::WidgetTestHost;

const QUADRANTS: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='24' viewBox='0 0 40 24'><path fill='red' d='M0 0h20v12H0z'/><path fill='#00ff00' d='M20 0h20v12H20z'/><path fill='blue' d='M0 12h20v12H0z'/><path fill='yellow' d='M20 12h20v12H20z'/></svg>";
const SCALES: [(f64, f32, Size<u32>); 3] = [
    (1.0, 1.0, Size::new(180, 120)),
    (1.5, 1.5, Size::new(270, 180)),
    (2.0, 2.0, Size::new(360, 240)),
];

fn view(
    handle: svg::Handle,
    size: Size,
    angle: f32,
    color: Option<Color>,
    opacity: f32,
    paper: Color,
) -> Element<'static, ()> {
    let drawing = svg(handle)
        .width(size.width)
        .height(size.height)
        .content_fit(ContentFit::Fill)
        .rotation(Radians(angle))
        .opacity(opacity)
        .style(move |_, _| svg::Style { color });
    container(drawing)
        .padding(Padding {
            left: 32.0,
            top: 24.0,
            right: 0.0,
            bottom: 0.0,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style::default().background(paper))
        .into()
}

fn raster(
    view: Element<'_, ()>,
    scale: (f64, f32, Size<u32>),
) -> Result<tiny_skia::Pixmap, String> {
    WidgetTestHost::new(Size::new(180.0, 120.0)).raster(view, &Theme::Light, scale.2, scale.0)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "owned logical samples are positive and inside the test raster"
)]
fn pixel(image: &tiny_skia::Pixmap, x: f32, y: f32, scale: f32) -> [u8; 3] {
    let color = image
        .pixel((x * scale).floor() as u32, (y * scale).floor() as u32)
        .unwrap();
    // The software renderer emits softbuffer BGR order, including in a Pixmap.
    [color.blue(), color.green(), color.red()]
}

#[test]
fn svg_widget_keeps_position_size_source_color_rotation_opacity_and_tint_at_each_display_scale()
-> Result<(), String> {
    for scale in SCALES {
        for paper in [Color::WHITE, Color::from_rgb8(20, 20, 20)] {
            for (angle, expected) in [
                (0.0, [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]]),
                (
                    std::f32::consts::PI,
                    [[255, 255, 0], [0, 0, 255], [0, 255, 0], [255, 0, 0]],
                ),
            ] {
                let image = raster(
                    view(
                        svg::Handle::from_memory(QUADRANTS.as_bytes()),
                        Size::new(40.0, 24.0),
                        angle,
                        None,
                        1.0,
                        paper,
                    ),
                    scale,
                )?;
                for ((x, y), color) in [(42.0, 30.0), (62.0, 30.0), (42.0, 42.0), (62.0, 42.0)]
                    .into_iter()
                    .zip(expected)
                {
                    assert_eq!(
                        pixel(&image, x, y, scale.1),
                        color,
                        "display scale {}, angle {angle}",
                        scale.0
                    );
                }
                let [r, g, b, _] = paper.into_rgba8();
                assert_eq!(pixel(&image, 30.0, 30.0, scale.1), [r, g, b]);
                assert_eq!(pixel(&image, 74.0, 30.0, scale.1), [r, g, b]);
            }
            let image = raster(
                view(
                    svg::Handle::from_memory(QUADRANTS.as_bytes()),
                    Size::new(40.0, 24.0),
                    0.0,
                    Some(Color::from_rgb8(40, 100, 200)),
                    0.5,
                    paper,
                ),
                scale,
            )?;
            let [r, g, b, _] = paper.into_rgba8();
            let expected = [r, g, b]
                .map(f32::from)
                .into_iter()
                .zip([40.0, 100.0, 200.0])
                .map(|(paper, ink)| f32::midpoint(paper, ink))
                .collect::<Vec<_>>();
            for (x, y) in [(42.0, 30.0), (62.0, 30.0), (42.0, 42.0), (62.0, 42.0)] {
                for (actual, expected) in pixel(&image, x, y, scale.1).into_iter().zip(&expected) {
                    assert!(
                        (f32::from(actual) - expected).abs() <= 1.0,
                        "tint or opacity changed at {}",
                        scale.0
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn vector_rasterization_retains_physical_one_pixel_detail_at_double_display_scale()
-> Result<(), String> {
    use std::fmt::Write as _;
    let mut source =
        "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='24' viewBox='0 0 40 24'>"
            .to_owned();
    for x in 0..40 {
        write!(
            source,
            "<rect x='{x}' width='.5' height='24' fill='black'/>"
        )
        .unwrap();
    }
    source.push_str("</svg>");
    let scale = SCALES[2];
    let image = raster(
        view(
            svg::Handle::from_memory(source.into_bytes()),
            Size::new(40.0, 24.0),
            0.0,
            None,
            1.0,
            Color::WHITE,
        ),
        scale,
    )?;
    for x in 32..72_u16 {
        assert_eq!(pixel(&image, f32::from(x) + 0.25, 30.0, scale.1), [0; 3]);
        assert_eq!(pixel(&image, f32::from(x) + 0.75, 30.0, scale.1), [255; 3]);
    }
    Ok(())
}

#[test]
fn packaged_toolbar_glyph_and_generated_print_page_stay_in_control_bounds() -> Result<(), String> {
    let glyph = super::vector_icons::packaged(super::icon_catalog::COMMANDS)
        .remove("stop")
        .ok_or("packaged stop glyph missing")?;
    let mut editor = crate::schematic_editor::SchematicEditor::default();
    editor
        .sheet_mut()
        .place("R", tiara_core::schematic_document::Point::new(4, 4));
    let print = svg::Handle::from_memory(editor.drawing().into_bytes());
    let (across, down) = editor.page().size();
    let page_size = Size::new(40.0, 40.0 * down / across);
    for scale in SCALES {
        let image = raster(
            view(
                glyph.clone(),
                Size::new(18.0, 18.0),
                0.0,
                Some(Color::WHITE),
                1.0,
                Color::BLACK,
            ),
            scale,
        )?;
        assert!(
            pixel(&image, 35.75, 33.0, scale.1)
                .iter()
                .all(|channel| *channel > 200),
            "toolbar outline missing at {}",
            scale.0
        );
        assert_eq!(pixel(&image, 53.0, 33.0, scale.1), [0; 3]);
        let image = raster(
            view(print.clone(), page_size, 0.0, None, 1.0, Color::BLACK),
            scale,
        )?;
        assert_eq!(
            pixel(&image, 34.0, 26.0, scale.1),
            [255; 3],
            "print page moved at {}",
            scale.0
        );
        assert_eq!(pixel(&image, 74.0, 26.0, scale.1), [0; 3]);
    }
    Ok(())
}

struct ClippedSvg;

impl iced::widget::canvas::Program<()> for ClippedSvg {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        let mut frame = iced::widget::canvas::Frame::new(renderer, bounds.size());
        frame.draw_svg(
            iced::Rectangle {
                x: 32.0,
                y: 24.0,
                width: 40.0,
                height: 24.0,
            },
            &svg::Handle::from_memory(QUADRANTS.as_bytes()),
        );
        vec![frame.into_geometry()]
    }
}

#[test]
fn svg_keeps_scroll_viewport_clip_and_parent_translation_at_each_display_scale()
-> Result<(), String> {
    for scale in SCALES {
        let canvas = iced::widget::canvas::Canvas::new(ClippedSvg)
            .width(100)
            .height(80);
        let bar = iced::widget::scrollable::Scrollbar::new()
            .width(0)
            .scroller_width(0);
        let clipped = iced::widget::scrollable(canvas)
            .width(60)
            .height(36)
            .direction(iced::widget::scrollable::Direction::Both {
                horizontal: bar,
                vertical: bar,
            });
        let image = raster(
            container(clipped)
                .padding(8)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style::default().background(Color::WHITE))
                .into(),
            scale,
        )?;
        assert_eq!(pixel(&image, 50.0, 38.0, scale.1), [255, 0, 0]);
        assert_eq!(pixel(&image, 64.0, 38.0, scale.1), [0, 255, 0]);
        assert_eq!(pixel(&image, 70.0, 38.0, scale.1), [255; 3]);
        assert_eq!(pixel(&image, 50.0, 46.0, scale.1), [255; 3]);
    }
    Ok(())
}
