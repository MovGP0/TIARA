//! The `WebView` can select a layer by index. Only the native dialog supplies a
//! destination, and only the active preview supplies geometry.
use super::{Gerber, Layer};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tiara_format_ports::Export;

const STALE: &str = "This artwork preview is no longer open.";
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, serde::Serialize)]
pub struct Preview {
    pub(super) session: String,
    layers: Arc<[Layer]>,
}

#[derive(Default)]
struct Current {
    preview: Option<Preview>,
    exporting: bool,
}

#[derive(Clone, Default)]
pub struct Store(Arc<Mutex<Current>>);

impl Store {
    fn lock(&self) -> Result<MutexGuard<'_, Current>, String> {
        self.0
            .lock()
            .map_err(|_| "Cannot access artwork preview.".into())
    }

    pub(super) fn open(&self, layers: Vec<Layer>) -> Result<Preview, String> {
        let preview = Preview {
            session: format!("fabrication-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            layers: layers.into(),
        };
        let mut current = self.lock()?;
        current.preview = Some(preview.clone());
        current.exporting = false;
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

    pub(super) fn reserve(&self, session: &str, index: usize) -> Result<Save, String> {
        let mut current = self.lock()?;
        let preview = current
            .preview
            .as_ref()
            .filter(|p| p.session == session)
            .ok_or(STALE)?;
        if index >= preview.layers.len() {
            return Err("Select an open layer to export.".into());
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
        let current = self.store.lock()?;
        if current
            .preview
            .as_ref()
            .is_none_or(|p| p.session != self.preview.session)
        {
            return Err(STALE.into());
        }
        let exists = path.try_exists().map_err(|why| why.to_string())?;
        for layer in self.preview.layers.iter() {
            if path == layer.source
                || (exists
                    && same_file::is_same_file(&layer.source, path)
                        .map_err(|why| format!("Cannot verify the original file. {why}"))?)
            {
                return Err("Choose a different file. This is an open artwork source.".into());
            }
        }
        tiara_formats::atomic_file::write(path, &bytes)
            .map_err(|why| format!("Cannot save Gerber artwork. {why}"))?;
        drop(current);
        Ok(path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned())
    }
}
