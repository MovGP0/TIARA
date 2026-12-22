//! Positioned glyphs use font metrics and the native upright-center rule.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use iced::advanced::graphics::text::Paragraph;
use iced::advanced::text::Paragraph as _;
use iced::widget::canvas::Text as CanvasText;
use iced::{Color, Font, Point, Rectangle, Size, Vector, alignment, font};
use tiara_core::ddb_graphics::Text;
use tiara_core::schematic_document::Rotation;

use super::drawing_surface::Surface;
use super::view_transform::ViewTransform;

type FontCache = BTreeMap<(String, bool, bool), Font>;

pub struct TextDrawing {
    pub at: Point,
    pub text: String,
    pub font: Font,
    pub size: f32,
    pub width: f32,
    pub height: f32,
    pub ascent: f32,
    pub color: Color,
    pub overbars: Vec<(f32, f32)>,
}

impl TextDrawing {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "validated native sizes and font metrics are f32 in Iced"
    )]
    pub fn new(
        text: &Text,
        rotation: Rotation,
        mirrored: bool,
        scale: f32,
    ) -> Result<Self, String> {
        let formatted = text.formatted().map_err(str::to_owned)?;
        let font = resolve_font(&text.font, text.bold, text.italic)?;
        let size = text.em_size() as f32;
        let paragraph = measure(&formatted.text, size, font);
        verify_glyphs(&paragraph, &text.font)?;
        let width = paragraph.min_width();
        let (ascent, descent) = paragraph
            .buffer()
            .lines
            .iter()
            .filter_map(|line| line.layout_opt().as_ref())
            .flatten()
            .fold((0.0_f32, 0.0_f32), |(ascent, descent), line| {
                (ascent.max(line.max_ascent), descent.max(line.max_descent))
            });
        let height = ascent + descent;
        let (x, y) = text
            .anchor(f64::from(width), f64::from(height), rotation, mirrored)
            .ok_or("Native text measurement is outside its coordinate range.")?;
        let mut overbars = Vec::new();
        for range in formatted.overbars {
            let start = formatted.text.chars().take(range.start).collect::<String>();
            let end = formatted.text.chars().take(range.end).collect::<String>();
            overbars.push((
                measure(&start, size, font).min_width() * scale,
                measure(&end, size, font).min_width() * scale,
            ));
        }
        Ok(Self {
            at: Point::new(x as f32 * scale, y as f32 * scale),
            text: formatted.text,
            font,
            size: size * scale,
            width: width * scale,
            height: height * scale,
            ascent: ascent * scale,
            color: Color::from_rgb8(text.color[0], text.color[1], text.color[2]),
            overbars,
        })
    }

    pub fn bounds(&self) -> Rectangle {
        Rectangle {
            x: self.at.x - 2.0,
            y: self.at.y - 2.0,
            width: self.width + 4.0,
            height: self.height + 4.0,
        }
    }

    pub fn paint(&self, frame: &mut impl Surface, bounds: Rectangle, transform: ViewTransform) {
        let at = transform.project(self.at) + Vector::new(bounds.x, bounds.y);
        let glyphs = CanvasText {
            content: self.text.clone(),
            position: at + Vector::new(0.0, (self.ascent - self.size) * transform.scale),
            color: self.color,
            font: self.font,
            size: iced::Pixels(self.size * transform.scale),
            line_height: iced::advanced::text::LineHeight::Absolute(iced::Pixels(
                self.height * transform.scale,
            )),
            ..CanvasText::default()
        };
        // Use the same outline baseline in both renderer backends. The
        // software frame's deferred text route uses a different top metric.
        glyphs.draw_with(|path, color| frame.fill(&path, color));
        for &(from, to) in &self.overbars {
            super::primitive::draw_segment(
                frame,
                at + Vector::new(from * transform.scale, 0.0),
                at + Vector::new(to * transform.scale, 0.0),
                1.0,
                self.color,
            );
        }
    }
}

pub(super) fn measure(content: &str, size: f32, font: Font) -> Paragraph {
    Paragraph::with_text(iced::advanced::Text {
        content,
        bounds: Size::INFINITY,
        size: iced::Pixels(size),
        line_height: iced::advanced::text::LineHeight::Relative(1.0),
        font,
        horizontal_alignment: alignment::Horizontal::Left,
        vertical_alignment: alignment::Vertical::Top,
        shaping: iced::advanced::text::Shaping::Basic,
        wrapping: iced::advanced::text::Wrapping::None,
    })
}

pub fn resolve_font(name: &str, bold: bool, italic: bool) -> Result<Font, String> {
    // Iced requires static family names. Intern each requested family once;
    // the pool owns these names for the lifetime of the global font system.
    use iced::advanced::graphics::text::cosmic_text::fontdb;
    static FONTS: OnceLock<Mutex<FontCache>> = OnceLock::new();
    let mut fonts = FONTS
        .get_or_init(|| Mutex::new(BTreeMap::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let key = (name.to_owned(), bold, italic);
    if let Some(font) = fonts.get(&key) {
        return Ok(*font);
    }
    let mut system = iced::advanced::graphics::text::font_system()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let database = system.raw().db();
    let canonical = database
        .faces()
        .flat_map(|face| &face.families)
        .find(|(family, _)| family.eq_ignore_ascii_case(name))
        .map(|(family, _)| family.clone())
        .ok_or_else(|| format!("Native text font {name} is not installed."))?;
    let id = database
        .query(&fontdb::Query {
            families: &[fontdb::Family::Name(&canonical)],
            weight: fontdb::Weight(if bold { 700 } else { 300 }),
            style: if italic {
                fontdb::Style::Italic
            } else {
                fontdb::Style::Normal
            },
            ..fontdb::Query::default()
        })
        .ok_or_else(|| format!("Native text font {name} cannot be selected."))?;
    let face = database
        .face(id)
        .ok_or("Native text font selection is unavailable.")?;
    let weight = match face.weight.0 {
        100 => font::Weight::Thin,
        200 => font::Weight::ExtraLight,
        300 => font::Weight::Light,
        400 => font::Weight::Normal,
        500 => font::Weight::Medium,
        600 => font::Weight::Semibold,
        700 => font::Weight::Bold,
        800 => font::Weight::ExtraBold,
        900 => font::Weight::Black,
        _ => {
            return Err(format!(
                "Native text font {name} has an unsupported weight."
            ));
        }
    };
    let style = match face.style {
        fontdb::Style::Normal => font::Style::Normal,
        fontdb::Style::Italic => font::Style::Italic,
        fontdb::Style::Oblique => font::Style::Oblique,
    };
    if italic && style == font::Style::Normal || bold && face.weight.0 < 600 {
        return Err(format!(
            "Native text font {name} needs an unavailable style."
        ));
    }
    drop(system);
    // Select the actual weight in this family. Cosmic Text 0.12 otherwise
    // changes family when the requested weight (often 300) is absent.
    let stable: &'static str = Box::leak(canonical.into_boxed_str());
    let font = Font {
        weight,
        style,
        ..Font::with_name(stable)
    };
    fonts.insert(key, font);
    drop(fonts);
    Ok(font)
}

fn verify_glyphs(paragraph: &Paragraph, family: &str) -> Result<(), String> {
    let mut system = iced::advanced::graphics::text::font_system()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for glyph in paragraph
        .buffer()
        .lines
        .iter()
        .filter_map(|line| line.layout_opt().as_ref())
        .flatten()
        .flat_map(|line| &line.glyphs)
    {
        let correct_family = system.raw().db().face(glyph.font_id).is_some_and(|face| {
            face.families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(family))
        });
        if glyph.glyph_id == 0 || !correct_family {
            return Err(format!(
                "Native text font {family} cannot render the requested glyphs."
            ));
        }
    }
    drop(system);
    Ok(())
}
