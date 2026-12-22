//! SE-PRINT-SYMBOLS-001. Owned vectors and bytes; no installation asset is saved.

use iced::{Color, Size};
use tiara_core::ddb_device::{Figure, Place};
use tiara_core::ddb_graphics::{Shape, ShapeMode, Text};
use tiara_core::schematic_document::{Part, Pin, Point, Rotation, Sheet};
use tiara_core::symbol_library::SymbolDrawing;

use crate::widget_test_host::WidgetTestHost;

fn native_part() -> Part {
    let mut sheet = Sheet::default();
    sheet.place_pinned_with_value(
        "R",
        Point::new(20, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(5, 0)),
        ],
        "1k",
    );
    sheet.document().parts()[0].clone()
}

fn text() -> Text {
    let mut body = vec![
        5, b'~', b'A', b'B', b'~', b'C', 0, 5, b'A', b'r', b'i', b'a', b'l', 0,
    ];
    body.extend(1_i16.to_le_bytes());
    body.extend((-15_i16).to_le_bytes());
    body.extend(0.75_f64.to_le_bytes());
    body.extend([1, 1]);
    body.extend(255_u32.to_le_bytes());
    Text::decode(&body).unwrap()
}

fn picture() -> Figure {
    let mut bmp = vec![255_u8; 54 + 96];
    bmp[..54].fill(0);
    bmp[..2].copy_from_slice(b"BM");
    for (at, value) in [(2, 150_u32), (10, 54), (14, 40), (18, 8), (22, 4), (34, 96)] {
        bmp[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    bmp[26..30].copy_from_slice(&[1, 0, 24, 0]);
    for y in 1..3 {
        for x in 2..6 {
            let at = 54 + y * 24 + x * 3;
            bmp[at..at + 3].copy_from_slice(&[0, 255, 0]);
        }
    }
    let mut body = Vec::new();
    body.extend(8_i16.to_le_bytes());
    body.extend((-4_i16).to_le_bytes());
    body.extend([1, 1, 0, 0]);
    body.extend(150_u32.to_le_bytes());
    body.extend(0_u32.to_le_bytes());
    body.extend(1.0_f32.to_le_bytes());
    body.extend(bmp);
    Figure::Picture(tiara_core::ddb_picture::Picture::decode(&body, 0x105).unwrap())
}

fn drawing(figures: Vec<Figure>) -> SymbolDrawing {
    SymbolDrawing {
        designator: "X".into(),
        figures,
        pins: native_part().pins,
    }
}

fn root(fragment: &str) -> xmltree::Element {
    xmltree::Element::parse(format!("<svg xmlns='http://www.w3.org/2000/svg' width='400' height='400' viewBox='0 0 400 400'>{fragment}</svg>").as_bytes()).unwrap()
}

fn elements<'a>(root: &'a xmltree::Element, attribute: &str) -> Vec<&'a xmltree::Element> {
    let mut result = Vec::new();
    if root.attributes.contains_key(attribute) {
        result.push(root);
    }
    for child in &root.children {
        if let xmltree::XMLNode::Element(child) = child {
            result.extend(elements(child, attribute));
        }
    }
    result
}

fn raster(fragment: &str, dpi: f64, physical: u32) -> Result<tiny_skia::Pixmap, String> {
    let source = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='400' height='400' viewBox='0 0 400 400'><rect width='400' height='400' fill='white'/>{fragment}</svg>"
    );
    let preview = super::print_preview::Preview::new(&source)?;
    let view: iced::Element<'_, ()> = iced::widget::canvas::Canvas::new(preview)
        .width(400)
        .height(400)
        .into();
    WidgetTestHost::new(Size::new(400.0, 400.0)).raster(
        view,
        &iced::Theme::Light,
        Size::new(physical, physical),
        dpi,
    )
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "owned sample coordinates fit inside the raster"
)]
fn rgb(image: &tiny_skia::Pixmap, x: f32, y: f32, scale: f32) -> [u8; 3] {
    let pixel = image
        .pixel((x * scale).floor() as u32, (y * scale).floor() as u32)
        .unwrap();
    [pixel.blue(), pixel.green(), pixel.red()]
}

#[test]
fn native_print_preserves_saved_pin_endpoints_picture_color_and_transparency_in_every_orientation()
-> Result<(), String> {
    let source = drawing(vec![
        Figure::Line {
            from: Place { x: 0, y: 0 },
            to: Place { x: 40, y: 0 },
        },
        picture(),
    ]);
    for rotation in Rotation::ALL {
        for mirrored in [false, true] {
            let mut part = native_part();
            part.rotation = rotation;
            part.mirrored = mirrored;
            let item = super::print_content::part_item(&part, Some(0x20a), Some(&source));
            let xml = root(&item.svg);
            assert_eq!(elements(&xml, "data-print-pin").len(), 2);
            for ((name, expected), pin) in part
                .pin_places()
                .into_iter()
                .zip(elements(&xml, "data-print-pin"))
            {
                assert_eq!(pin.attributes["data-print-pin"], name);
                assert!(
                    f64::from(expected.x)
                        .mul_add(-12.0, pin.attributes["cx"].parse::<f64>().unwrap())
                        .abs()
                        < 1e-6
                );
                assert!(
                    f64::from(expected.y)
                        .mul_add(-12.0, pin.attributes["cy"].parse::<f64>().unwrap())
                        .abs()
                        < 1e-6
                );
            }
            let orient = |x: f32, y: f32| {
                let x = if mirrored { -x } else { x };
                let (x, y) = match rotation {
                    Rotation::None => (x, y),
                    Rotation::Quarter => (-y, x),
                    Rotation::Half => (-x, -y),
                    Rotation::ThreeQuarters => (y, -x),
                };
                (240.0 + x, 240.0 + y)
            };
            for (dpi, factor, physical) in [(1.0, 1.0, 400), (1.5, 1.5, 600), (2.0, 2.0, 800)] {
                let pixels = raster(&item.svg, dpi, physical)?;
                // Native source pixel center (12,-2), at 1.5 print points/unit.
                let green = orient(18.0, -3.0);
                assert_eq!(rgb(&pixels, green.0, green.1, factor), [0, 255, 0]);
                let key = orient(13.0, -5.0);
                assert_eq!(rgb(&pixels, key.0, key.1, factor), [255; 3]);
                let endpoint = orient(60.0, 0.0);
                assert_eq!(rgb(&pixels, endpoint.0, endpoint.1, factor), [0; 3]);
            }
        }
    }
    Ok(())
}

#[test]
fn native_print_retains_open_arc_stroke_fill_and_cosmetic_pen_metadata() {
    let source = drawing(vec![Figure::Shape(Shape {
        mode: ShapeMode::QuarterArc,
        from: Place { x: 0, y: 0 },
        to: Place { x: 32, y: 24 },
        stroke: [40, 90, 140],
        fill: Some([10, 170, 30]),
        width: 0,
    })]);
    let item = super::print_content::part_item(&native_part(), Some(0x20a), Some(&source));
    let xml = root(&item.svg);
    let shapes = elements(&xml, "data-print-primitive");
    let shape = shapes
        .iter()
        .find(|shape| shape.attributes["data-print-primitive"] == "native-shape")
        .unwrap();
    let paths = shape
        .children
        .iter()
        .filter_map(|node| {
            if let xmltree::XMLNode::Element(path) = node {
                Some(path)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(paths.len(), 2);
    assert_eq!(paths[0].attributes["fill"], "rgb(10,170,30)");
    assert!(paths[0].attributes["d"].ends_with('Z'));
    assert_eq!(paths[1].attributes["stroke"], "rgb(40,90,140)");
    assert_eq!(paths[1].attributes["vector-effect"], "non-scaling-stroke");
    assert!(
        !paths[1].attributes["d"].ends_with('Z'),
        "radial edges must not be stroked"
    );
}

#[test]
fn preview_keeps_cosmetic_stroke_width_after_page_scale() -> Result<(), String> {
    let source = "<g transform='translate(20 50) scale(.5)'><path d='M0 0h100' fill='none' stroke='red' stroke-width='10' vector-effect='non-scaling-stroke'/></g>";
    for (dpi, factor, physical) in [(1.0, 1.0, 400), (1.5, 1.5, 600), (2.0, 2.0, 800)] {
        let image = raster(source, dpi, physical)?;
        assert_eq!(
            rgb(&image, 50.0, 46.0, factor),
            [255, 0, 0],
            "cosmetic stroke scaled at dpi {dpi}"
        );
        assert_eq!(rgb(&image, 50.0, 43.0, factor), [255; 3]);
    }
    Ok(())
}

#[test]
fn intrinsic_print_text_stays_upright_and_uses_the_same_glyph_outlines_for_all_orientations()
-> Result<(), String> {
    if super::native_text::resolve_font("Arial", true, true).is_err() {
        return Ok(());
    }
    let source = drawing(vec![Figure::Text(text())]);
    let mut reference = None;
    for rotation in Rotation::ALL {
        for mirrored in [false, true] {
            let mut part = native_part();
            part.rotation = rotation;
            part.mirrored = mirrored;
            let item = super::print_content::part_item(&part, Some(0x20a), Some(&source));
            let xml = root(&item.svg);
            assert_eq!(
                elements(&xml, "data-print-native-text")[0].attributes["data-print-native-text"],
                "ABC"
            );
            let pixels = raster(&item.svg, 2.0, 800)?;
            let mut points = Vec::new();
            for y in 0..pixels.height() {
                for x in 0..pixels.width() {
                    let p = pixels.pixel(x, y).unwrap();
                    if p.blue() > 200 && p.green() < 100 && p.red() < 100 {
                        points.push((x, y));
                    }
                }
            }
            assert!(points.len() > 50);
            let left = points.iter().map(|point| point.0).min().unwrap();
            let top = points.iter().map(|point| point.1).min().unwrap();
            let normalized = points
                .into_iter()
                .map(|(x, y)| (x - left, y - top))
                .collect::<Vec<_>>();
            if let Some(reference) = &reference {
                assert_eq!(
                    &normalized, reference,
                    "glyphs rotated or mirrored in {rotation:?}/{mirrored}"
                );
            } else {
                reference = Some(normalized);
            }
        }
    }
    Ok(())
}

#[test]
fn incompatible_pins_unknown_classes_and_unknown_primitives_are_named_and_never_replaced() {
    let mut part = native_part();
    part.pins[1].offset.x = 99;
    let source = drawing(vec![Figure::Unknown { kind: 999 }]);
    let mismatch = super::print_content::part_item(&part, Some(0x20a), Some(&source));
    assert!(mismatch.svg.contains("differs from saved pins"));
    assert!(mismatch.svg.contains("cx=\"1428\""));
    let unknown = super::print_content::part_item(&part, Some(0x220), None);
    assert!(unknown.svg.contains("Native class 0x0220"));
    assert!(!unknown.svg.contains("data-draft-kind"));
    let supported = super::print_content::part_item(&native_part(), Some(0x20a), Some(&source));
    assert!(
        supported
            .svg
            .contains("Native primitive 999 is unsupported")
    );
}

#[test]
fn preview_names_unsupported_features_and_invalid_geometry() {
    for (fragment, expected) in [
        ("<circle r='-1'/>", "circle radius"),
        ("<rect width='10' height='10' rx='2'/>", "Rounded"),
        ("<svg viewBox='0 0 10 10'/>", "Nested"),
        ("<path d='M0 0A2 2 0 0 0 4 4'/>", "path command"),
        ("<path d='M0 0L10 10' style='stroke:red'/>", "style"),
        ("<g opacity='.5'><circle r='2'/></g>", "group opacity"),
        (
            "<path d='M0 0L10 10' stroke='red' transform='matrix(1 0 .6 .8 0 0)'/>",
            "Nonuniform",
        ),
        ("<ellipse rx='-2' ry='3'/>", "ellipse radius"),
        ("<circle r='NaN'/>", "not finite"),
    ] {
        let svg = format!("<svg viewBox='0 0 100 100'>{fragment}</svg>");
        let error = super::print_preview::Preview::new(&svg).err().unwrap();
        assert!(error.contains(expected), "{fragment}: {error}");
    }
}

#[test]
fn actual_native_loader_prints_by_class_when_three_records_share_the_name_r() -> Result<(), String>
{
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let record = |tag: u16, version: u16, data: &[u8]| {
        let mut bytes = tag.to_le_bytes().to_vec();
        bytes.extend(version.to_le_bytes());
        bytes.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(data);
        bytes
    };
    let mut descriptor = Vec::new();
    for text in ["Circuit Description", "V1.10", "", "", "TINA", ""] {
        descriptor.push(u8::try_from(text.len() + 1).unwrap());
        descriptor.extend(text.as_bytes());
        descriptor.push(0);
    }
    descriptor.extend(0_u32.to_le_bytes());
    let mut source = b"OBSS\x1a\x01\0".to_vec();
    source.extend(0_u32.to_le_bytes());
    source.extend(record(2, 0, &descriptor));
    let mut body = vec![0; 13];
    body[9..13].copy_from_slice(&1_u32.to_le_bytes());
    body.extend([b'R', 0, 0, 0]);
    body.extend(b"owned opaque test tail");
    for class in [0x204, 0x20a, 0x220] {
        source.extend(record(class, 0x46, &body));
    }
    source.extend(record(0xff, 0, &[]));
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.temp")
        .join(format!("print-class-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let path = folder.join("owned.tsc");
    std::fs::write(&path, &source).map_err(|error| error.to_string())?;
    let mut editor = super::SchematicEditor::default();
    editor.read_the_library();
    editor.open_from(Some(&path));
    assert_eq!(editor.said(), None);
    let parts = editor.sheet().document().parts();
    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(|part| part.kind == "R"));
    let svg = editor.drawing();
    let xml = xmltree::Element::parse(svg.as_bytes()).unwrap();
    let printed = elements(&xml, "data-print-part");
    for (class, pins) in [("0x0204", 1), ("0x020A", 2), ("0x0220", 0)] {
        let part = printed
            .iter()
            .find(|part| part.attributes["data-source-class"] == class)
            .unwrap();
        assert_eq!(elements(part, "data-print-pin").len(), pins);
        assert!(elements(part, "data-draft-kind").is_empty());
        let bodies = elements(part, "data-print-primitive");
        assert_eq!(bodies.is_empty(), class == "0x0220");
    }
    assert!(svg.contains("Native class 0x0220: symbol unavailable"));
    assert!(!svg.contains("differs from saved pins"));
    assert!(!editor.sheet().is_modified());
    assert_eq!(std::fs::read(path).unwrap(), source);
    std::fs::remove_dir_all(folder).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn own_tsm_bodies_and_saved_pins_use_the_shared_geometry_in_every_orientation() {
    for kind in ["R", "C", "L", "D", "V", "I", "GND"] {
        let definition = tiara_core::draft_symbols::definition(kind).unwrap();
        let mut sheet = Sheet::default();
        let pins = definition
            .pins
            .iter()
            .map(|pin| Pin::new(&pin.name, Point::new(pin.x, pin.y)))
            .collect();
        sheet.place_pinned_with_value(kind, Point::new(-4, 7), pins, "owned<&\"value");
        for rotation in Rotation::ALL {
            for mirrored in [false, true] {
                let mut part = sheet.document().parts()[0].clone();
                part.rotation = rotation;
                part.mirrored = mirrored;
                let item = super::print_content::part_item(&part, None, None);
                let xml = root(&item.svg);
                assert_eq!(
                    elements(&xml, "data-draft-kind")[0].attributes["data-draft-kind"],
                    kind
                );
                let printed = elements(&xml, "data-print-pin");
                assert_eq!(printed.len(), part.pins.len());
                for ((name, expected), pin) in part.pin_places().into_iter().zip(printed) {
                    assert_eq!(pin.attributes["data-print-pin"], name);
                    assert!(
                        f64::from(expected.x)
                            .mul_add(-12.0, pin.attributes["cx"].parse::<f64>().unwrap())
                            .abs()
                            < 1e-6
                    );
                    assert!(
                        f64::from(expected.y)
                            .mul_add(-12.0, pin.attributes["cy"].parse::<f64>().unwrap())
                            .abs()
                            < 1e-6
                    );
                }
                assert!(!item.svg.contains("Symbol unavailable"));
                assert!(item.svg.contains("owned&lt;&amp;&quot;value"));
            }
        }
    }
}

#[test]
fn complete_print_body_and_long_label_fit_actual_preview_pixels_within_page_margins()
-> Result<(), String> {
    use tiara_core::page_setup::UNITS_PER_MM;
    use tiara_core::schematic_drawing::to_svg_with_content;
    let mut part = native_part();
    part.label = "W".repeat(256);
    let source = drawing(vec![Figure::Shape(Shape {
        mode: ShapeMode::Rectangle,
        from: Place {
            x: i16::MIN,
            y: -160,
        },
        to: Place {
            x: i16::MAX,
            y: 160,
        },
        stroke: [255, 0, 0],
        fill: Some([10, 170, 30]),
        width: 6,
    })]);
    let body = super::print_content::part_item(&part, Some(0x20a), Some(&source));
    let mut sheet = Sheet::default();
    sheet.place_pinned_with_value("R", part.at, part.pins.clone(), "1k");
    let page = tiara_core::page_setup::PageSetup::default();
    let (across, down) = page.size_in_units();
    let wide = 420.0 * across / down;
    let (left, top, width, height) = page.printable();
    let placement = tiara_core::schematic_drawing::place_items(std::slice::from_ref(&body), &page);
    assert!(placement.scale < 0.01);
    let content = std::collections::BTreeMap::from([(part.id, body)]);
    let svg = to_svg_with_content(sheet.document(), &page, &content);
    for (dpi, factor, physical) in [(1.0, 1.0, 500), (1.5, 1.5, 750), (2.0, 2.0, 1000)] {
        let preview = super::print_preview::Preview::new(&svg)?;
        let image: iced::Element<'_, ()> = iced::widget::canvas::Canvas::new(preview)
            .width(wide)
            .height(420)
            .into();
        let image = iced::widget::container(image)
            .width(iced::Length::Fill)
            .height(iced::Length::Fill)
            .style(|_| iced::widget::container::Style::default().background(Color::WHITE));
        let pixels = WidgetTestHost::new(Size::new(500.0, 500.0)).raster(
            image.into(),
            &iced::Theme::Light,
            Size::new(physical, physical),
            dpi,
        )?;
        let mut ink = Vec::new();
        for y in 0..pixels.height() {
            for x in 0..pixels.width() {
                let p = pixels.pixel(x, y).unwrap();
                if p.red() < 240 || p.green() < 240 || p.blue() < 240 {
                    ink.push((x, y));
                }
            }
        }
        assert!(ink.len() > 50);
        let scale = factor * wide / across;
        #[allow(
            clippy::cast_precision_loss,
            reason = "raster dimensions are at most1000 pixels"
        )]
        for (x, y) in ink {
            assert!(
                x as f32 + 1.0 >= left * UNITS_PER_MM * scale
                    && x as f32 <= ((left + width) * UNITS_PER_MM).mul_add(scale, 1.0)
            );
            assert!(
                y as f32 + 1.0 >= top * UNITS_PER_MM * scale
                    && y as f32 <= ((top + height) * UNITS_PER_MM).mul_add(scale, 1.0)
            );
        }
    }
    Ok(())
}

#[test]
fn installed_native_open_prepares_real_geometry_and_keeps_print_and_file_output_identical()
-> Result<(), String> {
    let Some(_) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let path = std::path::Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    let mut editor = super::SchematicEditor::default();
    editor.read_the_library();
    editor.open_from(Some(&path));
    assert_eq!(editor.said(), None);
    assert!(
        editor
            .symbols
            .has_read(tiara_core::symbol_library::DEFAULT_LIBRARY)
    );
    assert!(
        editor
            .sheet()
            .document()
            .parts()
            .iter()
            .all(|part| !part.pins.is_empty())
    );
    let before = serde_json::to_value(editor.sheet().document()).unwrap();
    let svg = editor.drawing();
    let xml = xmltree::Element::parse(svg.as_bytes()).unwrap();
    let parts = elements(&xml, "data-print-part");
    assert_eq!(parts.len(), editor.sheet().document().parts().len());
    assert!(!svg.contains("Symbol unavailable"));
    assert!(!svg.contains("differs from saved pins"));
    assert!(!svg.contains("Native class 0x"));
    let resistor = editor
        .sheet()
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "R")
        .unwrap();
    let resistor = parts
        .iter()
        .find(|element| element.attributes["data-print-part"] == resistor.id.number().to_string())
        .unwrap();
    assert_eq!(resistor.attributes["data-source-class"], "0x020A");
    assert!(elements(resistor, "data-draft-kind").is_empty());
    let pins = elements(resistor, "data-print-pin");
    assert_eq!(
        pins.iter()
            .map(|pin| (pin.attributes["cx"].as_str(), pin.attributes["cy"].as_str()))
            .collect::<Vec<_>>(),
        [("228", "228"), ("288", "228")]
    );
    assert!(svg.contains("data-print-native-text=\"+\""));
    assert_eq!(
        serde_json::to_value(editor.sheet().document()).unwrap(),
        before
    );
    assert!(!editor.sheet().is_modified());
    assert!(!editor.sheet().can_undo());
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.temp")
        .join(format!("print-contract-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let printed = folder.join("page.svg");
    editor
        .write_the_drawing(&printed)
        .map_err(|error| error.to_string())?;
    assert_eq!(std::fs::read_to_string(&printed).unwrap(), svg);
    let copy = folder.join("unchanged.tsc");
    let mut copied_sheet = editor.sheet().clone();
    tiara_core::schematic_file::write(&copy, &mut copied_sheet)
        .map_err(|error| error.to_string())?;
    assert_eq!(std::fs::read(&copy).unwrap(), std::fs::read(&path).unwrap());
    std::fs::remove_dir_all(folder).map_err(|error| error.to_string())?;
    Ok(())
}
