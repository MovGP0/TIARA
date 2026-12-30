//! Review top-level Interpreter assignments against the exact sheet that
//! supplied the program bindings. An IPC caller can accept a proposal ID only.
use super::{Editor, Id, Snapshot, context::DocumentContext};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use tiara_circuit::schematic_document::design::DesignChange;

static NEXT: AtomicU64 = AtomicU64::new(1);

pub struct Owner {
    context: DocumentContext,
    group: Option<Id>,
}

pub struct Pending {
    id: String,
    owner: Owner,
    values: BTreeMap<String, (f64, f64)>,
}

#[derive(Serialize)]
pub struct Proposal {
    id: String,
    changes: Vec<DesignChange>,
}

impl Owner {
    pub(crate) fn capture(editor: &Editor) -> Self {
        Self {
            context: DocumentContext::capture(editor),
            group: editor.sheet.document().active_group(),
        }
    }

    fn check(&self, editor: &Editor) -> Result<(), String> {
        if self.context.is_current(editor) && self.group == editor.sheet.document().active_group() {
            Ok(())
        } else {
            Err("The circuit or focus changed. Run the program again.".into())
        }
    }

    pub(crate) fn preview(
        self,
        editor: &Editor,
        values: BTreeMap<String, (f64, f64)>,
    ) -> Result<Option<(Pending, Proposal)>, String> {
        self.check(editor)?;
        let mut candidate = editor.sheet.clone();
        let changes = candidate.apply_interpreter_values(&values)?;
        if changes.is_empty() {
            return Ok(None);
        }
        candidate.finish_group_edit(editor.sheet.document(), false)?;
        if editor.native_file {
            tiara_circuit::schematic_file::validate_write(&candidate)
                .map_err(|why| why.to_string())?;
        }
        let id = format!("values-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        Ok(Some((
            Pending {
                id: id.clone(),
                owner: self,
                values,
            },
            Proposal { id, changes },
        )))
    }
}

impl Pending {
    pub(crate) fn matches(&self, id: &str) -> bool {
        self.id == id
    }

    pub(crate) fn apply(self, editor: &mut Editor) -> Result<Snapshot, String> {
        self.owner.check(editor)?;
        let mut candidate = editor.sheet.clone();
        candidate.apply_interpreter_values(&self.values)?;
        editor.accept_sheet(candidate, false)
    }
}
