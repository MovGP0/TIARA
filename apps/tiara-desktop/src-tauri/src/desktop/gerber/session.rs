//! The `WebView` can select a layer by index. Only the native dialog supplies a
//! destination, and only the active preview supplies geometry.
use super::{
    Artwork, DRILL, Format, GERBER, Gerber, Job, Layer, LayerKind, Loaded, matches, parse,
};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tiara_format_ports::Export;

const STALE: &str = "This artwork preview is no longer open.";
const CHANGED: &str = "The layer changed. Read the current source before trying again.";
const MISSING: &str = "Select an open layer.";
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, serde::Serialize)]
pub struct Preview {
    pub(super) session: String,
    layers: Arc<[Layer]>,
    #[serde(flatten)]
    job: Option<Job>,
}

#[derive(serde::Serialize)]
pub struct LayerText {
    pub(super) text: Arc<str>,
    pub(super) revision: u32,
}

#[derive(serde::Serialize)]
pub struct Drawing {
    pub(super) geometry: Arc<Artwork>,
    pub(super) revision: u32,
}

#[derive(Default)]
pub(in crate::desktop) struct Current {
    preview: Option<Preview>,
    exporting: bool,
    pub(in crate::desktop) dirty: bool,
}

impl Current {
    fn preview(&self, session: &str) -> Result<&Preview, String> {
        self.preview
            .as_ref()
            .filter(|p| p.session == session)
            .ok_or_else(|| STALE.into())
    }

    fn layer(&self, session: &str, index: usize) -> Result<&Layer, String> {
        self.preview(session)?
            .layers
            .get(index)
            .ok_or_else(|| MISSING.into())
    }
}

impl Layer {
    const fn format(&self) -> Format {
        match self.kind {
            LayerKind::Drill => DRILL,
            LayerKind::Artwork => GERBER,
        }
    }

    fn check(&self, revision: u32) -> Result<(), String> {
        if self.revision != revision {
            return Err(CHANGED.into());
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct Store(Arc<Mutex<Current>>);

impl Store {
    pub(in crate::desktop) fn try_exit_lock(&self) -> Option<MutexGuard<'_, Current>> {
        self.0.try_lock().ok()
    }

    pub(super) fn set_dirty(
        &self,
        session: &str,
        dirty: bool,
        exiting: &crate::desktop::ExitPending,
    ) -> Result<(), String> {
        let mut current = self.lock()?;
        current.preview(session)?;
        if dirty && exiting.0.load(Ordering::Acquire) {
            return Err("TIARA is closing.".into());
        }
        current.dirty = dirty;
        drop(current);
        Ok(())
    }

    fn lock(&self) -> Result<MutexGuard<'_, Current>, String> {
        self.0
            .lock()
            .map_err(|_| "Cannot access artwork preview.".into())
    }

    pub(super) fn open(&self, loaded: Loaded) -> Result<Preview, String> {
        let preview = Preview {
            session: format!("fabrication-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            layers: loaded.layers.into(),
            job: loaded.job,
        };
        let mut current = self.lock()?;
        *current = Current {
            preview: Some(preview.clone()),
            ..Current::default()
        };
        drop(current);
        Ok(preview)
    }

    pub(super) fn close(&self, session: &str) -> Result<(), String> {
        let mut current = self.lock()?;
        if current
            .preview
            .as_ref()
            .is_some_and(|p| p.session == session)
        {
            *current = Current::default();
            drop(current);
        }
        Ok(())
    }

    pub(super) fn read(&self, session: &str, index: usize) -> Result<LayerText, String> {
        let current = self.lock()?;
        let layer = current.layer(session, index)?;
        let result = LayerText {
            text: layer.text.clone(),
            revision: layer.revision,
        };
        drop(current);
        Ok(result)
    }

    pub(super) fn update(
        &self,
        session: &str,
        index: usize,
        revision: u32,
        text: String,
    ) -> Result<Drawing, String> {
        let (kind, name) = {
            let current = self.lock()?;
            let layer = current.layer(session, index)?;
            layer.check(revision)?;
            let metadata = (layer.kind, layer.name.clone());
            drop(current);
            metadata
        };
        // Parsing can take time. Another edit or a new preview may win while it runs.
        let geometry =
            Arc::new(parse(kind, text.as_bytes()).map_err(|why| format!("{name}: {why}"))?);
        let text = Arc::from(text);
        let mut current = self.lock()?;
        let preview = current
            .preview
            .as_mut()
            .filter(|p| p.session == session)
            .ok_or(STALE)?;
        preview.layers.get(index).ok_or(MISSING)?.check(revision)?;
        let revision = revision.checked_add(1).ok_or("Too many layer edits.")?;
        let layer = &mut Arc::make_mut(&mut preview.layers)[index];
        layer.text = text;
        layer.geometry = geometry.clone();
        layer.revision = revision;
        drop(current);
        Ok(Drawing { geometry, revision })
    }

    pub(super) fn reserve(&self, session: &str, index: usize) -> Result<Save, String> {
        let mut current = self.lock()?;
        let preview = current.preview(session)?;
        if index >= preview.layers.len() {
            return Err(MISSING.into());
        }
        if current.exporting {
            return Err("A Gerber export is already in progress.".into());
        }
        let save = Save {
            store: self.clone(),
            preview: preview.clone(),
            index,
        };
        current.exporting = true;
        drop(current);
        Ok(save)
    }
}

/// A cancelled dialog also releases the reservation.
pub(super) struct Save {
    store: Store,
    preview: Preview,
    index: usize,
}

impl Drop for Save {
    fn drop(&mut self) {
        if let Ok(mut current) = self.store.lock()
            && current
                .preview
                .as_ref()
                .is_some_and(|p| p.session == self.preview.session)
        {
            current.exporting = false;
        }
    }
}

impl Save {
    pub(super) fn source_format(&self, revision: u32) -> Result<Format, String> {
        let layer = &self.preview.layers[self.index];
        layer.check(revision)?;
        Ok(layer.format())
    }

    pub(super) fn source_name(&self) -> String {
        let layer = &self.preview.layers[self.index];
        let name = Path::new(&layer.name);
        let stem = name.file_stem().and_then(|s| s.to_str()).unwrap_or("layer");
        let format = layer.format();
        let ext = name
            .extension()
            .and_then(|s| s.to_str())
            .filter(|_| matches(name, format))
            .unwrap_or(format.extensions[0]);
        format!("{stem}-edited.{ext}")
    }

    pub(super) fn write_source(&self, path: &Path) -> Result<String, String> {
        let layer = &self.preview.layers[self.index];
        let format = layer.format();
        if !matches(path, format) {
            return Err(format!(
                "Choose a {} destination ending in .{}.",
                format.name,
                format.extensions.join(", .")
            ));
        }
        self.write_copy(path, layer.text.as_bytes())
    }

    pub(super) fn suggested_name(&self) -> String {
        let stem = Path::new(&self.preview.layers[self.index].name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("layer");
        format!("{stem}-geometry.gbr")
    }

    pub(super) fn write(&self, path: &Path) -> Result<String, String> {
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gbr"))
        {
            return Err("Choose a destination ending in .gbr.".into());
        }
        let mut bytes = Vec::new();
        Gerber
            .export(&self.preview.layers[self.index].geometry, &mut bytes)
            .map_err(|why| format!("Cannot encode this layer. {why}"))?;
        self.write_copy(path, &bytes)
    }

    fn write_copy(&self, path: &Path, bytes: &[u8]) -> Result<String, String> {
        let current = self.store.lock()?;
        current
            .layer(&self.preview.session, self.index)?
            .check(self.preview.layers[self.index].revision)?;
        let exists = path.try_exists().map_err(|why| why.to_string())?;
        let inputs = self
            .preview
            .layers
            .iter()
            .map(|layer| &layer.source)
            .chain(self.preview.job.iter().map(|job| &job.path));
        for input in inputs {
            if path == input
                || (exists
                    && same_file::is_same_file(input, path)
                        .map_err(|why| format!("Cannot verify the original file. {why}"))?)
            {
                return Err("Choose a different file. This is an open artwork source.".into());
            }
        }
        tiara_formats::atomic_file::write(path, bytes)
            .map_err(|why| format!("Cannot save fabrication file. {why}"))?;
        drop(current);
        Ok(path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned())
    }
}

impl Store {
    pub(in crate::desktop) fn check_dock_session(&self, session: &str) -> Result<(), String> {
        if self
            .lock()?
            .preview
            .as_ref()
            .is_some_and(|p| p.session == session)
        {
            Ok(())
        } else {
            Err(STALE.into())
        }
    }

    #[cfg(all(test, feature = "ipc-tests"))]
    pub(in crate::desktop) fn dock_test_session(&self) -> Result<String, String> {
        Ok(self.open(Loaded::default())?.session)
    }
}
