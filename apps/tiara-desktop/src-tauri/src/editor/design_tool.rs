//! A design procedure belongs to exactly one unchanged schematic and focus.
use super::{Editor, Id, Sheet, Snapshot, context::DocumentContext};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use tiara_circuit::schematic_document::design::{DesignPreview, DesignProcedure};
use tiara_formats::numeric_format::NumericalFormat;

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub(super) struct Session {
    owner: String,
    context: DocumentContext,
    group: Option<Id>,
    format: Option<NumericalFormat>,
}

#[derive(Serialize)]
pub struct Dialog {
    pub owner: String,
    pub procedure: DesignProcedure,
}

impl Editor {
    pub(crate) fn open_design_tool(&mut self) -> Result<Dialog, String> {
        let document = self.sheet.document();
        let procedure = document.design_procedure()?.unwrap_or_default();
        let owner = format!("design-{}", NEXT_SESSION.fetch_add(1, Ordering::Relaxed));
        self.design_session = Some(Box::new(Session {
            owner: owner.clone(),
            context: DocumentContext::capture(self),
            group: document.active_group(),
            format: None,
        }));
        Ok(Dialog { owner, procedure })
    }

    fn design_owner(&self, owner: &str) -> Result<&Session, String> {
        self.design_session
            .as_deref()
            .filter(|session| {
                session.owner == owner
                    && session.group == self.sheet.document().active_group()
                    && session.context.is_current(self)
            })
            .ok_or_else(|| "The circuit or focus changed. Reopen the Design Tool.".into())
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn check_design_owner(&self, owner: &str) -> Result<(), String> {
        self.design_owner(owner).map(drop)
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn set_design_format(&mut self, format: NumericalFormat) {
        if let Some(session) = self.design_session.as_mut() {
            session.format = Some(format);
        }
    }

    fn design_candidate(
        &self,
        owner: &str,
        procedure: DesignProcedure,
        run: bool,
    ) -> Result<(Sheet, DesignPreview), String> {
        let session = self.design_owner(owner)?;
        let mut next = self.sheet.clone();
        let preview = next.apply_design_formatted(procedure, run, session.format)?;
        Ok((next, preview))
    }

    pub(crate) fn preview_design_tool(
        &self,
        owner: &str,
        procedure: DesignProcedure,
    ) -> Result<DesignPreview, String> {
        let (mut candidate, preview) = self.design_candidate(owner, procedure, true)?;
        candidate.finish_group_edit(self.sheet.document(), false)?;
        if self.native_file {
            tiara_circuit::schematic_file::validate_write(&candidate)
                .map_err(|why| why.to_string())?;
        }
        Ok(preview)
    }

    pub(crate) fn apply_design_tool(
        &mut self,
        owner: &str,
        procedure: DesignProcedure,
        run: bool,
    ) -> Result<Snapshot, String> {
        let (candidate, _) = self.design_candidate(owner, procedure, run)?;
        let result = self.accept_sheet(candidate, false)?;
        self.design_session = None;
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
