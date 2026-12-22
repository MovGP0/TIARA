//! SE-ZOOM-TRANSFORM-001: actual widget input and rendered document geometry.

use iced::{Event, Size, mouse};

use super::{Message, Point, SchematicEditor, WireKind};
use crate::shared::theme::CustomThemeFile;
use crate::widget_test_host::WidgetTestHost;

fn send(
    editor: &mut SchematicEditor,
    host: &mut WidgetTestHost,
    events: &[Event],
    cursor: iced::Point,
) {
    let theme = CustomThemeFile::default();
    let messages = host.events(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        events,
        cursor,
    );
    for message in messages {
        editor.update(message);
    }
}

fn click(editor: &mut SchematicEditor, host: &mut WidgetTestHost, at: iced::Point) {
    send(
        editor,
        host,
        &[
            Event::Mouse(mouse::Event::CursorMoved { position: at }),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        at,
    );
}

fn measure(editor: &mut SchematicEditor, host: &mut WidgetTestHost) {
    send(
        editor,
        host,
        &[Event::Window(iced::window::Event::RedrawRequested(
            iced::time::Instant::now(),
        ))],
        iced::Point::new(-1.0, -1.0),
    );
}

fn click_full(editor: &mut SchematicEditor, host: &mut WidgetTestHost, at: iced::Point) {
    let theme = CustomThemeFile::default();
    for event in [
        mouse::Event::CursorMoved { position: at },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        let messages = host.event(editor.view(&theme), Event::Mouse(event), at);
        for message in messages {
            if let Message::MenuCommand(name) = &message {
                assert!(
                    [
                        "ZoomIn",
                        "ZoomOut",
                        "ZoomNormal",
                        "ZoomAll",
                        "PageWidth",
                        "WholePage"
                    ]
                    .contains(name),
                    "test must not execute {name}"
                );
            }
            editor.update(message);
        }
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "test pixel coordinates are checked against image bounds"
)]
fn ink_near(pixels: &tiny_skia::Pixmap, at: iced::Point) -> bool {
    let paper = CustomThemeFile::default().canvas.paper;
    (-2..=2).any(|dx| {
        (-2..=2).any(|dy| {
            let (Ok(x), Ok(y)) = (
                u32::try_from(at.x.round() as i32 + dx),
                u32::try_from(at.y.round() as i32 + dy),
            ) else {
                return false;
            };
            pixels.pixel(x, y).is_some_and(|pixel| {
                pixel.red().abs_diff(paper.r) > 3
                    || pixel.green().abs_diff(paper.g) > 3
                    || pixel.blue().abs_diff(paper.b) > 3
            })
        })
    })
}

#[test]
fn viewport_menu_and_picker_controls_change_the_drawn_wire_geometry() -> Result<(), String> {
    let theme = CustomThemeFile::default();
    let mut editor = SchematicEditor::default();
    editor.settings.grid = false;
    editor
        .sheet_mut()
        .draw_wire(Point::new(40, 30), Point::new(60, 30), WireKind::Wire);
    let mut host = WidgetTestHost::new(Size::new(1000.0, 700.0));
    let root = super::menu::root_for('v', editor.state()).ok_or("View root not found")?;
    let parent = super::command_state::children_of(super::menu::roots(editor.state())[root])
        .iter()
        .find(|entry| entry.children.iter().any(|child| child.name == "ZoomIn"))
        .ok_or("Zoom submenu not found")?
        .name;
    let root_at = iced::Point::new(super::menu::root_offset(root, editor.state()) + 12.0, 15.0);
    click_full(&mut editor, &mut host, root_at);
    let bounds = host
        .bounds(editor.view(&theme), parent)
        .ok_or("Zoom submenu has no live widget bounds")?;
    click_full(&mut editor, &mut host, bounds.center());
    let bounds = host
        .bounds(editor.view(&theme), "ZoomIn")
        .ok_or("Zoom In has no live widget bounds")?;
    click_full(&mut editor, &mut host, bounds.center());
    assert_eq!(editor.zoom, "150%");
    assert!(!editor.menu_is_open());
    let midpoint = iced::Point::new(400.0, 241.0);
    let pixels = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(1000, 700),
        1.0,
    )?;
    assert!(ink_near(&pixels, editor.transform().project(midpoint)));

    let bounds = host
        .bounds(editor.view(&theme), "ZoomFactor")
        .ok_or("Zoom picker has no live widget bounds")?;
    click_full(&mut editor, &mut host, bounds.center());
    let row = super::zoom::choices()
        .iter()
        .position(|choice| *choice == "50%")
        .ok_or("50% missing")?;
    let row = f32::from(u16::try_from(row).map_err(|error| error.to_string())?);
    click_full(
        &mut editor,
        &mut host,
        iced::Point::new(
            bounds.center_x(),
            (row + 0.5).mul_add(25.6, bounds.y + bounds.height),
        ),
    );
    assert_eq!(editor.zoom, "50%");
    let pixels = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(1000, 700),
        1.0,
    )?;
    assert!(ink_near(&pixels, editor.transform().project(midpoint)));
    assert!((editor.transform().scale - 0.5).abs() < f32::EPSILON);
    Ok(())
}

#[test]
fn viewport_batched_pointer_events_place_at_the_rendered_grid_point() {
    let theme = CustomThemeFile::default();
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let at = iced::Point::new(60.0, 92.0);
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
    assert_eq!(editor.sheet().document().parts().len(), 1);
    assert_eq!(editor.sheet().document().parts()[0].at, Point::new(6, 10));
}

#[test]
fn viewport_draws_the_visible_middle_of_a_wire_whose_endpoint_is_outside() -> Result<(), String> {
    let theme = CustomThemeFile::default();
    let mut editor = SchematicEditor {
        view_origin: Point::new(5, 5),
        ..SchematicEditor::default()
    };
    editor.settings.grid = false;
    editor
        .sheet_mut()
        .draw_wire(Point::new(-10, 8), Point::new(100, 8), WireKind::Wire);
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let pixels = host.raster(
        editor.schematic_canvas(theme.tokens, theme.canvas),
        &theme.iced_theme(),
        Size::new(800, 600),
        1.0,
    )?;
    let paper = theme.canvas.paper;
    assert!(
        (32..44).any(|y| pixels
            .pixel(200, y)
            .is_some_and(|pixel| pixel.red().abs_diff(paper.r) > 3
                || pixel.green().abs_diff(paper.g) > 3
                || pixel.blue().abs_diff(paper.b) > 3)),
        "the crossing wire must remain visible inside the viewport"
    );
    Ok(())
}

#[test]
fn viewport_drag_in_one_input_batch_uses_the_position_at_each_button_event() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnWire"));
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let from = iced::Point::new(60.0, 92.0);
    let to = iced::Point::new(172.0, 92.0);
    send(
        &mut editor,
        &mut host,
        &[
            Event::Mouse(mouse::Event::CursorMoved { position: from }),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::CursorMoved { position: to }),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        to,
    );
    assert_eq!(editor.sheet().document().wires().len(), 1);
    assert_eq!(editor.sheet().document().wires()[0].from, Point::new(6, 10));
    assert_eq!(editor.sheet().document().wires()[0].to, Point::new(20, 10));
}

#[test]
fn viewport_wheel_zoom_keeps_the_world_point_under_the_cursor_fixed() {
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    measure(&mut editor, &mut host);
    let anchor = iced::Point::new(252.0, 188.0);
    let before = editor.transform().inverse(anchor);
    send(
        &mut editor,
        &mut host,
        &[Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 },
        })],
        anchor,
    );
    assert_eq!(editor.zoom, "150%");
    let after = editor.transform().inverse(anchor);
    assert!((before.x - after.x).abs() < 1e-4 && (before.y - after.y).abs() < 1e-4);
    editor.update(Message::PickUp("R"));
    click(&mut editor, &mut host, anchor);
    assert_eq!(editor.sheet().document().parts()[0].at, Point::new(30, 22));
}

#[test]
fn viewport_fits_the_actual_document_bounds_again_after_resize() {
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(130, 80));
    editor
        .sheet_mut()
        .draw_wire(Point::new(-20, -10), Point::new(150, 80), WireKind::Wire);
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    measure(&mut editor, &mut host);
    editor.update(Message::MenuCommand("ZoomAll"));
    for size in [Size::new(800.0, 600.0), Size::new(420.0, 800.0)] {
        host.resize(size);
        measure(&mut editor, &mut host);
        let bounds = editor.viewport_contents;
        let transform = editor.transform();
        let from = transform.project(bounds.position());
        let to = transform.project(iced::Point::new(
            bounds.x + bounds.width,
            bounds.y + bounds.height,
        ));
        assert!(from.x >= 11.99 && from.y >= 11.99);
        assert!(to.x <= size.width - 11.99 && to.y <= size.height - 11.99);
        assert!((transform.scale - 1.0).abs() > 1e-4);
    }
}

#[test]
fn viewport_zoom_window_drag_fits_both_dimensions_and_finishes_the_tool() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::MenuCommand("mnZoomWindow"));
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let from = iced::Point::new(60.0, 60.0);
    let to = iced::Point::new(780.0, 108.0);
    send(
        &mut editor,
        &mut host,
        &[
            Event::Mouse(mouse::Event::CursorMoved { position: from }),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::CursorMoved { position: to }),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        to,
    );
    assert_eq!(editor.tool, super::Tool::Select);
    let transform = editor.transform();
    for at in [iced::Point::new(48.0, 48.0), iced::Point::new(768.0, 96.0)] {
        let screen = transform.project(at);
        assert!(screen.x >= 11.99 && screen.x <= 788.01 && screen.y >= 11.99 && screen.y <= 588.01);
    }
    assert!((transform.scale - 776.0 / 720.0).abs() < 1e-6);
}

#[test]
fn viewport_page_fits_use_the_selected_paper_and_orientation() {
    use tiara_core::page_setup::{Orientation, Paper, UNITS_PER_MM};
    let mut editor = SchematicEditor::default();
    editor.settings.page.paper = Paper::A3;
    editor.settings.page.orientation = Orientation::Landscape;
    let mut host = WidgetTestHost::new(Size::new(1200.0, 400.0));
    measure(&mut editor, &mut host);
    editor.update(Message::MenuCommand("PageWidth"));
    let across = 1176.0 / (420.0 * UNITS_PER_MM);
    assert!((editor.transform().scale - across).abs() < 1e-6);
    editor.update(Message::MenuCommand("WholePage"));
    let down = 376.0 / (297.0 * UNITS_PER_MM);
    assert!((editor.transform().scale - down).abs() < 1e-6);
}

#[test]
fn viewport_pan_moves_the_camera_and_preserves_placement_coordinates() {
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let from = iced::Point::new(100.0, 100.0);
    let to = iced::Point::new(160.0, 140.0);
    send(
        &mut editor,
        &mut host,
        &[
            Event::Mouse(mouse::Event::CursorMoved { position: from }),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)),
            Event::Mouse(mouse::Event::CursorMoved { position: to }),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Middle)),
        ],
        to,
    );
    editor.update(Message::PickUp("R"));
    click(&mut editor, &mut host, iced::Point::new(120.0, 132.0));
    assert_eq!(editor.sheet().document().parts()[0].at, Point::new(6, 10));
    assert!(editor.sheet().document().wires().is_empty());
}

#[test]
fn viewport_touch_uses_event_coordinates_and_lost_touch_cancels_the_tool() {
    let mut editor = SchematicEditor::default();
    editor.update(Message::PickUp("R"));
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let position = iced::Point::new(60.0, 92.0);
    let id = iced::touch::Finger(9);
    send(
        &mut editor,
        &mut host,
        &[
            Event::Touch(iced::touch::Event::FingerPressed { id, position }),
            Event::Touch(iced::touch::Event::FingerLifted { id, position }),
        ],
        iced::Point::new(-1.0, -1.0),
    );
    assert_eq!(editor.sheet().document().parts()[0].at, Point::new(6, 10));
    editor.update(Message::MenuCommand("mnWire"));
    send(
        &mut editor,
        &mut host,
        &[
            Event::Touch(iced::touch::Event::FingerPressed { id, position }),
            Event::Touch(iced::touch::Event::FingerLost { id, position }),
        ],
        iced::Point::new(-1.0, -1.0),
    );
    assert_eq!(editor.tool, super::Tool::Select);
    assert!(editor.sheet().document().wires().is_empty());
}

#[test]
fn viewport_wires_remain_visible_at_low_zoom_and_fractional_display_scales() -> Result<(), String> {
    let theme = CustomThemeFile::default();
    for zoom in ["10%", "50%", "100%", "200%"] {
        for dpi in [1.0_f32, 1.5, 2.0] {
            let mut editor = SchematicEditor::default();
            editor.settings.grid = false;
            editor.zoom = zoom;
            editor
                .sheet_mut()
                .draw_wire(Point::new(6, 10), Point::new(20, 10), WireKind::Wire);
            let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
            let pixels = host.raster(
                editor.schematic_canvas(theme.tokens, theme.canvas),
                &theme.iced_theme(),
                Size::new(1600, 1200),
                f64::from(dpi),
            )?;
            let at = editor.transform().project(iced::Point::new(104.0, 80.0));
            assert!(
                ink_near(&pixels, iced::Point::new(at.x * dpi, at.y * dpi)),
                "{zoom}, dpi {dpi}"
            );
        }
    }
    Ok(())
}

#[test]
fn viewport_offset_parent_keeps_drawing_and_hit_tests_aligned() -> Result<(), String> {
    let theme = CustomThemeFile::default();
    let mut editor = SchematicEditor::default();
    editor.settings.grid = false;
    editor.zoom = "200%";
    editor
        .sheet_mut()
        .draw_wire(Point::new(6, 10), Point::new(12, 10), WireKind::Wire);
    editor
        .sheet_mut()
        .draw_wire(Point::new(40, 30), Point::new(44, 30), WireKind::Wire);
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let pixels = host.raster(
        iced::widget::container(editor.schematic_canvas(theme.tokens, theme.canvas))
            .padding([28, 37])
            .into(),
        &theme.iced_theme(),
        Size::new(800, 600),
        1.0,
    )?;
    assert!(ink_near(&pixels, iced::Point::new(193.0, 200.0)));
    assert!(ink_near(&pixels, iced::Point::new(737.0, 520.0)));
    let at = iced::Point::new(193.0, 200.0);
    let messages = host.events(
        iced::widget::container(editor.schematic_canvas(theme.tokens, theme.canvas))
            .padding([28, 37])
            .into(),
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
    assert!(
        editor
            .sheet()
            .document()
            .is_selected(editor.sheet().document().wires()[0].id)
    );
    Ok(())
}

#[test]
fn viewport_rotated_mirrored_symbol_pins_follow_the_same_camera() -> Result<(), String> {
    use tiara_core::ddb_device::{Facing, Figure, Place};
    let theme = CustomThemeFile::default();
    let editor = SchematicEditor {
        zoom: "200%",
        ..SchematicEditor::default()
    };
    let figures = [
        Figure::Line {
            from: Place { x: -8, y: -8 },
            to: Place { x: 8, y: -8 },
        },
        Figure::Pin {
            name: "1".into(),
            at: Place { x: -16, y: 0 },
            facing: Facing::default(),
        },
    ];
    let drawing = super::symbol_drawing(
        &figures,
        super::Rotation::Quarter,
        true,
        1.0,
        theme.tokens.text.iced(),
    )
    .ok_or("symbol has no geometry")?;
    let item = drawing.translated(iced::Vector::new(80.0, 80.0));
    let scene = super::scene::Scene {
        items: vec![item],
        camera: editor.camera(),
        grid: None,
        interactive: true,
    };
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    let pixels = host.raster(
        iced::widget::container(iced::Element::new(scene))
            .style(|theme| {
                super::chrome::canvas_style(
                    CustomThemeFile::default().tokens,
                    CustomThemeFile::default().canvas,
                    theme,
                )
            })
            .into(),
        &theme.iced_theme(),
        Size::new(1600, 1200),
        2.0,
    )?;
    // Mirror (-16,0) to (16,0), then turn a quarter to (0,16).
    assert!(
        ink_near(&pixels, iced::Point::new(344.0, 408.0)),
        "ink bounds {:?}",
        ink_bounds(&pixels)
    );
    // The body turns to the vertical line at world x=88, y=72..88.
    assert!(ink_near(&pixels, iced::Point::new(376.0, 344.0)));
    Ok(())
}

fn ink_bounds(pixels: &tiny_skia::Pixmap) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    let paper = CustomThemeFile::default().canvas.paper;
    for y in 30..pixels.height() - 30 {
        for x in 30..pixels.width() - 30 {
            if pixels.pixel(x, y).is_some_and(|p| {
                p.red().abs_diff(paper.r) > 3
                    || p.green().abs_diff(paper.g) > 3
                    || p.blue().abs_diff(paper.b) > 3
            }) {
                found = Some(found.map_or((x, y, x, y), |b| {
                    (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))
                }));
            }
        }
    }
    found
}

#[test]
fn viewport_wheel_stops_at_limits_and_ignores_outside_input() {
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    for (start, direction) in [("500%", 1.0), ("10%", -1.0)] {
        editor.zoom = start;
        let position = iced::Point::new(100.0, 100.0);
        send(
            &mut editor,
            &mut host,
            &[
                Event::Mouse(mouse::Event::CursorMoved { position }),
                Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Lines {
                        x: 0.0,
                        y: direction,
                    },
                }),
            ],
            position,
        );
        assert_eq!(editor.zoom, start);
    }
    let position = iced::Point::new(900.0, 100.0);
    send(
        &mut editor,
        &mut host,
        &[
            Event::Mouse(mouse::Event::CursorMoved { position }),
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 },
            }),
        ],
        position,
    );
    assert_eq!(editor.zoom, "10%");
}

#[test]
fn viewport_placement_uses_the_inverse_at_every_percentage_extreme() {
    for (zoom, position) in [
        ("10%", iced::Point::new(16.8, 20.0)),
        ("50%", iced::Point::new(36.0, 52.0)),
        ("100%", iced::Point::new(60.0, 92.0)),
        ("200%", iced::Point::new(108.0, 172.0)),
        ("500%", iced::Point::new(252.0, 412.0)),
    ] {
        let mut editor = SchematicEditor {
            zoom,
            ..SchematicEditor::default()
        };
        editor.update(Message::PickUp("R"));
        let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
        click(&mut editor, &mut host, position);
        assert_eq!(
            editor.sheet().document().parts()[0].at,
            Point::new(6, 10),
            "{zoom}"
        );
    }
}

#[test]
fn viewport_zoom_window_accepts_two_clicks_and_cancellation() {
    let mut editor = SchematicEditor::default();
    let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
    editor.update(Message::MenuCommand("mnZoomWindow"));
    click(&mut editor, &mut host, iced::Point::new(60.0, 60.0));
    assert_eq!(editor.started_at, Some(Point::new(6, 6)));
    editor.update(Message::CancelTool);
    assert!(editor.started_at.is_none());
    assert_eq!(editor.zoom, "100%");
    editor.update(Message::MenuCommand("mnZoomWindow"));
    click(&mut editor, &mut host, iced::Point::new(60.0, 60.0));
    click(&mut editor, &mut host, iced::Point::new(780.0, 108.0));
    assert_eq!(editor.tool, super::Tool::Select);
    assert!((editor.transform().scale - 776.0 / 720.0).abs() < 1e-6);
    assert!(!editor.sheet().is_modified());
}

#[test]
fn viewport_basic_shape_paths_share_the_camera_and_display_scale() -> Result<(), String> {
    use tiara_core::schematic_document::ShapeKind;
    let theme = CustomThemeFile::default();
    for kind in [
        ShapeKind::Line,
        ShapeKind::Rectangle,
        ShapeKind::Ellipse,
        ShapeKind::ArrowLinear,
    ] {
        let editor = SchematicEditor {
            zoom: "200%",
            ..SchematicEditor::default()
        };
        let item = super::shape_drawing(
            kind,
            Point::new(10, 10),
            Point::new(20, 20),
            theme.tokens.text.iced(),
        );
        let scene = super::scene::Scene {
            items: vec![item],
            camera: editor.camera(),
            grid: None,
            interactive: true,
        };
        let mut host = WidgetTestHost::new(Size::new(800.0, 600.0));
        let pixels = host.raster(
            iced::widget::container(iced::Element::new(scene))
                .style(|theme| {
                    super::chrome::canvas_style(
                        CustomThemeFile::default().tokens,
                        CustomThemeFile::default().canvas,
                        theme,
                    )
                })
                .into(),
            &theme.iced_theme(),
            Size::new(1600, 1200),
            2.0,
        )?;
        let expected = match kind {
            ShapeKind::Line | ShapeKind::ArrowLinear => iced::Point::new(504.0, 504.0),
            ShapeKind::Rectangle => iced::Point::new(504.0, 344.0),
            _ => iced::Point::new(664.0, 504.0),
        };
        assert!(ink_near(&pixels, expected), "{kind:?}");
    }
    Ok(())
}
