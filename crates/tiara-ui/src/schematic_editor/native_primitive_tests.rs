//! Software checks for SE-NATIVE-PRIMITIVE-001. All fixtures are TIARA-owned.

use iced::{Color, Point, Size, Vector};
use tiara_core::ddb_device::{Figure, Place};
use tiara_core::ddb_graphics::{Shape, ShapeMode, Text};
use tiara_core::schematic_document::Rotation;

use crate::shared::theme::{CustomThemeFile, ThemeColor};
use crate::widget_test_host::WidgetTestHost;

const ORIENTATIONS: [(Rotation, bool); 8] = [
    (Rotation::None, false),
    (Rotation::None, true),
    (Rotation::Quarter, false),
    (Rotation::Quarter, true),
    (Rotation::Half, false),
    (Rotation::Half, true),
    (Rotation::ThreeQuarters, false),
    (Rotation::ThreeQuarters, true),
];

fn oriented(x: f32, y: f32, rotation: Rotation, mirrored: bool) -> Point {
    let x = if mirrored { -x } else { x };
    match rotation {
        Rotation::None => Point::new(x, y),
        Rotation::Quarter => Point::new(-y, x),
        Rotation::Half => Point::new(-x, -y),
        Rotation::ThreeQuarters => Point::new(y, -x),
    }
}

fn raster(
    figures: &[Figure],
    rotation: Rotation,
    mirrored: bool,
    zoom: &'static str,
    dpi: f64,
) -> Result<tiny_skia::Pixmap, String> {
    let editor = super::SchematicEditor {
        zoom,
        ..super::SchematicEditor::default()
    };
    let item = super::symbol_drawing(figures, rotation, mirrored, 1.0, Color::BLACK)
        .ok_or("native geometry missing")?
        .translated(Vector::new(100.0, 100.0));
    let scene = super::scene::Scene {
        items: vec![item],
        camera: editor.camera(),
        grid: None,
        interactive: true,
    };
    let mut theme = CustomThemeFile::default();
    theme.canvas.paper = ThemeColor::rgb(255, 255, 255);
    let colors = theme.clone();
    let mut host = WidgetTestHost::new(Size::new(400.0, 400.0));
    let physical = if (dpi - 1.0).abs() < f64::EPSILON {
        400
    } else if (dpi - 1.5).abs() < f64::EPSILON {
        600
    } else {
        800
    };
    host.raster(
        iced::widget::container(iced::Element::new(scene))
            .style(move |theme| super::chrome::canvas_style(colors.tokens, colors.canvas, theme))
            .into(),
        &theme.iced_theme(),
        Size::new(physical, physical),
        dpi,
    )
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "owned sample coordinates are positive and inside the raster"
)]
fn rgb(pixels: &tiny_skia::Pixmap, at: Point, zoom: f32, dpi: f32) -> [u8; 3] {
    let x = ((100.0 + at.x).mul_add(zoom, super::view_transform::MARGIN) * dpi).floor() as u32;
    let y = ((100.0 + at.y).mul_add(zoom, super::view_transform::MARGIN) * dpi).floor() as u32;
    let pixel = pixels.pixel(x, y).unwrap();
    // iced_tiny_skia emits softbuffer BGR order, including into a Pixmap.
    [pixel.blue(), pixel.green(), pixel.red()]
}

#[test]
fn shapes_keep_mode_paint_quarter_center_and_sector_without_radial_strokes() -> Result<(), String> {
    for (rotation, mirrored) in ORIENTATIONS {
        for (sx, sy) in [(1_i16, 1_i16), (-1, 1), (1, -1), (-1, -1)] {
            for mode in [
                ShapeMode::Rectangle,
                ShapeMode::Ellipse,
                ShapeMode::QuarterArc,
            ] {
                let shape = Figure::Shape(Shape {
                    mode,
                    from: Place { x: 0, y: 0 },
                    to: Place {
                        x: 64 * sx,
                        y: 48 * sy,
                    },
                    stroke: [255, 0, 0],
                    fill: Some([0, 255, 0]),
                    width: 6,
                });
                for (zoom, factor, dpi) in
                    [("50%", 0.5, 1.0), ("100%", 1.0, 1.5), ("200%", 2.0, 2.0)]
                {
                    let pixels = raster(
                        std::slice::from_ref(&shape),
                        rotation,
                        mirrored,
                        zoom,
                        f64::from(dpi),
                    )?;
                    let point =
                        |x, y| oriented(x * f32::from(sx), y * f32::from(sy), rotation, mirrored);
                    let sample = |x, y| rgb(&pixels, point(x, y), factor, dpi);
                    assert_eq!(
                        sample(16.0, 30.0),
                        [0, 255, 0],
                        "{mode:?} {rotation:?} mirror {mirrored} signs {sx}/{sy} {zoom}/{dpi}"
                    );
                    if mode == ShapeMode::QuarterArc {
                        let arc = sample(
                            64.0 / std::f32::consts::SQRT_2,
                            48.0 - 48.0 / std::f32::consts::SQRT_2,
                        );
                        assert!(arc[0] > 200 && arc[1] < 100, "wrong quarter: {arc:?}");
                        assert!(
                            sample(0.5, 24.0)[0] < 150,
                            "radial edge must have no red stroke"
                        );
                        assert_eq!(sample(60.0, 3.0), [255; 3]);
                    } else {
                        assert_eq!(
                            sample(0.0, 0.0),
                            if mode == ShapeMode::Rectangle {
                                [255, 0, 0]
                            } else {
                                [255; 3]
                            }
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

fn text(raw: &[u8], font: &[u8]) -> Text {
    let mut body = Vec::new();
    for value in [raw, font] {
        body.push(u8::try_from(value.len()).unwrap());
        body.extend(value);
        body.push(0);
    }
    body.extend(12_i16.to_le_bytes());
    body.extend((-6_i16).to_le_bytes());
    body.extend(3.0_f64.to_le_bytes());
    body.extend([1, 1]);
    body.extend(0x0000_00ff_u32.to_le_bytes());
    Text::decode(&body).unwrap()
}

#[test]
fn text_uses_installed_metrics_upright_center_source_style_and_real_glyphs() -> Result<(), String> {
    use iced::advanced::text::Paragraph as _;
    // Font assets stay outside the repository. Other platforms still run all
    // format tests; this Windows-font raster check needs an installed Arial.
    if !installed_font("Arial") {
        return Ok(());
    }
    let source = text(b"~AB~C", b"Arial");
    let reference = super::native_text::TextDrawing::new(&source, Rotation::None, false, 1.0)?;
    assert_eq!(reference.text, "ABC");
    assert_eq!(reference.font.weight, iced::font::Weight::Bold);
    assert_eq!(reference.font.style, iced::font::Style::Italic);
    assert_eq!(reference.color, Color::from_rgb8(255, 0, 0));
    assert_eq!(reference.overbars.len(), 1);
    assert!(reference.overbars[0].1 > 0.0 && reference.overbars[0].1 < reference.width);
    for (rotation, mirrored) in ORIENTATIONS {
        let drawing = super::native_text::TextDrawing::new(&source, rotation, mirrored, 1.0)?;
        let expected = source
            .anchor(
                f64::from(reference.width),
                f64::from(reference.height),
                rotation,
                mirrored,
            )
            .unwrap();
        assert!((f64::from(drawing.at.x) - expected.0).abs() < 1e-6);
        assert!((f64::from(drawing.at.y) - expected.1).abs() < 1e-6);
        assert!((drawing.width - reference.width).abs() < 1e-6);
        assert!((drawing.height - reference.height).abs() < 1e-6);
        let pixels = raster(
            &[Figure::Text(source.clone())],
            rotation,
            mirrored,
            "100%",
            1.0,
        )?;
        let red = pixels
            .pixels()
            .iter()
            .filter(|pixel| pixel.blue() > 180 && pixel.green() < 100 && pixel.red() < 100)
            .count();
        assert!(red > 100, "text missing in {rotation:?}, mirror {mirrored}");
    }
    // Verify glyph IDs and actual selected font, rather than counting a tofu box.
    for (raw, family) in [(b"ABC".as_slice(), "Arial"), (&[0xb3, 0xae], "Symbol")] {
        if !installed_font(family) {
            continue;
        }
        let formatted = text(raw, family.as_bytes()).formatted().unwrap();
        let font = super::native_text::resolve_font(family, false, false)?;
        let paragraph = super::native_text::measure(&formatted.text, 32.0, font);
        assert!(paragraph.min_width() > 0.0);
        let mut system = iced::advanced::graphics::text::font_system()
            .write()
            .unwrap();
        for glyph in paragraph
            .buffer()
            .lines
            .iter()
            .filter_map(|line| line.layout_opt().as_ref())
            .flatten()
            .flat_map(|line| &line.glyphs)
        {
            assert_ne!(glyph.glyph_id, 0, "missing {family} glyph");
            let face = system.raw().db().face(glyph.font_id).unwrap();
            assert!(
                face.families.iter().any(|(name, _)| name == family),
                "unexpected font substitution: {:?}",
                face.families
            );
        }
        drop(system);
    }
    assert!(
        super::native_text::TextDrawing::new(
            &text(b"ABC", b"TIARA absent font 31fbb7"),
            Rotation::None,
            false,
            1.0
        )
        .err()
        .unwrap()
        .contains("not installed")
    );
    Ok(())
}

fn installed_font(family: &str) -> bool {
    iced::advanced::graphics::text::font_system()
        .write()
        .unwrap()
        .raw()
        .db()
        .faces()
        .any(|face| face.families.iter().any(|(name, _)| name == family))
}
