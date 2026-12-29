//! Tools > Edit Macro Properties. A token binds the dialog to one selected
//! instance, the current hierarchy level and the unchanged project.
use super::{
    Document, Editor, ModelPreview, NEXT, Ordering, Origin, STALE, Session, Shape, Snapshot,
    Source, Stage, hdl::Language,
};
use crate::editor::selected_unlocked_component;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tiara_circuit::{
    device_catalogue::Symbol,
    macro_interface::Interface,
    schematic_document::{
        Sheet,
        macro_properties::{Edit, Replacement},
    },
    symbol_library::SymbolLibrary,
};

#[cfg(test)]
mod tests;

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
enum Storage {
    Block,
    Vhdl,
    Verilog,
    Schematic,
    Embedded,
    Linked,
    Unresolved,
}

#[derive(Debug, Serialize)]
pub struct Draft {
    token: String,
    name: String,
    label: String,
    parameters: String,
    defaults: String,
    source: String,
    storage: Storage,
    #[serde(skip_serializing_if = "Option::is_none")]
    vhdl: Option<Arc<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verilog: Option<Arc<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    spice: Option<String>,
    shape: String,
    shapes: Vec<Shape>,
    preview: ModelPreview,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    token: String,
    name: String,
    label: String,
    parameters: String,
    embed: bool,
    vhdl: Option<Arc<str>>,
    verilog: Option<Arc<str>>,
    device: Option<String>,
    library: Option<String>,
}

impl Spec {
    fn replacement(&self, current: &Source) -> Result<Option<Arc<str>>, String> {
        let (language, text) = match (Language::embedded(current), &self.vhdl, &self.verilog) {
            (_, None, None) => return Ok(None),
            (Some((Language::Vhdl, _)), Some(text), None) => (Language::Vhdl, text),
            (Some((Language::Verilog, _)), None, Some(text)) => (Language::Verilog, text),
            _ => return Err("Supply only the source language of the selected macro.".into()),
        };
        language.compile(text)?;
        Ok(Some(Arc::clone(text)))
    }
}

fn alternatives(symbols: &SymbolLibrary, interface: &Interface) -> Vec<Shape> {
    if matches!(interface.source, Source::Block { .. }) {
        return Vec::new();
    }
    let pins: Vec<_> = interface.pins.iter().map(|p| p.name.clone()).collect();
    let mut shapes = Vec::new();
    if (interface.device.is_some() || interface.layout.is_some()) && !interface.source.is_hdl() {
        shapes.push(Shape {
            device: String::new(),
            library: None,
            functions: Vec::new(),
            pins: pins.clone(),
        });
    }
    shapes.extend(
        super::shapes::choices(symbols, pins.len())
            .into_iter()
            .filter(|s| {
                (Some(&s.device) != interface.device.as_ref() || s.library != interface.library)
                    && s.pins == pins
            }),
    );
    shapes
}

impl Editor {
    pub(crate) fn begin_macro_properties(&mut self, owner: &str, id: u32) -> Result<Draft, String> {
        let Origin(context) = self.wizard_context(owner)?;
        let document = context.document();
        let part = selected_unlocked_component(document, id)?;
        let body = document
            .macro_body(part.id)
            .ok_or("Select a macro with a saved definition.")?;
        let interface = body
            .macro_interface()
            .ok_or("This macro has no terminal mapping.")?;
        if part.hidden || part.kind != "Macro" || !interface.matches_pins(&part.pins) {
            return Err("Select a visible macro with matching pins.".into());
        }
        let (source, storage, defaults) = match &interface.source {
            Source::Block { .. } => (
                "Hierarchical block".to_owned(),
                Storage::Block,
                String::new(),
            ),
            Source::Schematic { .. } => ("Schematic".to_owned(), Storage::Schematic, String::new()),
            Source::Vhdl { entity, .. } => {
                (format!("VHDL · {entity}"), Storage::Vhdl, String::new())
            }
            Source::Verilog { module, .. } => (
                format!("Verilog · {module}"),
                Storage::Verilog,
                String::new(),
            ),
            Source::Spice {
                library,
                model,
                defaults,
                link,
                embedded,
            } => {
                let storage = if embedded.is_some() {
                    Storage::Embedded
                } else if link.as_ref().is_some_and(|s| s.snapshot.is_some()) {
                    Storage::Linked
                } else {
                    Storage::Unresolved
                };
                let file = library.file_name().unwrap_or_default().to_string_lossy();
                (format!("{file} · {model}"), storage, defaults.clone())
            }
        };
        let shape = match interface.symbol() {
            Symbol::Default(device) => device,
            Symbol::Stored { library, device } => format!("{library} / {device}"),
            Symbol::Block(_) => "Custom layout".to_owned(),
            _ => "Automatic".to_owned(),
        };
        let mut preview = self.preview_macro_body(body.clone())?;
        preview.part.label.clone_from(&part.label);
        let draft = Draft {
            token: format!("properties-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            name: interface.name.clone(),
            label: body.macro_label().to_owned(),
            parameters: body.macro_parameters().to_owned(),
            defaults,
            source,
            storage,
            spice: match &interface.source {
                Source::Spice { embedded, .. } => embedded.as_ref().map(|text| {
                    let end = text.floor_char_boundary(256 * 1024);
                    if end < text.len() {
                        format!("{}\n* … preview truncated", &text[..end])
                    } else {
                        text.to_string()
                    }
                }),
                _ => None,
            },
            vhdl: match &interface.source {
                Source::Vhdl { source, .. } => Some(Arc::clone(source)),
                _ => None,
            },
            verilog: match &interface.source {
                Source::Verilog { source, .. } => Some(Arc::clone(source)),
                _ => None,
            },
            shape,
            shapes: alternatives(&self.symbols, interface),
            preview,
        };
        self.wizard = Some(Session {
            token: draft.token.clone(),
            stage: Stage::Properties(part.id),
            context,
        });
        Ok(draft)
    }

    fn properties_candidate(&mut self, spec: &Spec) -> Result<(Sheet, ModelPreview), String> {
        let Stage::Properties(id) = self.wizard_for(&spec.token)?.stage else {
            return Err(STALE.into());
        };
        selected_unlocked_component(self.sheet.document(), id.number())?;
        if self.native_file {
            return Err(STALE.into());
        }
        if spec.library.is_some() && spec.device.as_deref().is_none_or(str::is_empty) {
            return Err("Choose a device in the selected library.".into());
        }
        let original = self
            .sheet
            .document()
            .macro_body(id)
            .and_then(Document::macro_interface)
            .ok_or(STALE)?;
        let replacement = spec.replacement(&original.source)?;
        let shape = if let Some(name) = &spec.device {
            let mut interface = original.clone();
            if name.is_empty() && interface.source.is_hdl() {
                return Err("Keep the HDL layout or choose a matching library symbol.".into());
            }
            if !name.is_empty() {
                super::shapes::check(
                    &mut self.symbols,
                    spec.library.as_deref(),
                    name,
                    interface.pins.len(),
                )?;
            }
            interface.device = (!name.is_empty()).then(|| name.clone());
            interface.library.clone_from(&spec.library);
            interface.layout = None;
            let symbol = interface.symbol();
            let pins = self
                .symbols
                .drawing_of(&symbol)
                .ok_or("The selected shape is unavailable.")?
                .pins;
            Some(Replacement {
                device: interface.device,
                library: interface.library,
                pins,
            })
        } else {
            None
        };
        let mut candidate = self.sheet.clone();
        candidate.edit_macro_properties_with_hdl(
            id,
            Edit {
                name: spec.name.trim().to_owned(),
                label: spec.label.trim().to_owned(),
                parameters: spec.parameters.trim().to_owned(),
                embed: spec.embed,
                shape,
            },
            replacement,
        )?;
        let body = candidate.document().macro_body(id).ok_or(STALE)?;
        // Generated block drawings are cached by name. Do not retain every
        // intermediate name typed into the dialog in the editor cache.
        let preview = if body.macro_interface().is_some_and(|i| i.device.is_none()) {
            Self::resolve_preview(&mut SymbolLibrary::at(None), body.clone())?
        } else {
            self.preview_macro_body(body.clone())?
        };
        Ok((candidate, preview))
    }

    pub(crate) fn preview_macro_properties(&mut self, spec: &Spec) -> Result<ModelPreview, String> {
        self.properties_candidate(spec).map(|(_, preview)| preview)
    }

    pub(crate) fn commit_macro_properties(&mut self, spec: &Spec) -> Result<Snapshot, String> {
        let (candidate, _) = self.properties_candidate(spec)?;
        let snapshot = self.accept_sheet(candidate, false)?;
        self.wizard = None;
        Ok(snapshot)
    }
}
