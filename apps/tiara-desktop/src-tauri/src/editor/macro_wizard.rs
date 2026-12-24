//! Source files, electrical identity and pending placement stay with the owning editor.
use super::{Editor, ModelPreview, Snapshot, context::DocumentContext, output_path};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tiara_circuit::{
    macro_interface::{Interface, PinBinding, Source},
    schematic_document::{Document, Point},
    symbol_library::DEFAULT_LIBRARY,
};
use tiara_core::macro_file::{self, Macro};
use tiara_core::macro_wizard::{MacroSource, source_page_complete};
use tiara_format_ports::ImportMapper;
use tiara_format_spice_library::{self as library, mapper::Signatures};

#[path = "block_wizard.rs"]
pub mod block;
pub mod ibis;
pub mod linked;
#[cfg(test)]
#[path = "macro_wizard/linked_tests.rs"]
pub mod linked_tests;

const STALE: &str = "The schematic or macro selection changed. Choose the macro again.";
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    name: String,
    terminals: Vec<String>,
    optional_terminals: Vec<(String, String)>,
    defaults: String,
    line: usize,
    end_line: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    token: String,
    file: String,
    text: String,
    choices: Vec<Choice>,
    can_embed: bool,
    schematic: bool,
}

#[derive(Debug, Serialize)]
pub struct Shape {
    device: String,
    pins: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    token: String,
    choice: usize,
    pub name: String,
    embed: bool,
    device: Option<String>,
    pins: Vec<PinBinding>,
}

#[derive(Debug)]
pub struct Session {
    token: String,
    context: DocumentContext,
    stage: Stage,
}

#[derive(Debug)]
enum Stage {
    Block,
    SymbolEdit(tiara_circuit::schematic_document::Id),
    Wizard(Loaded),
    Ibis(Box<ibis::Loaded>),
    Placement {
        body: Document,
        // A linked wizard source or the .tsm selected for insertion.
        check: Option<Capture>,
    },
}

impl Session {
    fn source(&self) -> Result<&Loaded, String> {
        match &self.stage {
            Stage::Wizard(source) => Ok(source),
            Stage::Ibis(_) | Stage::Block | Stage::SymbolEdit(_) | Stage::Placement { .. } => {
                Err(STALE.into())
            }
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Placement {
    token: String,
    preview: ModelPreview,
}

pub struct SavedMacro {
    file: Capture,
    body: Document,
}

#[derive(Debug, Clone)]
struct Capture {
    path: PathBuf,
    bytes: Vec<u8>,
    limit: usize,
}

#[derive(Debug)]
pub struct Loaded {
    file: Capture,
    choices: Vec<Choice>,
    schematic: Option<Document>,
}

fn read_bytes(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let file =
        std::fs::File::open(path).map_err(|why| format!("Cannot open the macro source. {why}"))?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Choose a local file.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err(format!(
            "This macro file exceeds the {} MiB limit.",
            limit / (1024 * 1024)
        ));
    }
    Ok(bytes)
}

impl Capture {
    fn read(path: &Path, limit: usize) -> Result<Self, String> {
        Ok(Self {
            path: path.to_owned(),
            bytes: read_bytes(path, limit)?,
            limit,
        })
    }

    fn verify(&self) -> Result<(), String> {
        if self.bytes != read_bytes(&self.path, self.limit)? {
            return Err("The macro source changed. Browse to it again.".into());
        }
        Ok(())
    }
}

impl SavedMacro {
    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        if !super::has_extension(path, macro_file::EXTENSION) {
            return Err("Choose a TIARA macro (.tsm).".into());
        }
        // An embedded library may expand during JSON escaping.
        let file = Capture::read(path, 64 * 1024 * 1024)?;
        let saved = macro_file::decode(&file.bytes).map_err(|why| match why {
            macro_file::Error::NotAMacro => {
                "Choose a valid TIARA macro. Original TINA binary macros are unsupported."
                    .to_string()
            }
            _ => why.to_string(),
        })?;
        let body = saved.circuit;
        let interface = body.macro_interface().ok_or(
            "This draft has no saved terminal mapping. Use Tools > New Macro Wizard first.",
        )?;
        if (!saved.name.is_empty() && saved.name != interface.name)
            || (!saved.label.is_empty() && saved.label != "U")
        {
            return Err("The macro name or designator does not match the saved interface.".into());
        }
        // Never follow a library path supplied by an imported document.
        if let Source::Spice {
            defaults, embedded, ..
        } = &interface.source
        {
            if saved.parameters != *defaults {
                return Err("The macro parameters differ from its SPICE defaults.".into());
            }
            if let Some(text) = embedded {
                let records = library::decode(text.as_bytes()).map_err(|e| e.to_string())?;
                let signatures = Signatures.to_model(&records).map_err(|e| e.to_string())?;
                if !signatures.iter().any(|item| interface.matches_spice(item)) {
                    return Err(
                        "The embedded SPICE declaration differs from the saved macro interface."
                            .into(),
                    );
                }
            }
        }
        Ok(Self { file, body })
    }
}

impl Loaded {
    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        let file = Capture::read(path, library::MAX_BYTES)?;
        let bytes = &file.bytes;
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let (choices, schematic) = match ext.as_str() {
            "tsm" => {
                let draft = macro_file::decode(bytes).map_err(|e| e.to_string())?;
                let ports = draft.circuit.macro_ports();
                if ports.is_empty() {
                    return Err("The draft has no Macro Pin components. Label each external terminal with a Macro Pin.".into());
                }
                let name = if draft.name.trim().is_empty() {
                    path.file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                } else {
                    draft.name
                };
                (
                    vec![Choice {
                        name,
                        terminals: ports.into_iter().map(|(_, label)| label).collect(),
                        optional_terminals: Vec::new(),
                        defaults: draft.parameters,
                        line: 0,
                        end_line: 0,
                    }],
                    Some(draft.circuit),
                )
            }
            "lib" | "mod" | "cir" | "sp" | "spice" | "sub" => {
                let records = library::decode(bytes).map_err(|e| e.to_string())?;
                let signatures = Signatures.to_model(&records).map_err(|e| e.to_string())?;
                let choices = signatures
                    .into_iter()
                    .zip(records)
                    .map(|(item, record)| Choice {
                        name: item.name,
                        terminals: item.terminals,
                        optional_terminals: item.optional_terminals,
                        defaults: item.defaults,
                        line: record.line,
                        end_line: record.end_line,
                    })
                    .collect();
                (choices, None)
            }
            _ => {
                return Err(
                    "Choose a SPICE library, SPICE deck or TIARA schematic draft (.tsm).".into(),
                );
            }
        };
        if choices.is_empty() {
            return Err(
                "No top-level .SUBCKT declarations were found. Choose another source.".into(),
            );
        }
        Ok(Self {
            file,
            choices,
            schematic,
        })
    }

    fn definition(&self, spec: &Spec) -> Result<Macro, String> {
        if !source_page_complete(
            &spec.name,
            MacroSource::FromFile,
            &self.file.path.to_string_lossy(),
        ) || spec
            .name
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || r#"<>:"/\|?*"#.contains(c))
        {
            return Err("Choose a file-safe macro name without spaces.".into());
        }
        let choice = self.choices.get(spec.choice).ok_or(STALE)?;
        let (body, source) = if let Some(inner) = &self.schematic {
            let ports = inner.macro_ports().into_iter().map(|(id, _)| id).collect();
            (inner.clone(), Source::Schematic { ports })
        } else {
            let embedded = if spec.embed {
                Some(Arc::from(
                    str::from_utf8(&self.file.bytes)
                        .map_err(|_| "Only UTF-8 models can be embedded.")?,
                ))
            } else {
                None
            };
            (
                Document::default(),
                Source::Spice {
                    library: self.file.path.clone(),
                    link: (!spec.embed).then(|| tiara_circuit::macro_interface::SpiceLink {
                        optional_terminals: choice.optional_terminals.clone(),
                        snapshot: None,
                    }),
                    model: choice.name.clone(),
                    defaults: choice.defaults.clone(),
                    embedded,
                },
            )
        };
        let interface = Interface {
            name: spec.name.clone(),
            source,
            terminals: choice.terminals.clone(),
            pins: spec.pins.clone(),
            device: spec.device.clone(),
            layout: None,
        };
        Ok(Macro {
            name: spec.name.clone(),
            label: "U".into(),
            parameters: choice.defaults.clone(),
            circuit: body.with_macro_interface(interface)?,
        })
    }
}

pub struct Origin(DocumentContext);

impl Editor {
    pub(crate) fn wizard_context(&self, owner: &str) -> Result<Origin, String> {
        if owner != self.interactive_owner() {
            return Err(STALE.into());
        }
        if self.native_file {
            return Err("Place macros on a TIARA draft sheet.".into());
        }
        Ok(Origin(DocumentContext::capture(self)))
    }

    pub(crate) fn start_insert_macro(
        &mut self,
        Origin(context): Origin,
        saved: SavedMacro,
    ) -> Result<Placement, String> {
        if !context.is_current(self) {
            return Err(STALE.into());
        }
        let preview = self.preview_macro_body(saved.body.clone())?;
        let token = format!("insert-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        self.wizard = Some(Session {
            token: token.clone(),
            context,
            stage: Stage::Placement {
                body: saved.body,
                check: Some(saved.file),
            },
        });
        Ok(Placement { token, preview })
    }

    pub(crate) fn start_wizard(
        &mut self,
        Origin(context): Origin,
        loaded: Loaded,
    ) -> Result<Draft, String> {
        if !context.is_current(self) {
            return Err(STALE.into());
        }
        let token = format!("wizard-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let schematic = loaded.schematic.is_some();
        let draft = Draft {
            token: token.clone(),
            file: loaded.file.path.display().to_string(),
            text: if schematic {
                String::new()
            } else {
                String::from_utf8_lossy(&loaded.file.bytes).into_owned()
            },
            choices: loaded.choices.clone(),
            can_embed: schematic || str::from_utf8(&loaded.file.bytes).is_ok(),
            schematic,
        };
        self.wizard = Some(Session {
            token,
            context,
            stage: Stage::Wizard(loaded),
        });
        Ok(draft)
    }

    fn wizard_for(&self, token: &str) -> Result<&Session, String> {
        self.wizard
            .as_ref()
            .filter(|s| s.token == token && s.context.is_current(self))
            .ok_or_else(|| STALE.to_owned())
    }

    pub(crate) fn wizard_shapes(
        &mut self,
        token: &str,
        choice: usize,
    ) -> Result<Vec<Shape>, String> {
        let count = self
            .wizard_for(token)?
            .source()?
            .choices
            .get(choice)
            .ok_or(STALE)?
            .terminals
            .len();
        Ok(self
            .symbols
            .drawings_in(DEFAULT_LIBRARY)
            .iter()
            .filter(|(_, drawing)| drawing.pins.len() == count && !drawing.figures.is_empty())
            .filter_map(|(name, drawing)| {
                let pins: Vec<_> = drawing.pins.iter().map(|p| p.name.clone()).collect();
                let mut unique = std::collections::BTreeSet::new();
                pins.iter()
                    .all(|p| !p.trim().is_empty() && unique.insert(p.to_ascii_lowercase()))
                    .then(|| Shape {
                        device: name.clone(),
                        pins,
                    })
            })
            .collect())
    }

    pub(crate) fn wizard_preview(&mut self, spec: &Spec) -> Result<ModelPreview, String> {
        let body = self
            .wizard_for(&spec.token)?
            .source()?
            .definition(spec)?
            .circuit;
        self.preview_macro_body(body)
    }

    pub(crate) fn save_wizard(&mut self, spec: &Spec, path: &Path) -> Result<ModelPreview, String> {
        let session = self.wizard_for(&spec.token)?;
        let source = session.source()?;
        source.file.verify()?;
        if !super::has_extension(path, "tsm")
            || output_path::same_destination(&source.file.path, path)?
        {
            return Err("Save the macro to a separate .tsm file.".into());
        }
        self.protect_output_path(path)?;
        let what = source.definition(spec)?;
        let check = if !spec.embed && source.schematic.is_none() {
            Some(source.file.clone())
        } else {
            None
        };
        let preview = self.preview_macro_body(what.circuit.clone())?;
        macro_file::write(path, &what).map_err(|e| e.to_string())?;
        self.wizard.as_mut().ok_or(STALE)?.stage = Stage::Placement {
            body: what.circuit,
            check,
        };
        Ok(preview)
    }

    pub(crate) fn place_wizard(&mut self, token: &str, at: Point) -> Result<Snapshot, String> {
        let session = self.wizard_for(token)?;
        let Stage::Placement { body, check } = &session.stage else {
            return Err(STALE.into());
        };
        if let Some(file) = check {
            file.verify()?;
        }
        let snapshot = self.place_macro_body(body.clone(), at)?;
        self.wizard = None;
        Ok(snapshot)
    }

    pub(super) fn discard_wizard(&mut self, token: &str) {
        if self.wizard.as_ref().is_some_and(|s| s.token == token) {
            self.wizard = None;
        }
    }
}

#[cfg(test)]
#[path = "macro_wizard_tests.rs"]
mod tests;
