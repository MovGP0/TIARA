//! SE-PLACED-BODY-001: an actual installed palette placement draws a body.
//! SE-PLACEMENT-PREVIEW-001: cold-cache previews before the first sheet click.

use super::{Message, SchematicEditor};
use crate::shared::theme::CustomThemeFile;
use crate::widget_test_host::WidgetTestHost;
use iced::{Event, Size, mouse};

fn synthetic_picture(color: [u8; 3]) -> tiara_core::ddb_device::Figure {
    let mut bitmap = vec![255_u8; 54 + 24 * 4];
    bitmap[..54].fill(0);
    bitmap[..2].copy_from_slice(b"BM");
    let length = u32::try_from(bitmap.len()).unwrap();
    for (at, value) in [(2, length), (10, 54), (14, 40), (18, 8), (22, 4), (34, 96)] {
        bitmap[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    bitmap[26..30].copy_from_slice(&[1, 0, 24, 0]);
    for y in 1..3 {
        for x in 2..6 {
            let at = 54 + y * 24 + x * 3;
            bitmap[at..at + 3].copy_from_slice(&[color[2], color[1], color[0]]);
        }
    }
    let mut body = Vec::new();
    body.extend_from_slice(&8_i16.to_le_bytes());
    body.extend_from_slice(&(-4_i16).to_le_bytes());
    body.extend_from_slice(&[1, 1, 0, 0]);
    body.extend_from_slice(&length.to_le_bytes());
    body.extend_from_slice(&0_u32.to_le_bytes());
    body.extend_from_slice(&1.0_f32.to_le_bytes());
    body.extend_from_slice(&bitmap);
    tiara_core::ddb_device::Figure::Picture(
        tiara_core::ddb_picture::Picture::decode(&body, 0x105).unwrap(),
    )
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "test coordinates are inside the test image"
)]
fn visible_at(
    pixels: &tiny_skia::Pixmap,
    at: iced::Point,
    paper: crate::shared::theme::ThemeColor,
) -> bool {
    (-1..=1).any(|dx| {
        (-1..=1).any(|dy| {
            let (Ok(x), Ok(y)) = (
                u32::try_from(at.x.round() as i32 + dx),
                u32::try_from(at.y.round() as i32 + dy),
            ) else {
                return false;
            };
            pixels.pixel(x, y).is_some_and(|pixel| {
                pixel.red().abs_diff(paper.r) > 5
                    || pixel.green().abs_diff(paper.g) > 5
                    || pixel.blue().abs_diff(paper.b) > 5
            })
        })
    })
}

#[test]
fn picture_body_tracks_rotation_mirroring_camera_themes_and_display_scaling() -> Result<(), String>
{
    use super::{Point, Rotation};
    use crate::shared::theme::ThemeColor;
    let mut dark = CustomThemeFile::default();
    dark.canvas.paper = ThemeColor::rgb(20, 20, 20);
    dark.tokens.text = ThemeColor::rgb(235, 235, 235);
    let mut light = dark.clone();
    light.canvas.paper = ThemeColor::rgb(255, 255, 255);
    light.tokens.text = ThemeColor::rgb(20, 20, 20);
    for theme in [dark, light] {
        for (rotation, mirrored, dx, dy) in [
            (Rotation::None, false, 12.0, -2.0),
            (Rotation::None, true, -12.0, -2.0),
            (Rotation::Quarter, false, 2.0, 12.0),
            (Rotation::Quarter, true, 2.0, -12.0),
            (Rotation::Half, false, -12.0, 2.0),
            (Rotation::Half, true, 12.0, 2.0),
            (Rotation::ThreeQuarters, false, -2.0, -12.0),
            (Rotation::ThreeQuarters, true, -2.0, 12.0),
        ] {
            for zoom in ["50%", "100%", "200%"] {
                for (physical, dpi) in [(400, 1.0_f32), (600, 1.5), (800, 2.0)] {
                    let editor = SchematicEditor {
                        zoom,
                        view_origin: Point::new(4, -2),
                        view_offset: iced::Vector::new(20.0, -10.0),
                        ..SchematicEditor::default()
                    };
                    let item = super::symbol_drawing(
                        &[synthetic_picture([0; 3])],
                        rotation,
                        mirrored,
                        1.0,
                        theme.tokens.text.iced(),
                    )
                    .ok_or("picture geometry missing")?
                    .translated(iced::Vector::new(160.0, 160.0));
                    let scene = super::scene::Scene {
                        items: vec![item],
                        camera: editor.camera(),
                        grid: None,
                        interactive: true,
                    };
                    let mut host = WidgetTestHost::new(Size::new(400.0, 400.0));
                    let colors = theme.clone();
                    let pixels = host.raster(
                        iced::widget::container(iced::Element::new(scene))
                            .style(move |theme| {
                                super::chrome::canvas_style(colors.tokens, colors.canvas, theme)
                            })
                            .into(),
                        &theme.iced_theme(),
                        Size::new(physical, physical),
                        f64::from(dpi),
                    )?;
                    let at = editor
                        .transform()
                        .project(iced::Point::new(160.0 + dx, 160.0 + dy));
                    assert!(
                        visible_at(
                            &pixels,
                            iced::Point::new(at.x * dpi, at.y * dpi),
                            theme.canvas.paper
                        ),
                        "{rotation:?}, mirror {mirrored}, {zoom}, dpi {dpi}"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn picture_body_retains_color_and_keeps_the_source_key_transparent() -> Result<(), String> {
    let mut theme = CustomThemeFile::default();
    theme.canvas.paper = crate::shared::theme::ThemeColor::rgb(30, 30, 30);
    let editor = SchematicEditor::default();
    let item = super::symbol_drawing(
        &[synthetic_picture([0, 255, 0])],
        super::Rotation::None,
        false,
        1.0,
        iced::Color::from_rgb8(255, 0, 0),
    )
    .ok_or("picture geometry missing")?
    .translated(iced::Vector::new(160.0, 160.0));
    let scene = super::scene::Scene {
        items: vec![item],
        camera: editor.camera(),
        grid: None,
        interactive: true,
    };
    let colors = theme.clone();
    let mut host = WidgetTestHost::new(Size::new(400.0, 400.0));
    let pixels = host.raster(
        iced::widget::container(iced::Element::new(scene))
            .style(move |theme| super::chrome::canvas_style(colors.tokens, colors.canvas, theme))
            .into(),
        &theme.iced_theme(),
        Size::new(400, 400),
        1.0,
    )?;
    let ink = pixels.pixel(184, 170).ok_or("body pixel outside image")?;
    assert_eq!((ink.red(), ink.green(), ink.blue()), (0, 255, 0));
    let key = pixels.pixel(181, 168).ok_or("key pixel outside image")?;
    assert_eq!((key.red(), key.green(), key.blue()), (30, 30, 30));
    Ok(())
}

fn installed_editor() -> Option<SchematicEditor> {
    let installation = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)?;
    let mut editor = SchematicEditor {
        bar: tiara_core::component_registry::Registry::read(
            &tiara_core::component_registry::file_in(&installation),
        ),
        catalogue: tiara_core::device_catalogue::Catalogue::read_folder(
            &tiara_core::device_catalogue::folder_in(&installation),
        ),
        symbols: tiara_core::symbol_library::SymbolLibrary::at(Some(installation)),
        ..SchematicEditor::default()
    };
    editor.settings.grid = false;
    assert!(
        !editor
            .symbols
            .has_read(tiara_core::symbol_library::DEFAULT_LIBRARY)
    );
    Some(editor)
}

fn pick_palette(
    editor: &mut SchematicEditor,
    host: &mut WidgetTestHost,
    id: &'static str,
    theme: &CustomThemeFile,
) -> Result<(), String> {
    let at = host
        .bounds(editor.component_palette(theme.tokens), id)
        .ok_or("Resistor palette control missing")?
        .center();
    for event in [
        mouse::Event::CursorMoved { position: at },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        for message in host.event(
            editor.component_palette(theme.tokens),
            Event::Mouse(event),
            at,
        ) {
            assert!(
                matches!(message, Message::PickUpFromBar(_, _) | Message::PickUp("R")),
                "unexpected palette action {message:?}"
            );
            editor.update(message);
        }
    }
    Ok(())
}

fn assert_preview(
    editor: &mut SchematicEditor,
    host: &mut WidgetTestHost,
    theme: &CustomThemeFile,
) -> Result<(), String> {
    let at = iced::Point::new(252.0, 252.0);
    let messages = host.events(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &[Event::Mouse(mouse::Event::CursorMoved { position: at })],
        at,
    );
    for message in messages {
        editor.update(message);
    }
    assert!(editor.sheet().document().is_empty());
    let preview = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(800, 600),
        1.0,
    )?;
    assert!(
        body_ink(&preview, theme.canvas.paper) > 8,
        "first palette preview must draw its body before any placement"
    );
    Ok(())
}

#[test]
fn installed_resistor_palette_placement_renders_body_pixels_between_its_pins() -> Result<(), String>
{
    let Some(mut editor) = installed_editor() else {
        return Ok(());
    };
    let theme = CustomThemeFile::default();
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    pick_palette(&mut editor, &mut host, "id_component_resistor", &theme)?;
    assert!(matches!(editor.tool, super::Tool::PlaceFromBar(_, _)));
    assert_preview(&mut editor, &mut host, &theme)?;
    let at = iced::Point::new(252.0, 252.0);
    let messages = host.events(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &[
            Event::Mouse(mouse::Event::CursorMoved { position: at }),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        at,
    );
    for message in messages {
        editor.update(message);
    }
    editor.update(Message::CancelTool);
    assert_eq!(editor.sheet().document().parts().len(), 1);
    assert_eq!(editor.sheet().document().parts()[0].pins.len(), 2);
    let pixels = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(800, 600),
        1.0,
    )?;
    let count = body_ink(&pixels, theme.canvas.paper);
    assert!(
        count > 8,
        "placed resistor has no body pixels away from pins and labels: {count}"
    );
    Ok(())
}

#[test]
fn fallback_palette_prepares_the_native_preview_before_placement() -> Result<(), String> {
    let Some(mut editor) = installed_editor() else {
        return Ok(());
    };
    editor.bar = tiara_core::component_registry::Registry::default();
    let theme = CustomThemeFile::default();
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    pick_palette(&mut editor, &mut host, "fallback:R", &theme)?;
    assert_eq!(editor.tool, super::Tool::Place("R"));
    assert_preview(&mut editor, &mut host, &theme)
}

#[test]
fn catalogue_selection_handler_prepares_the_native_preview_before_placement() -> Result<(), String>
{
    let Some(mut editor) = installed_editor() else {
        return Ok(());
    };
    // Isolate the selection handler with one synthetic chooser entry. This
    // is separate from activation of the real catalogue's popup widget.
    editor.part_names = vec!["Resistor".into()];
    editor.update(Message::ComponentChosen("Resistor".into()));
    assert_eq!(editor.tool, super::Tool::PlacePart(0));
    let theme = CustomThemeFile::default();
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    assert_preview(&mut editor, &mut host, &theme)
}

#[test]
fn saved_pin_mismatch_keeps_the_stored_terminal_geometry_and_document_unchanged() {
    let Some(mut editor) = installed_editor() else {
        return;
    };
    editor.update(Message::PickUp("R"));
    let pins = vec![
        tiara_core::schematic_document::Pin::new("1", super::Point::new(0, 0)),
        tiara_core::schematic_document::Pin::new("2", super::Point::new(-7, 0)),
    ];
    editor
        .sheet_mut()
        .place_pinned("R", super::Point::new(30, 30), pins.clone());
    editor.update(Message::CancelTool);
    editor.sheet_mut().mark_saved();
    let theme = CustomThemeFile::default();
    let items = editor.draw_the_parts(Vec::new(), theme.tokens, 1.0);
    let mut centers = items
        .iter()
        .flat_map(|item| &item.primitives)
        .filter_map(|drawing| {
            if let super::primitive::Drawing::Path(path) = drawing
                && path.kind == tiara_core::schematic_document::ShapeKind::Ellipse
                && path.filled
            {
                Some(iced::Point::new(
                    f32::midpoint(path.from.x, path.to.x),
                    f32::midpoint(path.from.y, path.to.y),
                ))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    centers.sort_by(|left, right| left.x.total_cmp(&right.x));
    assert_eq!(
        centers,
        vec![
            iced::Point::new(184.0, 240.0),
            iced::Point::new(240.0, 240.0)
        ]
    );
    assert_eq!(editor.sheet().document().parts()[0].pins, pins);
    assert!(!editor.sheet().is_modified());
}

#[test]
fn legacy_resistor_body_matches_saved_pins_without_changing_connections() -> Result<(), String> {
    let Some(mut editor) = installed_editor() else {
        return Ok(());
    };
    editor.update(Message::PickUp("R"));
    let pins = vec![
        tiara_core::schematic_document::Pin::new("1", super::Point::new(0, 0)),
        tiara_core::schematic_document::Pin::new("2", super::Point::new(-5, 0)),
    ];
    editor
        .sheet_mut()
        .place_pinned("R", super::Point::new(30, 30), pins.clone());
    editor.update(Message::CancelTool);
    editor.sheet_mut().mark_saved();
    let theme = CustomThemeFile::default();
    let items = editor.draw_the_parts(Vec::new(), theme.tokens, 1.0);
    assert!(
        items
            .iter()
            .flat_map(|item| &item.primitives)
            .any(|drawing| {
                matches!(drawing, super::primitive::Drawing::NativeShape(path)
            if path.mode == tiara_core::ddb_graphics::ShapeMode::Rectangle
                && path.from == iced::Point::new(232.0, 236.0)
                && path.to == iced::Point::new(208.0, 244.0))
            }),
        "legacy resistor must draw the DDB9 rectangle towards its saved terminal"
    );
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let pixels = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(800, 600),
        1.0,
    )?;
    let body_pixels = (228..240)
        .flat_map(|x| (254..258).map(move |y| (x, y)))
        .filter(|&(x, y)| {
            pixels.pixel(x, y).is_some_and(|pixel| {
                pixel.red().abs_diff(theme.canvas.paper.r) > 5
                    || pixel.green().abs_diff(theme.canvas.paper.g) > 5
                    || pixel.blue().abs_diff(theme.canvas.paper.b) > 5
            })
        })
        .count();
    assert!(
        body_pixels > 8,
        "legacy resistor body missing: {body_pixels}"
    );
    assert_eq!(editor.sheet().document().parts()[0].pins, pins);
    assert!(!editor.sheet().is_modified());
    Ok(())
}

fn body_ink(pixels: &tiny_skia::Pixmap, paper: crate::shared::theme::ThemeColor) -> usize {
    // DDB9 base style: rectangle (8,-4)..(32,4), placed at (30,30).
    // Check its lower-right edge, beyond both terminal marks and label text.
    (274..286)
        .flat_map(|x| (254..258).map(move |y| (x, y)))
        .filter(|&(x, y)| {
            pixels.pixel(x, y).is_some_and(|p| {
                p.red().abs_diff(paper.r) > 5
                    || p.green().abs_diff(paper.g) > 5
                    || p.blue().abs_diff(paper.b) > 5
            })
        })
        .count()
}
