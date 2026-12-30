use tiara_circuit::schematic_document::Point;
use tiara_circuit::schematic_file::{self, EmbeddedPicture};

use super::{Editor, Snapshot, schematic_pictures};

#[derive(Debug, Default)]
pub(super) struct PicturePlacement {
    next_id: u32,
    pending: Option<PendingPicture>,
}

#[derive(Debug)]
struct PendingPicture {
    id: u32,
    owner: String,
    image: EmbeddedPicture,
}

/// Holds the drawing and macro scope while the native file chooser is open.
#[cfg(feature = "desktop")]
pub struct GraphicsSource(super::context::DocumentContext);

#[cfg(feature = "desktop")]
impl GraphicsSource {
    pub(crate) fn stage(
        self,
        editor: &mut Editor,
        picture: EmbeddedPicture,
    ) -> Result<Snapshot, String> {
        if !self.0.is_current(editor) {
            return Err("The active schematic changed. Insert the picture again.".into());
        }
        Ok(editor.stage_picture(picture))
    }
}

impl Editor {
    #[cfg(feature = "desktop")]
    pub(crate) fn prepare_graphics(&self, owner: &str) -> Result<GraphicsSource, String> {
        if self.interactive_owner() != owner {
            return Err("The active schematic changed. Insert the picture again.".into());
        }
        Ok(GraphicsSource(super::context::DocumentContext::capture(
            self,
        )))
    }

    pub(crate) fn stage_picture(&mut self, image: EmbeddedPicture) -> Snapshot {
        let owner = self.interactive_owner();
        let placement = &mut self.schematic_paste;
        placement.next_id = placement.next_id.wrapping_add(1);
        let id = placement.next_id;
        let projection = schematic_pictures::project_at(id, &image, [0.0, 0.0]);
        placement.pending = Some(PendingPicture { id, owner, image });
        let mut snapshot = self.snapshot();
        snapshot.pending_picture = Some(projection);
        snapshot
    }

    pub(crate) fn prepare_staged_picture_preview(
        &self,
        owner: &str,
        id: u32,
    ) -> Result<EmbeddedPicture, String> {
        self.staged_picture(owner, id)
            .map(|pending| pending.image.clone())
    }

    pub(crate) fn place_clipboard_picture(
        &mut self,
        owner: &str,
        id: u32,
        at: Point,
    ) -> Result<Snapshot, String> {
        let image = self.prepare_staged_picture_preview(owner, id)?;
        let mut candidate = self.sheet.clone();
        let placed = candidate
            .place_picture(at, image)
            .ok_or("The picture location is outside the schematic coordinate range.")?;
        candidate.select(placed, false);
        candidate.finish_group_edit(self.sheet.document(), false)?;
        if self.native_file {
            schematic_file::validate_write(&candidate).map_err(|error| error.to_string())?;
        }
        self.sheet = candidate;
        self.schematic_paste.pending = None;
        self.refresh_automatic_rules();
        Ok(self.snapshot())
    }

    pub(crate) fn discard_clipboard_picture(&mut self, owner: &str, id: u32) {
        if self
            .schematic_paste
            .pending
            .as_ref()
            .is_some_and(|pending| pending.id == id && pending.owner == owner)
        {
            self.schematic_paste.pending = None;
        }
    }

    fn staged_picture(&self, owner: &str, id: u32) -> Result<&PendingPicture, String> {
        self.schematic_paste
            .pending
            .as_ref()
            .filter(|pending| {
                pending.id == id && pending.owner == owner && self.interactive_owner() == owner
            })
            .ok_or_else(|| "The picture placement is no longer active on this sheet.".into())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tiara_circuit::schematic_file::PictureContent;

    use super::super::{Edit, editor_tests::test_file};
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[cfg(feature = "desktop")]
    #[test]
    fn inserted_pictures_are_selected_and_survive_native_and_draft_saves() -> TestResult {
        use tiara_format_ports::{Import, Raster};
        let raster = Raster::new(9, 7, [255, 72, 16, 255].repeat(63))?;
        let wmf: Vec<_> = [
            1u16, 9, 0x300, 24, 0, 0, 7, 0, 0, 5, 0, 0x020c, 50, 100, 7, 0, 0x041b, 50, 100, 0, 0,
            3, 0, 0,
        ]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
        let bitmap = crate::result_image::embed_bitmap(&raster, false)?;
        let Some(PictureContent::EnhancedMetafile { bytes, .. }) = bitmap.content() else {
            return Err("missing bitmap".into());
        };
        let png = schematic_pictures::bitmap_preview(bytes)?;
        assert_eq!(tiara_format_png::Png.import(&png)?, raster);
        let images = [
            bitmap,
            crate::result_image::embed_bitmap(&raster, true)?,
            tiara_format_wmf::Wmf.import(&wmf)?,
            clipboard_image()?,
        ];
        for native in [true, false] {
            let mut editor = Editor::default();
            let path = test_file(if native {
                "graphics-roundtrip.tsc"
            } else {
                "graphics-roundtrip.tsm"
            })?;
            if native {
                let mut sheet = tiara_circuit::schematic_document::Sheet::default();
                sheet.place("R", Point::new(0, 0));
                schematic_file::write(&path, &mut sheet)?;
                editor.open(&path)?;
            } else {
                editor.example();
            }
            for (index, image) in images.iter().enumerate() {
                editor.edit(Edit::SelectAll {})?;
                let before = editor.snapshot();
                let owner = editor.interactive_owner();
                let source = editor.prepare_graphics(&owner)?;
                let staged = source.stage(&mut editor, image.clone())?;
                assert_eq!(staged.pictures, before.pictures);
                assert_eq!(staged.selected, before.selected);
                let token = staged.pending_picture.ok_or("no picture")?.id;
                let location = Point::new(i32::try_from(index)? * 4, -3);
                let placed = editor.place_clipboard_picture(&owner, token, location)?;
                assert_eq!(placed.selected, [placed.pictures[index].id]);
                assert_eq!(editor.edit(Edit::Undo {})?.pictures, before.pictures);
                assert_eq!(editor.edit(Edit::Redo {})?.pictures, placed.pictures);
            }
            let placed = editor.snapshot().pictures;
            editor.save(&path)?;
            let reopened = editor.open(&path)?;
            assert_eq!(reopened.pictures.len(), images.len());
            for (index, picture) in editor.sheet.document().pictures().iter().enumerate() {
                assert_eq!(picture.image(), &images[index]);
                assert_eq!(picture.native_anchor(), [i16::try_from(index)? * 32, -24]);
                assert_eq!(placed[index].width, reopened.pictures[index].width);
                assert_eq!(placed[index].height, reopened.pictures[index].height);
            }
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn edited_or_replaced_sheets_reject_pending_graphics_requests() -> TestResult {
        let mut editor = Editor::default();
        let owner = editor.example().interactive_owner;
        let first = editor.prepare_graphics(&owner)?;
        let image = clipboard_image()?;
        editor.edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(50, 5),
        })?;
        assert!(first.stage(&mut editor, image.clone()).is_err());
        let second = editor.prepare_graphics(&owner)?;
        editor.new_document();
        assert!(second.stage(&mut editor, image).is_err());
        assert!(editor.schematic_paste.pending.is_none());
        Ok(())
    }

    fn clipboard_image() -> Result<EmbeddedPicture, Box<dyn std::error::Error>> {
        let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("images/rectangle.tsc");
        let document = schematic_file::read(&path)?;
        let image = document
            .pictures()
            .first()
            .ok_or("Missing fixture picture")?
            .image();
        let Some(PictureContent::EnhancedMetafile { bytes, .. }) = image.content() else {
            return Err("The fixture must contain an enhanced metafile".into());
        };
        Ok(EmbeddedPicture::from_enhanced_metafile(bytes)?)
    }

    #[test]
    fn staged_picture_placement_preserves_native_bytes_and_undo_history() -> TestResult {
        let source = test_file("picture-placement-source.tsc")?;
        let destination = test_file("picture-placement-result.tsc")?;
        let mut sheet = tiara_circuit::schematic_document::Sheet::default();
        sheet.place("R", Point::new(1, 2));
        schematic_file::write(&source, &mut sheet)?;
        let mut editor = Editor::default();
        let before = editor.open(&source)?;
        let image = clipboard_image()?;
        let staged = editor.stage_picture(image.clone());
        let id = staged.pending_picture.ok_or("No drag preview")?.id;
        let owner = staged.interactive_owner;
        assert_eq!(editor.prepare_staged_picture_preview(&owner, id)?, image);
        assert_eq!(staged.pictures, before.pictures);
        assert!(!staged.modified);
        assert!(
            editor
                .place_clipboard_picture(&owner, id, Point::new(4096, 0))
                .is_err()
        );
        assert_eq!(editor.prepare_staged_picture_preview(&owner, id)?, image);

        let placed = editor.place_clipboard_picture(&owner, id, Point::new(10, -5))?;
        assert!(placed.modified);
        assert!(editor.prepare_staged_picture_preview(&owner, id).is_err());
        assert_eq!(editor.edit(Edit::Undo {})?.pictures, before.pictures);
        assert_eq!(editor.edit(Edit::Redo {})?.pictures, placed.pictures);
        editor.save(&destination)?;
        let snapshot = editor.open(&destination)?;
        assert_eq!(snapshot.pictures, placed.pictures);
        let document = editor.sheet.document();
        let picture = document.pictures().first().ok_or("No reopened picture")?;
        assert_eq!(picture.native_anchor(), [80, -40]);
        assert_eq!(picture.image(), &image);
        std::fs::remove_file(source)?;
        std::fs::remove_file(destination)?;
        Ok(())
    }

    #[test]
    fn a_replaced_cancelled_or_out_of_scope_picture_cannot_change_the_sheet() -> TestResult {
        let mut editor = Editor::default();
        let original = editor.example();
        editor.edit(Edit::Select {
            id: Some(original.parts[0].id.number()),
        })?;
        editor.edit(Edit::Copy {})?;
        let image = clipboard_image()?;
        let owner = editor.interactive_owner();
        let first = editor
            .stage_picture(image.clone())
            .pending_picture
            .ok_or("No first picture")?
            .id;
        let second = editor
            .stage_picture(image.clone())
            .pending_picture
            .ok_or("No second picture")?
            .id;
        assert!(
            editor
                .place_clipboard_picture(&owner, first, Point::new(3, 5))
                .is_err()
        );
        editor.discard_clipboard_picture(&owner, first);
        assert_eq!(
            editor.prepare_staged_picture_preview(&owner, second)?,
            image
        );
        let scoped = editor.enter_macro_scope()?;
        assert_ne!(owner, scoped.interactive_owner);
        assert!(
            editor
                .place_clipboard_picture(&owner, second, Point::new(3, 5))
                .is_err()
        );
        editor.discard_clipboard_picture(&owner, second);
        assert!(editor.leave_macro_scope()?.pictures.is_empty());
        assert!(
            editor
                .place_clipboard_picture(&owner, second, Point::new(3, 5))
                .is_err()
        );
        let pasted = editor.edit(Edit::Paste {})?;
        assert_eq!(pasted.parts.len(), original.parts.len() + 1);
        assert!(pasted.pictures.is_empty());
        Ok(())
    }
}
