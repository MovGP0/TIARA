//! PCB-only Component Wizard (mnPCBOnlyCompWizard). The saved component
//! belongs to a library, independently of any open schematic or undo stack.
use super::{
    Asset, ChangedLibrary, Component, Edit, Store, native::kicad, persistence::SymbolStore,
};
use crate::desktop::{EditorState, with_workspace};
use std::path::PathBuf;
use tiara_parts::{Field, LibrarySymbol, SymbolSource};

mod output;
#[cfg(all(test, feature = "ipc-tests"))]
mod tests;

#[derive(Clone, serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Request {
    shape: usize,
    footprint: Option<usize>,
    name: String,
    group: String,
    revision: Option<usize>,
    append_registry: bool,
}

impl Request {
    fn validate(&self) -> Result<(), String> {
        for (field, text) in [("component", &self.name), ("group", &self.group)] {
            if text.trim() != text
                || text.is_empty()
                || text.len() > 128
                || !text.is_ascii()
                || text.ends_with('.')
                || text.starts_with(['!', '$'])
                || text.chars().any(char::is_control)
                || text.contains([
                    '[', ']', ',', ';', '%', '/', '\\', ':', '*', '?', '"', '<', '>', '|',
                ])
            {
                return Err(format!(
                    "Choose a short printable {field} name without path or registry separators."
                ));
            }
        }
        Ok(())
    }

    fn destination(&self, db: &SymbolStore) -> Result<(), String> {
        if let Some(revision) = self.revision {
            if db.format(&self.group, revision)? != "kicad_sym" {
                return Err("Select an editable component group.".into());
            }
            if db.lookup(&self.group, &self.name)?.is_some() {
                return Err("This component already exists in the selected group.".into());
            }
        } else if db
            .libraries()?
            .iter()
            .any(|g| g.name.eq_ignore_ascii_case(&self.group))
        {
            return Err("This library name is already in use. Choose Existing group.".into());
        }
        Ok(())
    }

    fn component(&self, store: &Store) -> Result<Component, String> {
        let item = store.item(self.shape)?;
        let Asset::Symbol(mut part) = item.asset else {
            return Err("Select a DDB symbol.".into());
        };
        if !part.field("TINA Preview").is_empty() {
            return Err("This DDB shape cannot be drawn completely. Choose another shape.".into());
        }
        if let Some(footprint) = self.footprint {
            let comparison = store.compare(self.shape, footprint)?;
            if comparison.check.mapping.is_none() {
                return Err("Footprint pads do not match the DDB terminal numbers.".into());
            }
            let reference = format!("{}:{}", comparison.library, comparison.name);
            if store.get()?.footprint(&reference)? != footprint {
                return Err("The selected footprint changed.".into());
            }
            part.fields.push(Field {
                name: "Footprint".into(),
                value: reference,
            });
        }
        part.fields.push(Field {
            name: "TIARA.Shape".into(),
            value: format!("{}:{}", item.library, part.name),
        });
        self.name.clone_into(&mut part.name);
        for field in &mut part.fields {
            if field.name == "Value" {
                self.name.clone_into(&mut field.value);
            }
        }
        part.on_board = true;
        part.exclude_from_sim = true;
        Ok(part)
    }

    fn save(&self, store: &Store, paths: &output::Paths) -> Result<ChangedLibrary, String> {
        let _writer = store.writer()?;
        let db = store.symbols()?;
        self.destination(&db)?;
        let (version, device) = db.pcb_shape(self.shape)?;
        let bytes = tiara_circuit::pcb_only_macro::encode(&self.name, version, &device)?;
        let component = self.component(store)?;
        store.validate_symbol(&self.group, &component)?;
        // The native macro keeps its original DDB bytes. The local editable
        // copy must pass the same pin-by-pin readback as a KiCad conversion.
        let definition = kicad::encode(&component, &mut std::collections::BTreeSet::new())?;
        if tiara_format_kicad_symbol::Symbols::definition_name(&definition)? != self.name {
            return Err("Choose a name that can be used unchanged in the library.".into());
        }
        let id = paths.publish(&self.group, &self.name, &bytes, || {
            if let Some(revision) = self.revision {
                let edit = Edit {
                    action: "add".into(),
                    id: None,
                    fields: None,
                    name: None,
                    text: Some(definition),
                };
                let (_, id) = db.change(&self.group, revision, &edit, &mut |alias, part| {
                    store.validate_symbol(alias, part)
                })?;
                Ok(id)
            } else {
                let row = LibrarySymbol {
                    component,
                    source: SymbolSource::KiCad {
                        version: 20_241_209,
                        definition,
                    },
                    context: None,
                };
                db.create_pcb_group(&self.group, &paths.registry, row)
            }
        })?;
        Ok(ChangedLibrary {
            name: self.group.clone(),
            id,
        })
    }
}

async fn pick<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    name: &str,
    registry: bool,
) -> Option<PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<tests::Picker>() {
            return picker.choose();
        }
    }
    let dialog = rfd::AsyncFileDialog::new().set_parent(window);
    if registry {
        dialog
            .set_title("Add the component to an existing registry")
            .add_filter("TINA component registry", &["tcr"])
            .pick_file()
            .await
    } else {
        dialog
            .set_title("Save a new PCB-only macro")
            .set_file_name(format!("{name}.tsm"))
            .add_filter("TINA macro", &["tsm"])
            .save_file()
            .await
    }
    .map(|file| file.path().to_owned())
}

#[tauri::command]
pub(in crate::desktop) async fn save_pcb_component<R: tauri::Runtime>(
    window: tauri::Window<R>,
    store: tauri::State<'_, Store>,
    state: EditorState<'_>,
    request: Request,
) -> Result<Option<ChangedLibrary>, String> {
    request.validate()?;
    let Some(mut file) = pick(&window, &request.name, false).await else {
        return Ok(None);
    };
    if file.extension().is_none() {
        file.set_extension("tsm");
    }
    let registry = if request.append_registry {
        let Some(selected) = pick(&window, &request.name, true).await else {
            return Ok(None);
        };
        selected
    } else {
        file.with_extension("tcr")
    };
    let paths = output::Paths::new(file, registry, request.append_registry)?;
    with_workspace(&state, |workspace| {
        workspace.protect_output_path(&paths.file)?;
        workspace.protect_output_path(&paths.registry)
    })?;
    store
        .blocking(move |store| request.save(store, &paths))
        .await
        .map(Some)
}
