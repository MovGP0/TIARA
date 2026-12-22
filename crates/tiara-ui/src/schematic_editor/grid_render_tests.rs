use iced::Size;

use super::{Message, Point, SchematicEditor};
use crate::shared::theme::{CustomThemeFile, ThemeColor};
use crate::widget_test_host::WidgetTestHost;

fn has_grid(pixels: &tiny_skia::Pixmap, x: u32, y: u32, span: u32, paper: ThemeColor) -> bool {
    (x..x + span).any(|x| {
        (y..y + span).any(|y| {
            pixels.pixel(x, y).is_some_and(|pixel| {
                pixel.red().abs_diff(paper.r) > 2
                    || pixel.green().abs_diff(paper.g) > 2
                    || pixel.blue().abs_diff(paper.b) > 2
            })
        })
    })
}

#[test]
fn schematic_grid_reaches_the_right_and_bottom_of_the_real_sheet() -> Result<(), String> {
    let theme = CustomThemeFile::default();
    let editor = SchematicEditor::default();
    for (width, height) in [(640_u16, 480_u16), (1280, 900), (1920, 1080)] {
        let mut host = WidgetTestHost::new(Size::new(f32::from(width), f32::from(height)));
        let pixels = host.raster(
            editor.schematic_canvas(theme.tokens, theme.canvas),
            &theme.iced_theme(),
            Size::new(u32::from(width), u32::from(height)),
            1.0,
        )?;
        for (x, y) in [
            (u32::from(width) - 64, 64),
            (64, u32::from(height) - 64),
            (u32::from(width) - 64, u32::from(height) - 64),
        ] {
            assert!(
                has_grid(&pixels, x, y, 40, theme.canvas.paper),
                "the rendered grid must reach ({x},{y}) in {width}x{height}"
            );
        }
    }
    Ok(())
}

#[test]
fn schematic_grid_resizes_with_the_existing_widget_cache() -> Result<(), String> {
    let theme = CustomThemeFile::default();
    let editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(640.0, 480.0));
    let _ = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(640, 480),
        1.0,
    )?;
    host.resize(Size::new(1280.0, 900.0));
    let pixels = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(1280, 900),
        1.0,
    )?;
    assert!(has_grid(&pixels, 1216, 836, 40, theme.canvas.paper));
    Ok(())
}

#[test]
fn schematic_grid_covers_zoomed_scrolled_and_scaled_viewports_in_both_themes() -> Result<(), String>
{
    let dark = CustomThemeFile::default();
    let mut light = dark.clone();
    light.tokens.bg = ThemeColor::rgb(255, 255, 255);
    light.canvas.paper = ThemeColor::rgb(255, 255, 255);
    light.canvas.grid = ThemeColor::rgb(120, 120, 120);
    for theme in [dark, light] {
        let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
        for zoom in ["20%", "100%", "500%"] {
            let editor = SchematicEditor {
                zoom,
                view_origin: Point::new(-17, 23),
                ..SchematicEditor::default()
            };
            for (width, height, dpi, span) in [
                (800, 600, 1.0, 40),
                (1200, 900, 1.5, 60),
                (1600, 1200, 2.0, 80),
            ] {
                let pixels = host.raster(
                    editor.schematic_canvas(theme.tokens, theme.canvas),
                    &theme.iced_theme(),
                    Size::new(width, height),
                    dpi,
                )?;
                assert!(
                    has_grid(
                        &pixels,
                        width - 2 * span,
                        height - 2 * span,
                        span,
                        theme.canvas.paper
                    ),
                    "grid must cover the last visible region at {zoom}, DPI {dpi}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn schematic_grid_keeps_coarse_points_on_document_coordinates_after_scrolling() -> Result<(), String>
{
    let theme = CustomThemeFile::default();
    let mut editor = SchematicEditor {
        zoom: "20%",
        ..SchematicEditor::default()
    };
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let before = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(800, 600),
        1.0,
    )?;
    assert!(!has_grid(&before, 17, 15, 3, theme.canvas.paper));
    // At 20%, the visible subset is every fifth world point. After scrolling
    // to (1,2), global (5,5) is 4*1.6 and 3*1.6 pixels from the padded origin.
    editor.view_origin = Point::new(1, 2);
    let after = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(800, 600),
        1.0,
    )?;
    assert!(has_grid(&after, 17, 15, 3, theme.canvas.paper));
    Ok(())
}

#[test]
fn schematic_grid_command_hides_and_restores_the_rendered_points() -> Result<(), String> {
    let theme = CustomThemeFile::default();
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    for expected in [true, false, true] {
        if editor.settings.grid != expected {
            editor.update(Message::MenuCommand("mnGrid"));
        }
        let pixels = host.raster(
            editor.schematic_canvas(theme.tokens, theme.canvas),
            &theme.iced_theme(),
            Size::new(800, 600),
            1.0,
        )?;
        assert_eq!(
            has_grid(&pixels, 736, 536, 40, theme.canvas.paper),
            expected
        );
        assert!(!editor.sheet().is_modified());
    }
    Ok(())
}
