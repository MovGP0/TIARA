//! A template is a private file with a bounded JSON header and opaque circuit
//! bytes. Listing reads headers only. A rename replaces the whole file in one
//! operation. Handles combine an opaque file key with a header revision hash.
use super::{ExitPending, Ordering, Snapshot, Workspace, with_workspace};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;

const MAGIC: &[u8; 8] = b"TIARATP1";
const HEADER_LIMIT: usize = 2048;
const SIZE_LIMIT: usize = 16 * 1024 * 1024;
const MAX_TEMPLATES: usize = 4096;
const DAMAGED: &str = "The schematic template is damaged or incomplete.";
const STALE: &str = "This template was changed or removed. Refresh Templates and try again.";

pub(super) struct Store(pub(super) PathBuf);

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Action {
    List,
    Create { owner: String, name: String },
    Replace { id: String, owner: String },
    Rename { id: String, name: String },
    Remove { id: String },
    Stage { id: String, owner: String },
    Preview { id: String },
    Edit { id: String, owner: String },
    SaveChanges { id: String, owner: String },
}

#[derive(Serialize)]
pub(super) struct Reply {
    templates: Vec<Entry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    document: Option<Snapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    updated: Option<Entry>,
}

#[derive(Clone, Serialize)]
struct Entry {
    id: String,
    name: String,
    format: Format,
    parts: usize,
    wires: usize,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Format {
    Tsm,
    Tsc,
}

impl Format {
    fn of(payload: &[u8]) -> Result<Self, String> {
        if payload.starts_with(b"TSM\x01") {
            Ok(Self::Tsm)
        } else if payload.starts_with(b"TSC\x01") {
            Ok(Self::Tsc)
        } else {
            Err("Unsupported template format.".into())
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Header {
    key: String,
    revision: u64,
    name: String,
    format: Format,
    parts: usize,
    wires: usize,
    size: usize,
    digest: [u8; 32],
}

struct Record {
    id: String,
    header: Header,
}

fn error(e: impl std::fmt::Display) -> String {
    format!("Templates: {e}")
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && name.chars().count() <= 80
        && !name.chars().any(char::is_control)
}

fn name_for(records: &[Record], name: &str, except: Option<&str>) -> Result<String, String> {
    let name = name.trim();
    if !valid_name(name) {
        return Err(
            "Enter a template name of 1 to 80 characters without control characters.".into(),
        );
    }
    let folded = name.to_lowercase();
    if records
        .iter()
        .any(|r| Some(r.id.as_str()) != except && r.header.name.to_lowercase() == folded)
    {
        return Err("That template name is already in use.".into());
    }
    Ok(name.into())
}

fn key_valid(key: &str) -> bool {
    key.len() == 24 && key.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn open(path: &Path) -> Result<(Record, File), String> {
    let key = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| key_valid(s))
        .ok_or(DAMAGED)?;
    let meta = path.symlink_metadata().map_err(error)?;
    if !meta.is_file() || meta.len() > (SIZE_LIMIT + HEADER_LIMIT + 42) as u64 {
        return Err(DAMAGED.into());
    }
    let mut file = File::open(path).map_err(error)?;
    let mut prefix = [0; 42];
    file.read_exact(&mut prefix).map_err(error)?;
    let length = usize::from(u16::from_le_bytes([prefix[8], prefix[9]]));
    if &prefix[..8] != MAGIC || length > HEADER_LIMIT {
        return Err(DAMAGED.into());
    }
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes).map_err(error)?;
    let digest = Sha256::digest(&bytes);
    if digest[..] != prefix[10..] {
        return Err(DAMAGED.into());
    }
    let header: Header = serde_json::from_slice(&bytes).map_err(error)?;
    if header.key != key
        || !valid_name(&header.name)
        || header.parts < 2
        || header.size == 0
        || header.size > SIZE_LIMIT
        || meta.len() != (prefix.len() + length + header.size) as u64
    {
        return Err(DAMAGED.into());
    }
    Ok((
        Record {
            id: format!("{key}.{digest:x}"),
            header,
        },
        file,
    ))
}

impl Record {
    fn path(&self, root: &Path) -> PathBuf {
        root.join(format!("{}.ttpl", self.header.key))
    }

    fn read(&self, root: &Path) -> Result<Vec<u8>, String> {
        let (current, file) = open(&self.path(root))?;
        if current.id != self.id {
            return Err(STALE.into());
        }
        self.payload(file)
    }

    fn payload(&self, mut file: File) -> Result<Vec<u8>, String> {
        let mut data = vec![0; self.header.size];
        file.read_exact(&mut data).map_err(error)?;
        if <[u8; 32]>::from(Sha256::digest(&data)) != self.header.digest
            || Format::of(&data)? != self.header.format
        {
            return Err(DAMAGED.into());
        }
        Ok(data)
    }

    fn write(
        root: &Path,
        previous: Option<&Self>,
        name: String,
        (data, parts, wires): (Vec<u8>, usize, usize),
    ) -> Result<Self, String> {
        if data.is_empty() || data.len() > SIZE_LIMIT || parts < 2 {
            return Err(
                "A template needs at least two components and up to 16 MiB of circuit data.".into(),
            );
        }
        let mut temp = tempfile::Builder::new()
            .prefix("")
            .rand_bytes(24)
            .tempfile_in(root)
            .map_err(error)?;
        let (key, revision) = if let Some(record) = previous {
            (
                record.header.key.clone(),
                record.header.revision.checked_add(1).ok_or(DAMAGED)?,
            )
        } else {
            // Derive an opaque storage key without putting the user's name into a path.
            let key = temp
                .path()
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|s| key_valid(s))
                .ok_or("Could not generate template identity.")?
                .to_owned();
            (key, 0)
        };
        let header = Header {
            key,
            revision,
            name,
            format: Format::of(&data)?,
            parts,
            wires,
            size: data.len(),
            digest: Sha256::digest(&data).into(),
        };
        let bytes = serde_json::to_vec(&header).map_err(error)?;
        if bytes.len() > HEADER_LIMIT {
            return Err("Template metadata is too large.".into());
        }
        let digest = Sha256::digest(&bytes);
        temp.write_all(MAGIC).map_err(error)?;
        temp.write_all(&u16::try_from(bytes.len()).map_err(error)?.to_le_bytes())
            .map_err(error)?;
        temp.write_all(&digest).map_err(error)?;
        temp.write_all(&bytes).map_err(error)?;
        temp.write_all(&data).map_err(error)?;
        temp.as_file().sync_all().map_err(error)?;
        let record = Self {
            id: format!("{}.{digest:x}", header.key),
            header,
        };
        let destination = record.path(root);
        if previous.is_none() {
            temp.persist_noclobber(destination).map_err(error)?;
        } else {
            temp.persist(destination).map_err(error)?;
        }
        Ok(record)
    }
}

impl Store {
    fn load(&self) -> Result<Vec<Record>, String> {
        let mut records = Vec::new();
        for entry in fs::read_dir(&self.0).map_err(error)? {
            let path = entry.map_err(error)?.path();
            // An interrupted write or a broken header must not strand other templates.
            if path.extension().is_some_and(|ext| ext == "ttpl")
                && let Ok((record, _)) = open(&path)
            {
                if records.len() >= MAX_TEMPLATES {
                    return Err("The template directory contains more than 4096 templates.".into());
                }
                records.push(record);
            }
        }
        Ok(records)
    }

    // Read one immutable revision for thumbnails and independent sheet
    // copies. No directory scan or exclusive writer lock for these reads.
    fn read_revision(&self, id: &str) -> Result<(String, Vec<u8>), String> {
        let (key, _) = id
            .split_once('.')
            .filter(|(key, _)| key_valid(key))
            .ok_or(STALE)?;
        let (record, file) = open(&self.0.join(format!("{key}.ttpl"))).map_err(|_| STALE)?;
        if record.id != id {
            return Err(STALE.into());
        }
        let data = record.payload(file)?;
        Ok((record.header.name, data))
    }

    fn run<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        action: Action,
    ) -> Result<Reply, String> {
        let state = app.state::<Mutex<Workspace>>();
        let exiting = app.state::<ExitPending>();
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        if let Action::Preview { id } | Action::Edit { id, .. } = &action {
            let (name, data) = self.read_revision(id)?;
            let document = with_workspace(&state, |workspace| {
                if exiting.0.load(Ordering::Acquire) {
                    return Err("Complete the application close question first.".into());
                }
                if let Action::Edit { owner, .. } = &action {
                    workspace.edit_template(owner, &data, &name)
                } else {
                    workspace.preview_template(&data)
                }
            })?;
            return Ok(Reply {
                templates: Vec::new(),
                document: Some(document),
                updated: None,
            });
        }
        self.update_store(app, action)
    }

    fn update_store<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        action: Action,
    ) -> Result<Reply, String> {
        let state = app.state::<Mutex<Workspace>>();
        let exiting = app.state::<ExitPending>();
        fs::create_dir_all(&self.0).map_err(error)?;
        // Serialize name checks and replacement across concurrent TIARA processes.
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.0.join(".lock"))
            .map_err(error)?;
        lock.try_lock()
            .map_err(|_| "Templates are busy in another window. Try again.")?;
        let mut records = self.load()?;
        let index = |id: &str| records.iter().position(|r| r.id == id).ok_or(STALE);
        let mut document = None;
        let mut changed = None;
        let whole = matches!(action, Action::SaveChanges { .. });
        match action {
            Action::Preview { .. } | Action::Edit { .. } => unreachable!("read above"),
            Action::List => {}
            Action::Create { owner, name } => {
                if records.len() >= MAX_TEMPLATES {
                    return Err("Remove a template before saving more than 4096 templates.".into());
                }
                let name = name_for(&records, &name, None)?;
                let selection =
                    with_workspace(&state, |workspace| workspace.capture_template(&owner))?;
                records.push(Record::write(&self.0, None, name, selection)?);
            }
            Action::Replace { id, owner } | Action::SaveChanges { id, owner } => {
                let i = index(&id)?;
                let record = &records[i];
                record.read(&self.0)?;
                let selection = with_workspace(&state, |workspace| {
                    if whole {
                        workspace.capture_whole_template(&owner)
                    } else {
                        workspace.capture_template(&owner)
                    }
                })?;
                if whole && Format::of(&selection.0)? != record.header.format {
                    return Err("Save the edited template in its original schematic format.".into());
                }
                records[i] =
                    Record::write(&self.0, Some(record), record.header.name.clone(), selection)?;
                if whole {
                    changed = Some(i);
                }
            }
            Action::Rename { id, name } => {
                let i = index(&id)?;
                let name = name_for(&records, &name, Some(&id))?;
                let record = &records[i];
                let data = record.read(&self.0)?;
                records[i] = Record::write(
                    &self.0,
                    Some(record),
                    name,
                    (data, record.header.parts, record.header.wires),
                )?;
            }
            Action::Remove { id } => {
                let i = index(&id)?;
                let record = records.swap_remove(i);
                record.read(&self.0)?;
                fs::remove_file(record.path(&self.0)).map_err(error)?;
            }
            Action::Stage { id, owner } => {
                let data = records[index(&id)?].read(&self.0)?;
                document = Some(with_workspace(&state, |workspace| {
                    if exiting.0.load(Ordering::Acquire) {
                        return Err("Complete the application close question first.".into());
                    }
                    workspace.stage_template(&owner, &data)
                })?);
            }
        }
        drop(lock);
        let mut templates = records
            .into_iter()
            .map(|record| Entry {
                id: record.id,
                name: record.header.name,
                format: record.header.format,
                parts: record.header.parts,
                wires: record.header.wires,
            })
            .collect::<Vec<_>>();
        let updated = changed.map(|i| templates[i].clone());
        templates.sort_by_cached_key(|row| row.name.to_lowercase());
        Ok(Reply {
            templates,
            document,
            updated,
        })
    }
}

#[tauri::command]
pub(super) async fn schematic_templates<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    action: Action,
) -> Result<Reply, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Store>().run(&app, action))
        .await
        .map_err(error)?
}
