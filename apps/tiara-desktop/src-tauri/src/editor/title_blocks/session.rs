use super::super::{Editor, Snapshot, context::DocumentContext};
use super::{Block, TitleData, UNIT, project_one};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use tiara_circuit::page_setup::PageSetup;
use tiara_circuit::schematic_document::Id;
use tiara_circuit::title_block::FieldKind;

static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct Source {
    context: DocumentContext,
    target: Option<Id>,
    page: PageSetup,
}
#[derive(Debug)]
pub struct Session {
    token: String,
    source: Source,
    data: TitleData,
}
#[derive(Debug, Serialize)]
pub struct Draft {
    pub token: String,
    pub block: Block,
}

const STALE: &str = "The active schematic or page changed. Reopen Title Block.";

impl Editor {
    pub(crate) fn title_source(
        &self,
        owner: &str,
        id: Option<u32>,
        page: PageSetup,
    ) -> Result<Source, String> {
        if self.interactive_owner() != owner {
            return Err(STALE.into());
        }
        let target = id
            .map(|n| {
                self.sheet
                    .document()
                    .title_blocks()
                    .iter()
                    .find(|b| b.id.number() == n)
                    .map(|b| b.id)
                    .ok_or("The title block no longer exists.")
            })
            .transpose()?;
        Ok(Source {
            context: DocumentContext::capture(self),
            target,
            page,
        })
    }

    pub(crate) fn begin_title(
        &mut self,
        source: Source,
        template: Option<Vec<String>>,
    ) -> Result<Draft, String> {
        if !source.context.is_current(self) {
            return Err(STALE.into());
        }
        let (data, block) = if let Some(id) = source.target {
            let original = self
                .sheet
                .document()
                .title_blocks()
                .iter()
                .find(|b| b.id == id)
                .ok_or(STALE)?;
            (
                original.data.clone(),
                project_one(id.number(), &original.data)?,
            )
        } else {
            // Starter position in FUN_01c94a50, before optional alignment.
            let data = TitleData {
                anchor: [10, 20],
                template: template.ok_or("Choose a title block template.")?,
                fields: vec![],
                alignment: 0,
            };
            let mut block = project_one(0, &data)?;
            for (field, slot) in block.layout.fields.iter().zip(&mut block.values) {
                let value = match field.kind {
                    FieldKind::Page | FieldKind::Pages => "1",
                    FieldKind::Size => source.page.paper.name(),
                    _ => "",
                };
                if value.len() <= usize::from(field.limit) {
                    value.clone_into(slot);
                }
            }
            (data, block)
        };
        let token = format!("title-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        self.title_session = Some(Session {
            token: token.clone(),
            source,
            data,
        });
        Ok(Draft { token, block })
    }

    pub(crate) fn discard_title(&mut self, token: &str) {
        if self
            .title_session
            .as_ref()
            .is_some_and(|s| s.token == token)
        {
            self.title_session = None;
        }
    }

    pub(crate) fn commit_title(
        &mut self,
        owner: &str,
        token: &str,
        page: PageSetup,
        values: &[String],
        alignment: u8,
    ) -> Result<Snapshot, String> {
        let session = self
            .title_session
            .as_ref()
            .filter(|s| s.token == token)
            .ok_or("This Title Block dialog is no longer active.")?;
        if owner != self.interactive_owner()
            || session.source.page != page
            || !session.source.context.is_current(self)
        {
            return Err(STALE.into());
        }
        let data = session.update(values, alignment)?;
        let mut candidate = self.sheet.clone();
        candidate
            .set_title_block(session.source.target, data)
            .ok_or(STALE)?;
        if self.native_file {
            tiara_circuit::schematic_file::validate_write(&candidate).map_err(|e| e.to_string())?;
        }
        candidate.finish_group_edit(self.sheet.document(), false)?;
        self.sheet = candidate;
        self.title_session = None;
        Ok(self.snapshot())
    }
}

impl Session {
    fn update(&self, values: &[String], alignment: u8) -> Result<TitleData, String> {
        let layout = tiara_format_tbt::layout(&self.data.template).map_err(|e| e.to_string())?;
        if values.len() != layout.fields.len() || alignment > 4 {
            return Err("Invalid title block fields or alignment.".into());
        }
        let mut data = self.data.clone();
        for (i, (value, field)) in values.iter().zip(&layout.fields).enumerate() {
            let index = u16::try_from(i).map_err(|e| e.to_string())?;
            // Some saved circuits exceed the template limits. Preserve a value
            // that the user left alone, even when changing other fields.
            if data
                .fields
                .iter()
                .any(|(key, old)| *key == index && old == value)
            {
                continue;
            }
            if value.chars().any(char::is_control)
                || value.encode_utf16().count() > usize::from(field.limit)
            {
                return Err(format!(
                    "Title block field {} must be one line of at most {} characters.",
                    i + 1,
                    field.limit
                ));
            }
            if let Some((_, old)) = data.fields.iter_mut().find(|(k, _)| *k == index) {
                old.clone_from(value);
            } else if !value.is_empty() {
                data.fields.push((index, value.clone()));
            }
        }
        data.alignment = alignment;
        if alignment != 0 {
            let (left, top, w, h) = self.source.page.printable();
            let x = f64::from(left) * UNIT;
            let y = f64::from(top) * UNIT;
            let dx = (f64::from(w) - f64::from(layout.width)) * UNIT;
            let dy = (f64::from(h) - f64::from(layout.height)) * UNIT;
            if dx < 0.0 || dy < 0.0 {
                return Err("The title block exceeds the printable page.".into());
            }
            // FUN_010bc210 chooses the near or far edge on each axis.
            let to_native = |n: f64| -> Result<i16, String> {
                if !(0.0..=f64::from(i16::MAX)).contains(&n) {
                    return Err("Title block outside the native page range.".into());
                }
                #[allow(clippy::cast_possible_truncation)]
                Ok(n.round() as i16)
            };
            data.anchor = [
                to_native(if matches!(alignment, 2 | 4) {
                    x + dx
                } else {
                    x
                })?,
                to_native(if matches!(alignment, 3 | 4) {
                    y + dy
                } else {
                    y
                })?,
            ];
        }
        Ok(data)
    }
}
