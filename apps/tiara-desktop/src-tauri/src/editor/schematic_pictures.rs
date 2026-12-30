use serde::Serialize;
use tiara_circuit::schematic_document::{Document, Picture};
use tiara_circuit::schematic_file::{
    EmbeddedPicture, NATIVE_UNITS_PER_GRID_SQUARE, PictureContent,
};

#[cfg(any(feature = "desktop", test))]
use super::Editor;
#[cfg(any(feature = "desktop", test))]
use super::Snapshot;
#[cfg(all(windows, any(feature = "desktop", test)))]
use super::result_archive::colorref;
use super::result_archive::display_color;
#[cfg(any(feature = "desktop", test))]
use tiara_circuit::schematic_file::{self, PictureProperties};

#[cfg(all(windows, any(feature = "desktop", test)))]
mod windows;

#[cfg(all(windows, any(feature = "desktop", test)))]
const PREVIEW_LIMIT: f64 = 2048.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Media {
    Gif,
    Metafile,
}

/// Geometry and appearance of one schematic picture, independent of its media bytes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PictureProjection {
    pub(super) id: u32,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
    inset: f64,
    border_width: f64,
    border: Option<String>,
    background: Option<String>,
    media: Option<Media>,
    #[serde(skip_serializing_if = "Option::is_none")]
    action_link: Option<String>,
}

#[cfg(any(feature = "desktop", test))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PicturePropertyInfo {
    properties: PictureProperties,
    can_scale: bool,
    help_available: bool,
    border_color: Option<String>,
    background_color: Option<String>,
}

pub(super) fn project(document: &Document) -> Vec<PictureProjection> {
    document.pictures().iter().map(project_picture).collect()
}

fn project_picture(picture: &Picture) -> PictureProjection {
    PictureProjection {
        action_link: picture_action_link(picture),
        ..project_at(picture.id.number(), picture.image(), picture.grid_anchor())
    }
}

pub(super) fn picture_action_link(picture: &Picture) -> Option<String> {
    picture
        .image()
        .properties()
        .map(|properties| properties.action_link)
        .filter(|target| !target.trim().is_empty())
}

pub(super) fn project_at(id: u32, image: &EmbeddedPicture, [x, y]: [f64; 2]) -> PictureProjection {
    let unit = f64::from(NATIVE_UNITS_PER_GRID_SQUARE);
    let geometry = image.content().and_then(|content| geometry(image, content));
    let [width, height] = geometry.map_or([4.0 * unit, 3.0 * unit], |item| item.1);
    let style = image.appearance();
    let border = style.and_then(|style| style.border).and_then(display_color);
    let border_width = style
        .filter(|_| border.is_some())
        .map_or(0.0, |style| f64::from(style.border_width.max(1)) / unit);
    let inset = if border.is_some() {
        border_width + 1.0 / unit
    } else {
        0.0
    };
    PictureProjection {
        id,
        action_link: None,
        x,
        y,
        width: 2.0_f64.mul_add(inset, width / unit),
        height: 2.0_f64.mul_add(inset, height / unit),
        inset,
        border_width,
        border,
        background: style
            .and_then(|style| style.background)
            .and_then(display_color),
        media: geometry.and_then(|(media, _)| match media {
            Media::Metafile if !cfg!(windows) => {
                #[cfg(feature = "desktop")]
                if let Some(PictureContent::EnhancedMetafile { bytes, .. }) = image.content()
                    && tiara_format_emf::bitmap_size(bytes).is_some()
                {
                    return Some(media);
                }
                None
            }
            _ => Some(media),
        }),
    }
}

fn geometry(image: &EmbeddedPicture, content: PictureContent<'_>) -> Option<(Media, [f64; 2])> {
    let scale = image.scale()?;
    let (media, pixels) = match content {
        PictureContent::Gif(bytes) => (
            Media::Gif,
            [
                f64::from(u16::from_le_bytes(bytes.get(6..8)?.try_into().ok()?)),
                f64::from(u16::from_le_bytes(bytes.get(8..10)?.try_into().ok()?)),
            ],
        ),
        PictureContent::EnhancedMetafile { bytes, extent } => (
            Media::Metafile,
            [
                emf_pixels(bytes, extent[0], 72, 80)?,
                emf_pixels(bytes, extent[1], 76, 84)?,
            ],
        ),
        PictureContent::LegacyMetafile { extent, .. } => (
            Media::Metafile,
            // The pre-0x13 load path converts the old units using the current
            // device. With the same reference device for playback, its resolution
            // cancels out of the width and height calculation.
            extent.map(|length| (f64::from(length) * 100.0 / 2540.0).round()),
        ),
    };
    let scaled = [
        (pixels[0] * scale[0]).round(),
        (pixels[1] * scale[1]).round(),
    ];
    scaled
        .into_iter()
        .all(|length| (1.0..=f64::from(i32::MAX)).contains(&length))
        .then_some((media, scaled))
}

fn emf_pixels(bytes: &[u8], extent: i32, pixels: usize, millimetres: usize) -> Option<f64> {
    let pixels = i32::from_le_bytes(bytes.get(pixels..pixels + 4)?.try_into().ok()?);
    let millimetres = i32::from_le_bytes(bytes.get(millimetres..millimetres + 4)?.try_into().ok()?);
    if pixels <= 0 || millimetres <= 0 {
        return None;
    }
    Some((f64::from(extent) * f64::from(pixels) / (100.0 * f64::from(millimetres))).round())
}

#[cfg(any(feature = "desktop", test))]
impl Editor {
    pub(crate) fn prepare_picture_preview(
        &self,
        owner: &str,
        id: u32,
    ) -> Result<EmbeddedPicture, String> {
        self.picture_on_sheet(owner, id)
            .map(|picture| picture.image().clone())
    }

    pub(crate) fn picture_properties(
        &self,
        owner: &str,
        id: u32,
    ) -> Result<PicturePropertyInfo, String> {
        let image = self.picture_on_sheet(owner, id)?.image();
        let properties = image
            .properties()
            .ok_or("This native picture format has no editable properties.")?;
        Ok(PicturePropertyInfo {
            border_color: properties.appearance.border.and_then(display_color),
            background_color: properties.appearance.background.and_then(display_color),
            properties,
            can_scale: image.can_scale(),
            help_available: true,
        })
    }

    pub(crate) fn apply_picture_properties(
        &mut self,
        owner: &str,
        id: u32,
        original: &PictureProperties,
        properties: &PictureProperties,
    ) -> Result<Snapshot, String> {
        let picture = self.picture_on_sheet(owner, id)?;
        let previous = picture
            .image()
            .properties()
            .ok_or("This native picture format has no editable properties.")?;
        if &previous != original {
            return Err("The picture properties changed. Open the dialog again.".into());
        }
        let mut candidate = self.sheet.clone();
        candidate
            .set_picture_properties(picture.id, properties)
            .map_err(|error| error.to_string())?;
        let changed = candidate
            .document()
            .pictures()
            .iter()
            .find(|image| image.id == picture.id)
            .ok_or("The picture is no longer on this sheet.")?
            .image();
        if changed
            .content()
            .and_then(|content| geometry(changed, content))
            .is_none()
        {
            return Err("The picture dimensions are out of range.".into());
        }
        if self.native_file {
            schematic_file::validate_write(&candidate).map_err(|error| error.to_string())?;
        }
        candidate.finish_group_edit(self.sheet.document(), false)?;
        self.sheet = candidate;
        Ok(self.snapshot())
    }

    fn picture_on_sheet(&self, owner: &str, id: u32) -> Result<&Picture, String> {
        if self.interactive_owner() != owner {
            return Err("The schematic picture view changed.".into());
        }
        self.sheet
            .document()
            .pictures()
            .iter()
            .find(|picture| picture.id.number() == id)
            .ok_or_else(|| "The schematic picture is no longer on this sheet.".into())
    }
}

#[cfg(any(feature = "desktop", test))]
pub fn preview(image: &EmbeddedPicture) -> Result<Vec<u8>, String> {
    let content = image
        .content()
        .ok_or("The stored picture encoding is unavailable.")?;
    if let PictureContent::Gif(bytes) = content {
        return Ok(bytes.to_vec());
    }
    #[cfg(windows)]
    {
        let (_, size) = geometry(image, content).ok_or("The picture extent is invalid.")?;
        let size = preview_size(size);
        let background = image
            .appearance()
            .and_then(|style| style.background)
            .and_then(colorref);
        windows::preview(content, size, background)
    }
    #[cfg(not(windows))]
    {
        #[cfg(feature = "desktop")]
        if let PictureContent::EnhancedMetafile { bytes, .. } = content {
            return bitmap_preview(bytes);
        }
        Err("Windows metafile previews are unavailable on this platform.".into())
    }
}

#[cfg(all(feature = "desktop", any(not(windows), test)))]
pub fn bitmap_preview(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use tiara_format_ports::{Export, Import};
    let raster = tiara_format_emf::Bitmap
        .import(bytes)
        .map_err(|why| why.to_string())?;
    let mut png = Vec::new();
    tiara_format_png::Png
        .export(&raster, &mut png)
        .map_err(|why| why.to_string())?;
    Ok(png)
}

#[cfg(all(windows, any(feature = "desktop", test)))]
fn preview_size([width, height]: [f64; 2]) -> [i32; 2] {
    let factor = (PREVIEW_LIMIT / width.max(height)).min(2.0);
    // Both results are rounded into 1..=2048 before converting.
    [width, height].map(|dimension| {
        #[allow(clippy::cast_possible_truncation)]
        let pixels = (dimension * factor).round().clamp(1.0, PREVIEW_LIMIT) as i32;
        pixels
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::{Edit, editor_tests::test_file};
    use super::*;

    const EMF: &str = "images/rectangle.tsc";
    const WMF: &str = "images/legacy.tsc";
    const GIF: &str = "images/checkerboard.tsc";

    fn example(name: &str) -> PathBuf {
        Path::new(env!("TIARA_TEST_FIXTURES"))
            .to_path_buf()
            .join(name)
    }

    #[test]
    fn picture_snapshot_projects_native_extents_style_and_subgrid_positions()
    -> Result<(), Box<dyn std::error::Error>> {
        let enhanced = tiara_circuit::schematic_file::read(&example(EMF))?;
        let enhanced = serde_json::to_value(project(&enhanced))?;
        assert_eq!(enhanced[0]["x"], 4.375);
        assert_eq!(enhanced[0]["y"], 2.625);
        assert_eq!(enhanced[0]["width"], 20.0);
        assert_eq!(enhanced[0]["height"], 10.0);
        assert_eq!(enhanced[0]["background"], "#ffffff");
        assert!(enhanced[0]["border"].is_null());

        let legacy = tiara_circuit::schematic_file::read(&example(WMF))?;
        let legacy = serde_json::to_value(project(&legacy))?;
        assert_eq!(legacy[0]["y"], 6.625);
        assert_eq!(legacy[0]["width"], 13.0);
        assert_eq!(legacy[0]["height"], 6.75);
        assert_eq!(legacy[0]["border"], "#000000");
        assert_eq!(legacy[0]["inset"], 0.25);

        let gif = tiara_circuit::schematic_file::read(&example(GIF))?;
        let gif = serde_json::to_value(project(&gif))?;
        assert_eq!(gif[0]["media"], "gif");
        assert_eq!(gif[0]["x"], 2.125);
        assert_eq!(gif[0]["width"], 0.75);
        assert_eq!(gif[1]["x"], 7.25);
        Ok(())
    }

    #[test]
    fn picture_preview_uses_the_active_schematic_owner() -> Result<(), String> {
        let mut editor = Editor::default();
        let initial = editor.open(&example(GIF))?;
        let picture = initial.pictures.first().ok_or("Missing GIF picture")?;
        let image = editor.prepare_picture_preview(&initial.interactive_owner, picture.id)?;
        assert!(preview(&image)?.starts_with(b"GIF87a"));
        let _ = editor.new_document();
        assert!(
            editor
                .prepare_picture_preview(&initial.interactive_owner, picture.id)
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn picture_action_uses_only_the_live_saved_destination()
    -> Result<(), Box<dyn std::error::Error>> {
        use super::super::formatted_text::links::SchematicLink;

        let mut editor = Editor::default();
        let initial = editor.open(&example(EMF))?;
        let first = initial.pictures.first().ok_or("Missing fixture picture")?;
        let id = first.id;
        let owner = initial.interactive_owner;
        let original = editor.picture_properties(&owner, id)?.properties;
        let mut linked = original.clone();
        linked.action_link = "www.example.org/guide".into();
        let edited = editor.apply_picture_properties(&owner, id, &original, &linked)?;
        assert_eq!(
            edited.pictures[0].action_link.as_ref(),
            Some(&linked.action_link)
        );
        let path = test_file("picture-action.tsc")?;
        editor.save(&path)?;
        let reopened = editor.open(&path)?;
        std::fs::remove_file(path)?;
        let owner = reopened.interactive_owner;
        let target = reopened.pictures[0]
            .action_link
            .as_deref()
            .ok_or("Missing action")?;
        assert!(matches!(editor.schematic_link(&owner, id, target)?,
            SchematicLink::Web(url) if url.as_str() == "http://www.example.org/guide"));
        assert!(editor.schematic_link("stale", id, target).is_err());
        assert!(
            editor
                .schematic_link(&owner, id, "https://example.com")
                .is_err()
        );
        assert!(!editor.is_modified());
        let mut unsupported = linked.clone();
        unsupported.action_link = "tdl://analysis.tr".into();
        editor.apply_picture_properties(&owner, id, &linked, &unsupported)?;
        assert!(editor.schematic_link(&owner, id, target).is_err());
        assert!(
            editor
                .schematic_link(&owner, id, &unsupported.action_link)
                .is_err()
        );
        let mut cleared = unsupported.clone();
        cleared.action_link = " ".into();
        let cleared = editor.apply_picture_properties(&owner, id, &unsupported, &cleared)?;
        assert!(
            serde_json::to_value(&cleared.pictures[0])?
                .get("actionLink")
                .is_none()
        );
        assert!(editor.schematic_link(&owner, id, " ").is_err());
        Ok(())
    }

    #[test]
    fn picture_selection_drag_and_properties_preserve_the_native_picture()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut editor = Editor::default();
        let initial = editor.open(&example(EMF))?;
        let first = initial.pictures.first().ok_or("Missing fixture picture")?;
        let id = first.id;
        let owner = initial.interactive_owner.clone();
        let selection = editor.edit(Edit::SelectAll {})?;
        assert!(selection.selected.contains(&id));
        editor.edit(Edit::Select { id: Some(id) })?;
        let moved = editor.edit(Edit::DragPicture {
            id,
            from: [first.x, first.y],
            dx: 4,
            dy: -2,
            selected: vec![id],
        })?;
        assert_eq!(moved.pictures[0].x.to_bits(), (first.x + 4.0).to_bits());
        assert_eq!(moved.pictures[0].y.to_bits(), (first.y - 2.0).to_bits());
        assert!(editor.edit(Edit::Move { dx: 4096, dy: 0 }).is_err());
        assert_eq!(editor.snapshot().pictures, moved.pictures);
        assert_eq!(editor.edit(Edit::Undo {})?.pictures, initial.pictures);
        assert_eq!(editor.edit(Edit::Redo {})?.pictures, moved.pictures);

        let info = editor.picture_properties(&owner, id)?;
        assert!(info.can_scale);
        let before = info.properties;
        let mut after = before.clone();
        after.appearance.background = None;
        after.scale = [1.25, 0.5];
        let edited = editor.apply_picture_properties(&owner, id, &before, &after)?;
        assert_eq!(editor.picture_properties(&owner, id)?.properties, after);
        assert!(
            editor
                .apply_picture_properties(&owner, id, &before, &after)
                .is_err()
        );
        assert!(
            editor
                .apply_picture_properties("a different owner", id, &after, &before)
                .is_err()
        );
        assert_eq!(editor.edit(Edit::Undo {})?.pictures, moved.pictures);
        assert_eq!(editor.edit(Edit::Redo {})?.pictures, edited.pictures);

        let path = test_file("picture-properties.tsc")?;
        editor.save(&path)?;
        let reopened = editor.open(&path)?;
        std::fs::remove_file(path)?;
        assert_eq!(reopened.pictures, edited.pictures);
        assert_eq!(
            editor
                .picture_properties(&reopened.interactive_owner, id)?
                .properties,
            after
        );
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn windows_renders_emf_and_wmf_rectangles_into_png() -> Result<(), Box<dyn std::error::Error>> {
        for (name, dimensions) in [(EMF, [320, 160]), (WMF, [200, 100])] {
            let document = tiara_circuit::schematic_file::read(&example(name))?;
            let picture = document.pictures().first().ok_or("Missing metafile")?;
            let png_bytes = preview(picture.image())?;
            let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
            let mut reader = decoder.read_info()?;
            let mut pixels = vec![
                0;
                reader
                    .output_buffer_size()
                    .ok_or("PNG preview is too large")?
            ];
            let info = reader.next_frame(&mut pixels)?;
            assert_eq!([info.width, info.height], dimensions);
            assert_eq!(info.color_type, png::ColorType::Rgba);
            let (pixels, remainder) = pixels[..info.buffer_size()].as_chunks::<4>();
            assert!(remainder.is_empty());
            assert!(pixels.contains(&[255; 4]));
            assert!(pixels.iter().any(|pixel| pixel[..3] != [255; 3]));
            assert!(pixels.iter().all(|pixel| pixel[3] == 255));
        }
        Ok(())
    }
}
