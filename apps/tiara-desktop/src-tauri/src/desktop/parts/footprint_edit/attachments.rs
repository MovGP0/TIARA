//! File picker capabilities belong to one revision of one library item.
//! Store the encoded snapshot instead of a path. Numeric edits can reuse it
//! even when the file is moved before the user presses Apply.
use super::super::{models, resources};
use super::{
    Arc, BTreeMap, BTreeSet, Catalogue, Change, Geometry, Parsed, Path, Result, Serialize, Source,
    Store, error, files, read,
};
use tiara_format_kicad_embedded::{PreparedModel, is_embedded};
use tiara_parts::mesh::Mesh;

#[cfg(test)]
mod tests;

const MAX_PENDING: usize = 32;
const MAX_PENDING_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default)]
pub(in crate::desktop::parts) struct Pending {
    serial: u32,
    choices: BTreeMap<u32, Choice>,
}

struct Choice {
    id: usize,
    revision: usize,
    bytes: usize,
    model: Arc<PreparedModel>,
}

#[derive(Serialize)]
pub struct Selection {
    token: u32,
    path: String,
    bytes: usize,
}

impl Pending {
    fn check_budget(&self, bytes: usize) -> Result<()> {
        if self.choices.len() >= MAX_PENDING
            || self.choices.values().map(|c| c.bytes).sum::<usize>() + bytes > MAX_PENDING_BYTES
        {
            return Err(
                "Too many pending models. Apply or discard changes before attaching more.".into(),
            );
        }
        Ok(())
    }

    pub(super) fn clear_for(&mut self, id: usize) {
        self.choices.retain(|_, entry| entry.id != id);
    }

    fn selected(
        &self,
        id: usize,
        revision: usize,
        tokens: &[u32],
    ) -> Result<Vec<Arc<PreparedModel>>> {
        if tokens.len() > MAX_PENDING {
            return Err("Too many attachment tokens.".into());
        }
        let mut used = BTreeSet::new();
        tokens
            .iter()
            .map(|token| {
                let item = self
                    .choices
                    .get(token)
                    .filter(|entry| {
                        entry.id == id && entry.revision == revision && used.insert(token)
                    })
                    .ok_or("Unknown or expired model selection. Choose the file again.")?;
                Ok(Arc::clone(&item.model))
            })
            .collect()
    }
}

fn check(db: &Catalogue, id: usize, revision: usize) -> Result<()> {
    let source = db.source_for_edit(id)?;
    source.check(revision)?;
    if source.board() {
        return Err("Choose a library footprint to attach a model.".into());
    }
    Ok(())
}

fn choose(store: &Store, id: usize, revision: usize, path: &Path) -> Result<Selection> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !models::EXTENSIONS.contains(&ext.as_str()) {
        return Err("Choose a STEP, VRML, STL, SketchUp or X3D model.".into());
    }
    let stem = files::name(path)?;
    let data = read(path, models::MAX_BYTES)?;
    let bytes = data.len();
    let (token, name) = {
        let mut db = store.get()?;
        check(&db, id, revision)?;
        db.pending_models.check_budget(bytes)?;
        loop {
            let token = db
                .pending_models
                .serial
                .checked_add(1)
                .ok_or("Too many selections.")?;
            db.pending_models.serial = token;
            let name = files::export_name(&format!("{token}-{stem}"), &ext);
            if !db
                .item(id)?
                .resources
                .iter()
                .any(|r| r.name.eq_ignore_ascii_case(&name))
            {
                break (token, name);
            }
        }
    };
    let mesh = models::mesh(&ext, &data).map_err(|why| {
        format!(
            "Cannot attach this model. {}",
            why.to_string().chars().take(240).collect::<String>()
        )
    })?;
    if mesh.surfaces.iter().all(|s| s.triangles.is_empty()) {
        return Err("The model contains no usable surfaces.".into());
    }
    drop(mesh);
    let model = Arc::new(PreparedModel::new(&name, &data).map_err(error)?);
    let mut db = store.get()?;
    check(&db, id, revision)?;
    db.pending_models.check_budget(bytes)?;
    db.pending_models.choices.insert(
        token,
        Choice {
            id,
            revision,
            bytes,
            model,
        },
    );
    drop(db);
    Ok(Selection {
        token,
        path: format!("kicad-embed://{name}"),
        bytes,
    })
}

#[tauri::command]
pub async fn choose_footprint_model(
    store: tauri::State<'_, Store>,
    id: usize,
    revision: usize,
) -> Result<Option<Selection>> {
    check(&*store.get()?, id, revision)?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Attach a 3D model to this footprint")
        .add_filter("3D model", models::EXTENSIONS)
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    store
        .blocking(move |store| choose(store, id, revision, file.path()).map(Some))
        .await
}

#[tauri::command]
pub fn release_footprint_models(store: tauri::State<'_, Store>, tokens: Vec<u32>) -> Result<()> {
    let mut db = store.get()?;
    for token in tokens {
        db.pending_models.choices.remove(&token);
    }
    drop(db);
    Ok(())
}

pub(super) fn draft(
    store: &Store,
    id: usize,
    revision: usize,
    changes: &[Change],
    origin: Option<[f64; 2]>,
    tokens: &[u32],
) -> Result<(Source, Parsed, Geometry)> {
    let (source, selected) = {
        let db = store.get()?;
        let source = db.source_for_edit(id)?;
        source.check(revision)?;
        (
            source.clone(),
            db.pending_models.selected(id, revision, tokens)?,
        )
    };
    let result = source.replacement(revision, changes, origin, &selected)?;
    let parsed = &result.1;
    for model in &parsed.footprint.models {
        if is_embedded(&model.path) {
            resources::find(&parsed.attachments, &model.path, "model")?;
        }
    }
    Ok(result)
}

fn alignment(store: &Store, id: usize, parsed: &Parsed, model: usize) -> Result<Mesh> {
    let placement = parsed
        .footprint
        .models
        .get(model)
        .ok_or("Select a model on this footprint.")?;
    let path = store
        .get()?
        .resolve_model(id, &parsed.attachments, &placement.path)?;
    models::preview(&path, placement)
}

#[tauri::command]
pub async fn preview_footprint_alignment(
    store: tauri::State<'_, Store>,
    id: usize,
    revision: usize,
    changes: Vec<Change>,
    origin: Option<[f64; 2]>,
    attachments: Option<Vec<u32>>,
    model: usize,
) -> Result<Mesh> {
    store
        .blocking(move |store| {
            let (_, parsed, _) = draft(
                store,
                id,
                revision,
                &changes,
                origin,
                attachments.as_deref().unwrap_or_default(),
            )?;
            alignment(store, id, &parsed, model)
        })
        .await
}
