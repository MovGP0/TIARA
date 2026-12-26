//! Record the displayed SVG geometry as native enhanced metafile paths.

use std::ptr::{null, null_mut};
use std::sync::{Arc, OnceLock};

use usvg::tiny_skia_path::{Path, PathSegment, Point, Transform};
use usvg::{ClipPath, FillRule, Group, Node, Paint, PaintOrder};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    ALTERNATE, BeginPath, CloseEnhMetaFile, CloseFigure, CreateCompatibleDC, CreateEnhMetaFileW,
    CreateSolidBrush, DeleteDC, DeleteEnhMetaFile, DeleteObject, EndPath, FillPath,
    GetEnhMetaFileBits, HDC, HENHMETAFILE, IntersectClipRect, LineTo, MM_ANISOTROPIC, MoveToEx,
    PolyBezierTo, RGN_AND, RestoreDC, SaveDC, SelectClipPath, SelectObject, SetEnhMetaFileBits,
    SetMapMode, SetPolyFillMode, SetViewportExtEx, SetWindowExtEx, WINDING,
};

use super::last_error;

mod bitmap;
#[cfg(feature = "desktop")]
pub(super) use bitmap::Bitmap;

const LOGICAL_UNITS: f32 = 64.0;
const RECORD_ERROR: &str = "Windows could not record the diagram's vector artwork.";
static SYSTEM_FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();

pub(super) struct Metafile(HENHMETAFILE);

impl Metafile {
    fn css_bytes(&self) -> Result<Vec<u8>, String> {
        // SAFETY: This guard owns the live recording throughout the copy.
        let mut data = unsafe { bytes(self.handle())? };
        tiara_format_emf::set_css_reference(&mut data).map_err(|why| why.to_string())?;
        Ok(data)
    }

    pub(super) const fn handle(&self) -> HENHMETAFILE {
        self.0
    }

    #[cfg(feature = "desktop")]
    pub(super) const fn transfer(self) {
        // The system owns the handle after a successful SetClipboardData.
        std::mem::forget(self);
    }
}

impl Drop for Metafile {
    fn drop(&mut self) {
        // SAFETY: This adapter owns the handle until it transfers it.
        unsafe { DeleteEnhMetaFile(self.0) };
    }
}

/// The caller must keep `handle` live while Windows copies its bytes.
pub(super) unsafe fn bytes(handle: HENHMETAFILE) -> Result<Vec<u8>, String> {
    const MAX_BYTES: u32 = 64 * 1024 * 1024;
    // SAFETY: The caller keeps the metafile alive for both calls. The first
    // call queries the size and the second writes to that many writable bytes.
    unsafe {
        let size = GetEnhMetaFileBits(handle, 0, null_mut());
        if size == 0 {
            return Err(last_error("Windows could not read the metafile"));
        }
        if size > MAX_BYTES {
            return Err("The clipboard metafile is too large.".into());
        }
        let mut bytes = vec![0; usize::try_from(size).map_err(|error| error.to_string())?];
        if GetEnhMetaFileBits(handle, size, bytes.as_mut_ptr()) != size {
            return Err(last_error("Windows could not read the complete metafile"));
        }
        Ok(bytes)
    }
}

struct Reference(HDC);
impl Reference {
    fn new(error: &str) -> Result<Self, String> {
        // SAFETY: Null requests a memory DC compatible with the current screen.
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return Err(last_error(error));
        }
        Ok(Self(dc))
    }
}

impl Drop for Reference {
    fn drop(&mut self) {
        // SAFETY: This is an owned memory DC.
        unsafe { DeleteDC(self.0) };
    }
}

struct Recording(HDC);
impl Recording {
    fn new(reference: &Reference, frame: &RECT, error: &str) -> Result<Self, String> {
        // SAFETY: The reference is live and a null filename requests a memory EMF.
        let dc = unsafe { CreateEnhMetaFileW(reference.0, null(), frame, null()) };
        if dc.is_null() {
            return Err(last_error(error));
        }
        Ok(Self(dc))
    }

    fn finish(mut self, error: &str) -> Result<Metafile, String> {
        // SAFETY: Close transfers the live recording DC to an enhanced metafile.
        // Clearing its handle prevents the guard from attempting a second close.
        let handle = unsafe { CloseEnhMetaFile(self.0) };
        self.0 = null_mut();
        if handle.is_null() {
            return Err(last_error(error));
        }
        Ok(Metafile(handle))
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Only a still-open recording DC is closed here.
            let handle = unsafe { CloseEnhMetaFile(self.0) };
            if !handle.is_null() {
                drop(Metafile(handle));
            }
        }
    }
}

pub(super) fn record(svg: &str, bitmap_width: u32, bitmap_height: u32) -> Result<Metafile, String> {
    record_frame(svg, bitmap_width, bitmap_height, false)
}

#[cfg(feature = "desktop")]
pub(super) fn record_picture(svg: &str, width: u32, height: u32) -> Result<Metafile, String> {
    record_frame(svg, width, height, true)
}

fn record_frame(
    svg: &str,
    bitmap_width: u32,
    bitmap_height: u32,
    file: bool,
) -> Result<Metafile, String> {
    let tree = parse(svg)?;
    let size = tree.size();
    let [width, height] = [integer(size.width())?, integer(size.height())?];
    // Clipboard artwork has a double-resolution bitmap. Diagram files use
    // the displayed pixel rectangle for both the raster and the metafile.
    let matches = |scale| {
        u32::try_from(width * scale) == Ok(bitmap_width)
            && u32::try_from(height * scale) == Ok(bitmap_height)
    };
    if !(matches(2) || file && matches(1)) {
        return Err("The diagram artwork and bitmap dimensions differ.".into());
    }
    if tree.root().children().is_empty() {
        return Err("The diagram contains no vector artwork.".into());
    }

    // At 96 SVG pixels per inch, the frame is specified in 0.01 mm units.
    let frame = RECT {
        left: 0,
        top: 0,
        right: integer(size.width() * (2540.0 / 96.0))?,
        bottom: integer(size.height() * (2540.0 / 96.0))?,
    };
    let logical = logical_point(
        Point::from_xy(size.width(), size.height()),
        Transform::identity(),
    )?;

    let reference = Reference::new(RECORD_ERROR)?;
    let recording = Recording::new(&reference, &frame, RECORD_ERROR)?;
    let dc = recording.0;
    // SAFETY: The recording DC is still live. The viewport and logical bounds
    // use the 96-dpi reference written to the completed recording.
    if unsafe {
        SetMapMode(dc, MM_ANISOTROPIC) == 0
            || SetWindowExtEx(dc, logical.x, logical.y, null_mut()) == 0
            || SetViewportExtEx(dc, width, height, null_mut()) == 0
            || IntersectClipRect(dc, 0, 0, logical.x, logical.y) == 0
    } {
        return Err(RECORD_ERROR.into());
    }
    let frame = usvg::Rect::from_xywh(0.0, 0.0, size.width(), size.height()).ok_or(RECORD_ERROR)?;
    let white = usvg::tiny_skia_path::PathBuilder::from_rect(frame);
    draw_path(
        dc,
        &white,
        Transform::identity(),
        0x00ff_ffff,
        FillRule::NonZero,
    )?;
    draw_group(dc, tree.root(), Transform::identity(), 1.0)?;
    // GDI writes the current monitor resolution into the header even when
    // the recording viewport was specified independently of that monitor.
    let data = recording.finish(RECORD_ERROR)?.css_bytes()?;
    let len = u32::try_from(data.len()).map_err(|why| why.to_string())?;
    // SAFETY: Windows copies the live buffer. The guard owns the new handle.
    let handle = unsafe { SetEnhMetaFileBits(len, data.as_ptr()) };
    if handle.is_null() {
        return Err(last_error(RECORD_ERROR));
    }
    Ok(Metafile(handle))
}

fn parse(svg: &str) -> Result<usvg::Tree, String> {
    let fonts = SYSTEM_FONTS.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        db.set_sans_serif_family("Segoe UI");
        db.set_serif_family("Times New Roman");
        db.set_monospace_family("Consolas");
        Arc::new(db)
    });
    let mut options = usvg::Options {
        font_family: "Segoe UI".into(),
        fontdb: Arc::clone(fonts),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    if svg.contains("TIARA Symbol") {
        let bytes = &crate::symbol_font::cached()?.bytes;
        let ids = options
            .fontdb_mut()
            .load_font_source(usvg::fontdb::Source::Binary(Arc::new(bytes.clone())));
        let id = *ids
            .first()
            .ok_or("The installed Symbol font has no vector face.")?;
        let fallback = usvg::FontResolver::default_font_selector();
        options.font_resolver.select_font = Box::new(move |font, db| {
            if font.families().iter().any(
                |family| matches!(family, usvg::FontFamily::Named(name) if name == "TIARA Symbol"),
            ) {
                Some(id)
            } else {
                fallback(font, db)
            }
        });
    }
    usvg::Tree::from_str(svg, &options)
        .map_err(|error| format!("The diagram vector artwork could not be read: {error}"))
}

fn draw_group(dc: HDC, group: &Group, parent: Transform, opacity: f32) -> Result<(), String> {
    let transform = parent.pre_concat(group.transform());
    let opacity = opacity * group.opacity().get();
    if opacity == 0.0 {
        return Ok(());
    }
    if group.mask().is_some() || !group.filters().is_empty() {
        return Err("The diagram contains an unsupported vector effect.".into());
    }
    let saved = if group.clip_path().is_some() {
        // SAFETY: The recording DC is valid, and the saved state is restored below.
        let level = unsafe { SaveDC(dc) };
        if level == 0 {
            return Err(RECORD_ERROR.into());
        }
        Some(level)
    } else {
        None
    };
    let result = (|| {
        if let Some(clip) = group.clip_path() {
            apply_clip(dc, clip, transform)?;
        }
        for node in group.children() {
            match node {
                Node::Group(group) => draw_group(dc, group, transform, opacity)?,
                Node::Text(text) => draw_group(dc, text.flattened(), transform, opacity)?,
                Node::Path(path) if path.is_visible() => {
                    draw_svg_path(dc, path, transform, opacity)?;
                }
                Node::Path(_) => {}
                Node::Image(_) => {
                    return Err("The diagram contains a bitmap in its vector artwork.".into());
                }
            }
        }
        Ok(())
    })();
    if let Some(level) = saved {
        // SAFETY: The level belongs to this DC and was saved in this call.
        if unsafe { RestoreDC(dc, level) } == 0 {
            return Err(RECORD_ERROR.into());
        }
    }
    result
}

fn apply_clip(dc: HDC, clip: &ClipPath, transform: Transform) -> Result<(), String> {
    if let Some(parent) = clip.clip_path() {
        apply_clip(dc, parent, transform)?;
    }
    let transform = transform.pre_concat(clip.transform());
    // SAFETY: The valid recording DC has no open path when this clip is applied.
    if unsafe { SetPolyFillMode(dc, WINDING) == 0 || BeginPath(dc) == 0 } {
        return Err(RECORD_ERROR.into());
    }
    clip_paths(dc, clip.root(), transform)?;
    // SAFETY: The clip path was constructed in this recording DC.
    if unsafe { EndPath(dc) == 0 || SelectClipPath(dc, RGN_AND) == 0 } {
        return Err(RECORD_ERROR.into());
    }
    Ok(())
}

fn clip_paths(dc: HDC, group: &Group, parent: Transform) -> Result<(), String> {
    let transform = parent.pre_concat(group.transform());
    for node in group.children() {
        match node {
            Node::Group(group) => clip_paths(dc, group, transform)?,
            Node::Path(path) if path.is_visible() => append_path(dc, path.data(), transform)?,
            Node::Path(_) => {}
            _ => return Err("The diagram contains an unsupported vector clip.".into()),
        }
    }
    Ok(())
}

fn draw_svg_path(
    dc: HDC,
    path: &usvg::Path,
    transform: Transform,
    opacity: f32,
) -> Result<(), String> {
    let fill = || -> Result<(), String> {
        if let Some(fill) = path.fill() {
            let opacity = opacity * fill.opacity().get();
            if opacity > 0.0 {
                draw_path(
                    dc,
                    path.data(),
                    transform,
                    color(fill.paint(), opacity)?,
                    fill.rule(),
                )?;
            }
        }
        Ok(())
    };
    let stroke = || -> Result<(), String> {
        if let Some(stroke) = path.stroke() {
            let opacity = opacity * stroke.opacity().get();
            if opacity > 0.0 {
                let mut style = stroke.to_tiny_skia();
                let dashed = style
                    .dash
                    .take()
                    .and_then(|dash| path.data().dash(&dash, 2.0));
                if let Some(outline) = dashed
                    .as_ref()
                    .unwrap_or_else(|| path.data())
                    .stroke(&style, 2.0)
                {
                    draw_path(
                        dc,
                        &outline,
                        transform,
                        color(stroke.paint(), opacity)?,
                        FillRule::NonZero,
                    )?;
                }
            }
        }
        Ok(())
    };
    if path.paint_order() == PaintOrder::StrokeAndFill {
        stroke()?;
        fill()
    } else {
        fill()?;
        stroke()
    }
}

fn color(paint: &Paint, opacity: f32) -> Result<u32, String> {
    let Paint::Color(color) = paint else {
        return Err("The diagram contains an unsupported vector paint.".into());
    };
    let channel = |value: u8| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let blended = opacity.mul_add(f32::from(value) - 255.0, 255.0).round() as u8;
        blended
    };
    Ok(u32::from_le_bytes([
        channel(color.red),
        channel(color.green),
        channel(color.blue),
        0,
    ]))
}

fn draw_path(
    dc: HDC,
    path: &Path,
    transform: Transform,
    color: u32,
    fill_rule: FillRule,
) -> Result<(), String> {
    let mode = if fill_rule == FillRule::EvenOdd {
        ALTERNATE
    } else {
        WINDING
    };
    // Some EMF importers capture the brush when they encounter the first
    // path segment. Keep it selected from BeginPath through FillPath.
    // SAFETY: The recording DC is live. Restore its brush before destroying
    // our brush on every path, including malformed geometry.
    unsafe {
        let brush = CreateSolidBrush(color);
        if brush.is_null() {
            return Err(RECORD_ERROR.into());
        }
        let previous = SelectObject(dc, brush);
        if previous.is_null() {
            DeleteObject(brush);
            return Err(RECORD_ERROR.into());
        }
        let result = if SetPolyFillMode(dc, mode) == 0 || BeginPath(dc) == 0 {
            Err(RECORD_ERROR.into())
        } else {
            append_path(dc, path, transform).and_then(|()| {
                if EndPath(dc) == 0 || FillPath(dc) == 0 {
                    Err(RECORD_ERROR.into())
                } else {
                    Ok(())
                }
            })
        };
        SelectObject(dc, previous);
        DeleteObject(brush);
        result
    }
}

fn append_path(dc: HDC, path: &Path, transform: Transform) -> Result<(), String> {
    // tiny-skia can lower a quadratic to a cubic during segment iteration.
    let mut segments = path.segments();
    segments.set_auto_close(false);
    let mut current = Point::zero();
    for segment in segments {
        let draw = |position| logical_point(position, transform);
        // SAFETY: A path has been opened in this live DC. Every stack POINT
        // array passed to GDI remains valid for the duration of the call.
        let success = unsafe {
            match segment {
                PathSegment::MoveTo(next) => {
                    current = next;
                    let point = draw(next)?;
                    MoveToEx(dc, point.x, point.y, null_mut())
                }
                PathSegment::LineTo(next) => {
                    current = next;
                    let point = draw(next)?;
                    LineTo(dc, point.x, point.y)
                }
                PathSegment::QuadTo(control, next) => {
                    let towards = |from: Point| {
                        Point::from_xy(
                            (2.0_f32 / 3.0).mul_add(control.x - from.x, from.x),
                            (2.0_f32 / 3.0).mul_add(control.y - from.y, from.y),
                        )
                    };
                    let points = [draw(towards(current))?, draw(towards(next))?, draw(next)?];
                    current = next;
                    PolyBezierTo(dc, points.as_ptr(), 3)
                }
                PathSegment::CubicTo(first, second, next) => {
                    let points = [draw(first)?, draw(second)?, draw(next)?];
                    current = next;
                    PolyBezierTo(dc, points.as_ptr(), 3)
                }
                PathSegment::Close => CloseFigure(dc),
            }
        };
        if success == 0 {
            return Err(RECORD_ERROR.into());
        }
    }
    Ok(())
}

fn logical_point(mut point: Point, transform: Transform) -> Result<POINT, String> {
    transform.map_point(&mut point);
    Ok(POINT {
        x: integer(point.x * LOGICAL_UNITS)?,
        y: integer(point.y * LOGICAL_UNITS)?,
    })
}

fn integer(value: f32) -> Result<i32, String> {
    if !(-64_000_000.0..=64_000_000.0).contains(&value) {
        return Err("The diagram vector coordinates are out of range.".into());
    }
    #[allow(clippy::cast_possible_truncation)]
    let rounded = value.round() as i32;
    Ok(rounded)
}
