//! The OS releases a writer's lock on interruption. A normal shutdown
//! removes its marker, leaving the history available from the File menu.
use super::{File, Path, error, fs};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Session {
    marker: Option<(String, File)>,
    seen: BTreeSet<String>,
    closed: bool,
}

pub(super) fn valid(name: &str) -> bool {
    name.strip_prefix("session-")
        .and_then(|s| s.strip_suffix(".live"))
        .is_some_and(|s| s.len() == 16 && s.bytes().all(|v| v.is_ascii_alphanumeric()))
}

impl Session {
    pub(super) fn start(&mut self, root: &Path) -> Result<String, String> {
        if self.closed {
            return Err("TIARA is closing.".into());
        }
        if let Some((id, _)) = &self.marker {
            return Ok(id.clone());
        }
        let temporary = tempfile::Builder::new()
            .prefix("session-")
            .rand_bytes(16)
            .suffix(".live")
            .tempfile_in(root)
            .map_err(error)?;
        temporary.as_file().try_lock().map_err(error)?;
        let name = temporary
            .path()
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Missing autosave marker.")?
            .to_owned();
        let (file, _) = temporary.keep().map_err(error)?;
        self.marker = Some((name.clone(), file));
        Ok(name)
    }

    pub(super) fn interrupted(&mut self, root: &Path, name: &str) -> bool {
        if self.marker.as_ref().is_some_and(|(own, _)| own == name) {
            return false;
        }
        if valid(name)
            && let Ok(file) = File::options().read(true).write(true).open(root.join(name))
            && file.try_lock().is_ok()
        {
            self.seen.insert(name.to_owned());
            return true;
        }
        false
    }

    pub(super) fn finish(&mut self, root: &Path) {
        self.closed = true;
        if let Some((id, file)) = self.marker.take() {
            let _ = fs::remove_file(root.join(id));
            drop(file);
        }
        for id in std::mem::take(&mut self.seen) {
            let _ = fs::remove_file(root.join(id));
        }
    }
}
