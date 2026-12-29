//! Resolve only the selected instance. The stored path is descriptive and
//! never used to open a library or to initialize the native picker.
use super::{Capture, Document, Editor, Origin, STALE, Snapshot, Source, library};
use crate::editor::selected_unlocked_component;
use serde::Serialize;
use std::path::Path;
use tiara_circuit::schematic_document::Id;

#[derive(Debug, Serialize)]
pub struct Status {
    pub id: u32,
    pub model: String,
    pub file: String,
    pub resolved: bool,
    pub legacy: bool,
}

pub fn selected(document: &Document) -> Option<Status> {
    let part = document
        .parts()
        .iter()
        .find(|p| document.is_selected(p.id))?;
    let Source::Spice {
        library,
        model,
        link,
        embedded: None,
        ..
    } = &document.macro_body(part.id)?.macro_interface()?.source
    else {
        return None;
    };
    Some(Status {
        id: part.id.number(),
        model: model.clone(),
        file: library.file_name()?.to_string_lossy().into_owned(),
        resolved: link.as_ref().is_some_and(|s| s.snapshot.is_some()),
        legacy: link.is_none(),
    })
}

pub struct Target {
    origin: Origin,
    id: Id,
}

pub struct Refresh {
    target: Target,
    capture: Capture,
    replacement: Document,
}

const LEGACY: &str =
    "This link predates saved optional terminals. Rebuild the link in New Macro Wizard.";

impl Editor {
    pub(crate) fn spice_target(&self, owner: &str, id: u32) -> Result<Target, String> {
        let origin = self.wizard_context(owner)?;
        let document = self.sheet.document();
        let part = selected_unlocked_component(document, id)?;
        let interface = document
            .macro_body(part.id)
            .and_then(Document::macro_interface)
            .ok_or(STALE)?;
        if !interface.matches_pins(&part.pins) {
            return Err(STALE.into());
        }
        match &interface.source {
            Source::Spice {
                embedded: None,
                link: Some(_),
                ..
            } => Ok(Target {
                origin,
                id: part.id,
            }),
            Source::Spice { embedded: None, .. } => Err(LEGACY.into()),
            _ => Err("Select a linked SPICE macro.".into()),
        }
    }

    pub(crate) fn apply_spice_refresh(&mut self, update: Refresh) -> Result<Snapshot, String> {
        let Refresh {
            target:
                Target {
                    origin: Origin(context),
                    id,
                },
            capture,
            replacement,
        } = update;
        if self.native_file || !context.is_current(self) {
            return Err(STALE.into());
        }
        selected_unlocked_component(self.sheet.document(), id.number())?;
        capture.verify()?;
        let mut candidate = self.sheet.clone();
        if !candidate.set_macro_body(id, replacement) {
            return Ok(self.snapshot());
        }
        self.accept_sheet(candidate, false)
    }
}

impl Target {
    pub(crate) fn read(self, path: &Path) -> Result<Refresh, String> {
        let capture = Capture::read(path, library::MAX_BYTES)?;
        let source = str::from_utf8(&capture.bytes).map_err(|_| "Select a UTF-8 SPICE library.")?;
        let Origin(context) = &self.origin;
        let body = context.document().macro_body(self.id).ok_or(STALE)?;
        let mut interface = body.macro_interface().ok_or(STALE)?.clone();
        let Source::Spice { model, .. } = &interface.source else {
            return Err(STALE.into());
        };
        let selected = library::body::select(source, model).map_err(|why| why.to_string())?;
        if !interface.matches_spice(&selected.root().signature) {
            return Err(format!(
                ".SUBCKT {model} differs from its saved declaration. Check terminal order, optional nodes and parameter defaults."
            ));
        }
        let Source::Spice {
            library,
            link: Some(link),
            ..
        } = &mut interface.source
        else {
            return Err(STALE.into());
        };
        path.clone_into(library);
        link.snapshot = Some(source.into());
        let replacement = body.clone().with_macro_interface(interface)?;
        tiara_circuit::spice_netlist::validate_macro_parameters(context.document(), &replacement)?;
        Ok(Refresh {
            target: self,
            capture,
            replacement,
        })
    }
}
