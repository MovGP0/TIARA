//! Each immutable recovery file contains a small, checked JSON header and
//! the original codec's bytes. A partially written tempfile is never listed.
//! Only private files with a matching content ID participate in rotation.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tempfile::NamedTempFile;

mod session;
use session::Session;
#[cfg(test)]
mod tests;

const MAGIC: &[u8; 8] = b"TIARAAS1";
const HEADER_LIMIT: usize = 256 * 1024;
const DATA_LIMIT: usize = 256 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Schematic,
    Board,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    name: String,
    source: String,
    kind: Kind,
    saved_at: u64,
    pub interrupted: bool,
}

#[derive(Serialize, Deserialize)]
struct Header {
    source: PathBuf,
    session: String,
    saved_at: u64,
    size: usize,
    digest: String,
}

impl Header {
    fn kind(&self) -> Option<Kind> {
        match self
            .source
            .extension()?
            .to_str()?
            .to_ascii_lowercase()
            .as_str()
        {
            "tsc" | "tsm" => Some(Kind::Schematic),
            "tiara-pcb" => Some(Kind::Board),
            _ => None,
        }
    }
}

struct Record {
    id: String,
    header: Header,
}

fn checksum(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn path(root: &Path, id: &str) -> Result<PathBuf, String> {
    if id.len() != 64 || !id.bytes().all(|v| v.is_ascii_hexdigit()) {
        return Err("Invalid recovery ID.".into());
    }
    Ok(root.join(format!("{id}.tas")))
}

fn error(e: impl std::fmt::Display) -> String {
    format!("Autosave: {e}")
}

fn open(root: &Path, id: &str) -> Result<(Header, File), String> {
    let file = path(root, id)?;
    let bad = "The autosave is incomplete or damaged.";
    if !file.symlink_metadata().map_err(error)?.is_file() {
        return Err(bad.into());
    }
    let mut input = File::open(file).map_err(error)?;
    let mut prefix = [0; 12];
    input.read_exact(&mut prefix).map_err(error)?;
    let length = u32::from_le_bytes(prefix[8..].try_into().map_err(error)?) as usize;
    if &prefix[..8] != MAGIC || length > HEADER_LIMIT {
        return Err(bad.into());
    }
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes).map_err(error)?;
    if checksum(&bytes) != id {
        return Err(bad.into());
    }
    let header: Header = serde_json::from_slice(&bytes).map_err(error)?;
    if header.size == 0
        || header.saved_at > 8_640_000_000_000_000
        || header.size > DATA_LIMIT
        || header.kind().is_none()
        || !session::valid(&header.session)
        || input.metadata().map_err(error)?.len() != (prefix.len() + length + header.size) as u64
    {
        return Err(bad.into());
    }
    Ok((header, input))
}

fn list(root: &Path) -> Result<Vec<Record>, String> {
    let mut records = Vec::new();
    let files = match fs::read_dir(root) {
        Ok(files) => files,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(records),
        Err(e) => return Err(error(e)),
    };
    for file in files {
        let name = file.map_err(error)?.file_name();
        if let Some(id) = name.to_str().and_then(|s| s.strip_suffix(".tas"))
            && let Ok((header, _)) = open(root, id)
        {
            records.push(Record {
                id: id.into(),
                header,
            });
        }
    }
    records.sort_unstable_by_key(|r| std::cmp::Reverse(r.header.saved_at));
    Ok(records)
}

pub(super) struct History {
    root: PathBuf,
    session: Session,
}

impl History {
    pub(super) fn new(root: PathBuf) -> Self {
        Self {
            root,
            session: Session::default(),
        }
    }

    pub(super) fn entries(&mut self) -> Result<Vec<Entry>, String> {
        let mut entries = Vec::new();
        let mut owners = std::collections::BTreeMap::new();
        for Record { id, header } in list(&self.root)? {
            let interrupted = *owners
                .entry(header.session.clone())
                .or_insert_with(|| self.session.interrupted(&self.root, &header.session));
            let kind = header.kind().ok_or("Unknown recovery format.")?;
            entries.push(Entry {
                id,
                name: header
                    .source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                source: header.source.to_string_lossy().into_owned(),
                kind,
                saved_at: header.saved_at,
                interrupted,
            });
        }
        Ok(entries)
    }

    pub(super) fn read(&self, id: &str) -> Result<(Kind, PathBuf, Vec<u8>), String> {
        let (header, file) = open(&self.root, id)?;
        let mut data = Vec::with_capacity(header.size);
        file.take(header.size as u64)
            .read_to_end(&mut data)
            .map_err(error)?;
        if data.len() != header.size || checksum(&data) != header.digest {
            return Err("Damaged autosave. Choose an earlier version.".into());
        }
        Ok((
            header.kind().ok_or("Unknown recovery format.")?,
            header.source,
            data,
        ))
    }

    pub(super) fn finish(&mut self) {
        self.session.finish(&self.root);
    }

    pub(super) fn save(&mut self, source: &Path, data: &[u8], depth: usize) -> Result<(), String> {
        if data.is_empty() || data.len() > DATA_LIMIT || depth == 0 {
            return Err(
                "Autosave requires a nonempty file up to 256 MiB and positive history depth."
                    .into(),
            );
        }
        fs::create_dir_all(&self.root).map_err(error)?;
        let session = self.session.start(&self.root)?;
        let previous: Vec<_> = list(&self.root)?
            .into_iter()
            // A second running instance (or a crashed one awaiting review)
            // may have independent edits to this exact same file.
            .filter(|r| {
                r.header.source == source
                    && (r.header.session == session
                        || matches!(self.root.join(&r.header.session).try_exists(), Ok(false)))
            })
            .collect();
        let digest = checksum(data);
        let same = previous.first().is_some_and(|r| {
            r.header.session == session && r.header.digest == digest && self.read(&r.id).is_ok()
        });
        if !same {
            let time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(error)?;
            let saved_at = u64::try_from(time.as_millis()).map_err(error)?.max(
                previous
                    .first()
                    .map_or(0, |r| r.header.saved_at.saturating_add(1)),
            );
            let header = Header {
                source: source.into(),
                session,
                saved_at,
                size: data.len(),
                digest,
            };
            self.publish(&header, data)?;
        }
        // Never retire a generation before a complete replacement exists.
        for record in previous.iter().skip(if same { depth } else { depth - 1 }) {
            if self.read(&record.id).is_ok() {
                fs::remove_file(path(&self.root, &record.id)?).map_err(error)?;
            }
        }
        Ok(())
    }

    fn publish(&self, header: &Header, data: &[u8]) -> Result<(), String> {
        let metadata = serde_json::to_vec(header).map_err(error)?;
        if metadata.len() > HEADER_LIMIT
            || header.kind().is_none()
            || header.saved_at > 8_640_000_000_000_000
        {
            return Err("Unsupported autosave source.".into());
        }
        let destination = path(&self.root, &checksum(&metadata))?;
        let mut file = NamedTempFile::new_in(&self.root).map_err(error)?;
        file.write_all(MAGIC).map_err(error)?;
        file.write_all(&u32::try_from(metadata.len()).map_err(error)?.to_le_bytes())
            .map_err(error)?;
        file.write_all(&metadata).map_err(error)?;
        file.write_all(data).map_err(error)?;
        file.as_file().sync_all().map_err(error)?;
        file.persist_noclobber(destination).map_err(error)?;
        Ok(())
    }
}
