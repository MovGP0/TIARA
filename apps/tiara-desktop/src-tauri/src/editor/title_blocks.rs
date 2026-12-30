//! Title block projection and sheet-local edit sessions.
use super::drag_selection;
use serde::Serialize;
use tiara_circuit::schematic_document::{Document, Sheet, TitleData};
use tiara_circuit::schematic_file::NATIVE_UNITS_PER_GRID_SQUARE;
use tiara_circuit::title_block::{Font, Label, Layout};

#[cfg(feature = "desktop")]
mod session;
#[cfg(feature = "desktop")]
pub use session::{Draft, Session};

// FUN_010bbb70 multiplies each template coordinate by six.
const UNIT: f64 = 6.0;
fn grid([x, y]: [i16; 2]) -> [f64; 2] {
    [x, y].map(|n| f64::from(n) / f64::from(NATIVE_UNITS_PER_GRID_SQUARE))
}

#[derive(Debug, Serialize)]
pub struct Block {
    pub(in crate::editor) id: u32,
    pub(in crate::editor) x: f64,
    pub(in crate::editor) y: f64,
    pub(in crate::editor) width: f64,
    pub(in crate::editor) height: f64,
    layout: Layout,
    values: Vec<String>,
    alignment: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::editor) error: Option<String>,
}

fn assemble(id: u32, data: &TitleData, layout: Layout) -> Block {
    let [x, y] = grid(data.anchor);
    let convert = |n| f64::from(n) * UNIT / f64::from(NATIVE_UNITS_PER_GRID_SQUARE);
    let mut values = vec![String::new(); layout.fields.len()];
    for (index, value) in &data.fields {
        if let Some(slot) = values.get_mut(usize::from(*index)) {
            slot.clone_from(value);
        }
    }
    Block {
        id,
        x,
        y,
        width: convert(layout.width),
        height: convert(layout.height),
        alignment: data.alignment,
        layout,
        values,
        error: None,
    }
}

fn project_one(id: u32, data: &TitleData) -> Result<Block, String> {
    let layout = tiara_format_tbt::layout(&data.template)
        .map_err(|why| format!("Title block {id}: {why}"))?;
    if data.alignment > 4
        || data
            .fields
            .iter()
            .any(|(i, _)| usize::from(*i) >= layout.fields.len())
    {
        return Err(format!(
            "Title block {id} has unsupported fields or alignment."
        ));
    }
    Ok(assemble(id, data, layout))
}

pub(super) fn project(document: &Document) -> Vec<Block> {
    document
        .title_blocks()
        .iter()
        .map(|b| {
            let id = b.id.number();
            project_one(id, &b.data).unwrap_or_else(|error| {
                let mut item = assemble(
                    id,
                    &b.data,
                    Layout {
                        width: 45,
                        height: 6,
                        frames: vec![],
                        fields: vec![],
                        fonts: vec![Font {
                            family: "sans-serif".into(),
                            points: 9,
                            color: "#a32929".into(),
                            bold: false,
                            italic: false,
                            underline: false,
                        }],
                        labels: vec![Label {
                            font: 0,
                            x: 0,
                            y: 0,
                            text: format!("Unsupported title block {id}"),
                        }],
                    },
                );
                item.error = Some(error);
                item
            })
        })
        .collect()
}

pub(super) fn drag(
    sheet: &mut Sheet,
    id: u32,
    from: [f64; 2],
    dx: i32,
    dy: i32,
    selected: &[u32],
) -> Result<(), String> {
    let block = sheet
        .document()
        .title_blocks()
        .iter()
        .find(|b| b.id.number() == id)
        .ok_or("The title block no longer exists.")?;
    if grid(block.data.anchor).map(f64::to_bits) != from.map(f64::to_bits) {
        return Err("The title block moved during the drag.".into());
    }
    drag_selection(sheet, block.id, selected, dx, dy, None)
}

#[cfg(all(test, feature = "desktop"))]
mod tests;
