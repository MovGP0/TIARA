//! Editable fabrication previews. No circuit or input file is replaced.

mod bundle;
mod files;
mod session;
use session::{Drawing, LayerText};
pub use session::{Preview, Store};
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiara_artwork::{Artwork, LayerKind, LayerPolarity, LayerSource};
use tiara_format_excellon::{Excellon, FORMAT as DRILL};
use tiara_format_fabrication_archive::{
    FORMAT as ZIP, FabricationArchive, MAX_BYTES as ARCHIVE_LIMIT,
};
use tiara_format_gerber::{FORMAT as GERBER, Gerber, MAX_BYTES};
use tiara_format_gerber_job::{FORMAT as JOB, GerberJob, MAX_BYTES as JOB_LIMIT};
use tiara_format_ports::{Format, Import};

const MAX_LAYERS: usize = 16;

#[derive(Clone, Debug, serde::Serialize)]
pub struct Layer {
    #[serde(skip)]
    source: PathBuf,
    #[serde(skip)]
    text: Arc<str>,
    #[serde(skip)]
    revision: u32,
    name: String,
    kind: LayerKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    function: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    polarity: Option<LayerPolarity>,
    geometry: Arc<Artwork>,
}

#[derive(Default)]
struct Loaded {
    layers: Vec<Layer>,
    job: Option<Job>,
}

#[derive(Clone, serde::Serialize)]
struct Job {
    #[serde(skip)]
    path: PathBuf,
    #[serde(rename = "jobText")]
    text: Arc<str>,
}

fn original(bytes: &[u8]) -> Result<Arc<str>, String> {
    std::str::from_utf8(bytes)
        .map(Arc::from)
        .map_err(|why| format!("Expected UTF-8 text. {why}"))
}

fn parse(kind: LayerKind, bytes: &[u8]) -> Result<Artwork, String> {
    match kind {
        LayerKind::Drill => Excellon.import(bytes).map_err(|why| why.to_string()),
        LayerKind::Artwork => Gerber.import(bytes).map_err(|why| why.to_string()),
    }
}

fn matches(path: &Path, format: Format) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            format
                .extensions
                .iter()
                .any(|candidate| ext.eq_ignore_ascii_case(candidate))
        })
}

struct Source {
    path: PathBuf,
    name: String,
    kind: Option<LayerKind>,
    function: Option<String>,
    polarity: Option<LayerPolarity>,
}

fn check_count(count: usize) -> Result<(), String> {
    if (1..=MAX_LAYERS).contains(&count) {
        Ok(())
    } else {
        Err(format!("Open between 1 and {MAX_LAYERS} layers together."))
    }
}

fn sources(paths: Vec<PathBuf>) -> Result<(Vec<Source>, Option<Job>), String> {
    check_count(paths.len())?;
    if let Some(job_path) = paths.iter().find(|p| matches(p, JOB)) {
        if paths.len() != 1 {
            return Err(
                "Open one Gerber job on its own, or select individual layers together.".into(),
            );
        }
        let bytes = files::read(job_path, JOB_LIMIT)?;
        let job = GerberJob
            .import(&bytes)
            .map_err(|why| format!("Cannot read Gerber job. {why}"))?;
        check_count(job.layers.len())?;
        let root = job_path
            .parent()
            .ok_or("Missing job folder.")?
            .canonicalize()
            .map_err(|why| format!("Cannot open the job folder. {why}"))?;
        let listed = job
            .layers
            .into_iter()
            .map(|layer| {
                let path = files::job_file(&root, &layer.path)?;
                Source::listed(path, layer)
            })
            .collect::<Result<_, String>>()?;
        return Ok((
            listed,
            Some(Job {
                path: job_path.clone(),
                text: original(&bytes)?,
            }),
        ));
    }
    let loose = paths
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            Source::loose(path, name)
        })
        .collect();
    Ok((loose, None))
}

impl Source {
    const fn loose(path: PathBuf, name: String) -> Self {
        Self {
            path,
            name,
            kind: None,
            function: None,
            polarity: None,
        }
    }

    fn listed(path: PathBuf, layer: LayerSource) -> Result<Self, String> {
        if matches(Path::new(&layer.path), JOB) || matches(Path::new(&layer.path), ZIP) {
            return Err("A fabrication job cannot contain another job or archive.".into());
        }
        Ok(Self {
            path,
            name: layer.path,
            kind: layer.kind,
            function: layer.function,
            polarity: layer.polarity,
        })
    }

    fn decode(self, bytes: &[u8]) -> Result<Layer, String> {
        let Self {
            path,
            name,
            kind,
            function,
            polarity,
        } = self;
        let kind = kind.unwrap_or_else(|| {
            if matches(Path::new(&name), DRILL) {
                LayerKind::Drill
            } else {
                LayerKind::Artwork
            }
        });
        let geometry = parse(kind, bytes).map_err(|why| format!("{name}: {why}"))?;
        Ok(Layer {
            source: path,
            text: original(bytes)?,
            revision: 0,
            name,
            kind,
            function,
            polarity,
            geometry: Arc::new(geometry),
        })
    }
}

fn load(paths: Vec<PathBuf>) -> Result<Loaded, String> {
    if let Some(path) = paths.iter().find(|p| matches(p, ZIP)) {
        if paths.len() != 1 {
            return Err("Open one fabrication ZIP on its own.".into());
        }
        let bytes = files::read(path, ARCHIVE_LIMIT)?;
        let bundle = FabricationArchive
            .import(&bytes)
            .map_err(|why| format!("Cannot read fabrication ZIP. {why}"))?;
        return bundle::layers(path, &bundle);
    }
    let mut seen = HashSet::new();
    let (sources, job) = sources(paths)?;
    let layers = sources
        .into_iter()
        .map(|source| {
            let bytes = files::read(&source.path, MAX_BYTES)?;
            let identity = same_file::Handle::from_path(&source.path)
                .map_err(|why| format!("{}: {why}", source.name))?;
            if !seen.insert(identity) {
                return Err(format!("Layer included twice: {}", source.name));
            }
            source.decode(&bytes)
        })
        .collect::<Result<_, String>>()?;
    Ok(Loaded { layers, job })
}

#[tauri::command]
pub async fn open_gerber_layers(state: tauri::State<'_, Store>) -> Result<Option<Preview>, String> {
    let extensions = [
        GERBER.extensions,
        DRILL.extensions,
        JOB.extensions,
        ZIP.extensions,
    ]
    .concat();
    let Some(files) = rfd::AsyncFileDialog::new()
        .set_title("Open one ZIP or Gerber job, or select artwork and drill layers")
        .add_filter("Gerber, drill, job and ZIP files", &extensions)
        .add_filter(ZIP.name, ZIP.extensions)
        .add_filter(JOB.name, JOB.extensions)
        .add_filter(GERBER.name, GERBER.extensions)
        .add_filter(DRILL.name, DRILL.extensions)
        .pick_files()
        .await
    else {
        return Ok(None);
    };
    let layers = tauri::async_runtime::spawn_blocking(move || {
        load(
            files
                .into_iter()
                .map(|file| file.path().to_owned())
                .collect(),
        )
    })
    .await
    .map_err(|why| format!("Cannot load fabrication artwork. {why}"))??;
    state.open(layers).map(Some)
}

#[tauri::command]
pub fn close_gerber_layers(state: tauri::State<'_, Store>, session: String) -> Result<(), String> {
    state.close(&session)
}

#[tauri::command]
pub(super) fn set_gerber_dirty(
    state: tauri::State<'_, Store>,
    exiting: tauri::State<'_, super::ExitPending>,
    session: String,
    dirty: bool,
) -> Result<(), String> {
    state.set_dirty(&session, dirty, &exiting)
}

#[tauri::command(async)]
pub fn read_gerber_source(
    state: tauri::State<'_, Store>,
    session: String,
    index: usize,
) -> Result<LayerText, String> {
    state.read(&session, index)
}

#[tauri::command]
pub async fn update_gerber_source(
    state: tauri::State<'_, Store>,
    session: String,
    index: usize,
    revision: u32,
    text: String,
) -> Result<Drawing, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.update(&session, index, revision, text))
        .await
        .map_err(|why| format!("Cannot preview layer source. {why}"))?
}

#[tauri::command]
pub async fn save_gerber_source(
    state: tauri::State<'_, Store>,
    session: String,
    index: usize,
    revision: u32,
) -> Result<Option<String>, String> {
    let save = state.reserve(&session, index)?;
    let format = save.source_format(revision)?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Save a copy of the layer source")
        .set_file_name(save.source_name())
        .add_filter(format.name, format.extensions)
        .save_file()
        .await
    else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || save.write_source(file.path()).map(Some))
        .await
        .map_err(|why| format!("Cannot save layer source. {why}"))?
}

#[tauri::command]
pub async fn export_gerber_layer(
    state: tauri::State<'_, Store>,
    session: String,
    index: usize,
) -> Result<Option<String>, String> {
    let save = state.reserve(&session, index)?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Export plotted geometry as Gerber")
        .set_file_name(save.suggested_name())
        .add_filter("Gerber artwork", &["gbr"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || save.write(file.path()).map(Some))
        .await
        .map_err(|why| format!("Cannot export Gerber geometry. {why}"))?
}
