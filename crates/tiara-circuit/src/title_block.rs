//! Schematic title block geometry in template units (six native units each).
use serde::Serialize;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Layout {
    pub fonts: Vec<Font>,
    pub frames: Vec<Frame>,
    pub labels: Vec<Label>,
    pub fields: Vec<Field>,
    pub width: u16,
    pub height: u16,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Font {
    pub family: String,
    pub points: u16,
    /// CSS hexadecimal form of the resolved sRGB colour.
    pub color: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Frame {
    pub weight: u16,
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Label {
    pub font: usize,
    pub x: u16,
    pub y: u16,
    pub text: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Field {
    pub font: usize,
    pub x: u16,
    pub y: u16,
    pub limit: u16,
    pub kind: FieldKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FieldKind {
    Text,
    Size,
    Revision,
    Date,
    Page,
    Pages,
}

#[cfg(test)]
mod tests {
    use crate::schematic_document::{Document, Point, Sheet, TitleData};

    #[test]
    fn title_block_is_an_editable_sheet_object() -> Result<(), Box<dyn std::error::Error>> {
        let mut sheet = Sheet::default();
        let data = TitleData {
            anchor: [-3, 5],
            template: vec!["VER=1.2".into()],
            fields: vec![(0, "Amplifier".into())],
            alignment: 2,
        };
        let id = sheet
            .set_title_block(None, data.clone())
            .ok_or("missing block")?;
        assert!(sheet.document().is_selected(id));
        let copy: Document = serde_json::from_slice(&serde_json::to_vec(sheet.document())?)?;
        assert_eq!(copy.title_blocks(), sheet.document().title_blocks());
        sheet.capture_selection()?;
        sheet.paste_selection_checked(Point::new(1, -2))?;
        let pasted = &sheet.document().title_blocks()[1];
        assert_ne!(pasted.id, id);
        assert_eq!(pasted.data.anchor, [5, -11]);
        assert_eq!(pasted.data.alignment, 0);
        sheet.undo();
        sheet.select_all();
        sheet.move_selection(i32::MAX, 0);
        assert_eq!(sheet.document().title_blocks()[0].data, data);
        sheet.move_selection(3, -1);
        assert_eq!(sheet.document().title_blocks()[0].data.anchor, [21, -3]);
        sheet.undo();
        assert_eq!(sheet.document().title_blocks()[0].data, data);
        let mut edited = data.clone();
        edited.fields[0].1 = "Filter".to_owned();
        assert_eq!(sheet.set_title_block(Some(id), edited.clone()), Some(id));
        sheet.undo();
        assert_eq!(sheet.document().title_blocks()[0].data, data);
        sheet.redo();
        assert_eq!(sheet.document().title_blocks()[0].data, edited);
        sheet.select_all();
        sheet.delete_selection();
        assert!(sheet.document().title_blocks().is_empty());
        assert_eq!(sheet.set_title_block(Some(id), data), None);
        sheet.undo();
        assert_eq!(sheet.document().title_blocks()[0].data, edited);
        Ok(())
    }
}
