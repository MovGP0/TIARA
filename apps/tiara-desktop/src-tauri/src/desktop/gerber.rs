//! File selection and read-only fabrication preview. No circuit is replaced.

mod files;
mod session;
pub use session::{Preview, Store};
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tiara_artwork::{Artwork, LayerKind, LayerPolarity};
use tiara_format_excellon::{Excellon, FORMAT as DRILL};
use tiara_format_gerber::{FORMAT as GERBER, Gerber, MAX_BYTES};
use tiara_format_gerber_job::{FORMAT as JOB, GerberJob, MAX_BYTES as JOB_LIMIT};
use tiara_format_ports::{Format, Import};

const MAX_LAYERS: usize = 16;

#[derive(Debug, serde::Serialize)]
pub struct Layer {
    #[serde(skip)]
    source: PathBuf,
    name: String,
    kind: LayerKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    function: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    polarity: Option<LayerPolarity>,
    geometry: Artwork,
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

fn sources(paths: Vec<PathBuf>) -> Result<Vec<Source>, String> {
    check_count(paths.len())?;
    if let Some(job_path) = paths.iter().find(|p| matches(p, JOB)) {
        if paths.len() != 1 {
            return Err(
                "Open one Gerber job on its own, or select individual layers together.".into(),
            );
        }
        let job = GerberJob
            .import(&files::read(job_path, JOB_LIMIT)?)
            .map_err(|why| format!("Cannot read Gerber job. {why}"))?;
        check_count(job.layers.len())?;
        let root = job_path
            .parent()
            .ok_or("Missing job folder.")?
            .canonicalize()
            .map_err(|why| format!("Cannot open the job folder. {why}"))?;
        return job
            .layers
            .into_iter()
            .map(|layer| {
                let path = files::job_file(&root, &layer.path)?;
                if matches(&path, JOB) {
                    return Err("A fabrication job cannot contain another job.".into());
                }
                Ok(Source {
                    path,
                    name: layer.path,
                    kind: layer.kind,
                    function: layer.function,
                    polarity: layer.polarity,
                })
            })
            .collect();
    }
    Ok(paths
        .into_iter()
        .map(|path| Source {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            path,
            kind: None,
            function: None,
            polarity: None,
        })
        .collect())
}

fn load(paths: Vec<PathBuf>) -> Result<Vec<Layer>, String> {
    let mut seen = HashSet::new();
    sources(paths)?
        .into_iter()
        .map(|source| {
            let Source {
                path,
                name,
                kind,
                function,
                polarity,
            } = source;
            let kind = kind.unwrap_or_else(|| {
                if matches(&path, DRILL) {
                    LayerKind::Drill
                } else {
                    LayerKind::Artwork
                }
            });
            let bytes = files::read(&path, MAX_BYTES)?;
            let identity =
                same_file::Handle::from_path(&path).map_err(|why| format!("{name}: {why}"))?;
            if !seen.insert(identity) {
                return Err(format!("Layer included twice: {name}"));
            }
            let geometry = match kind {
                LayerKind::Drill => Excellon
                    .import(&bytes)
                    .map_err(|why| format!("{name}: {why}"))?,
                LayerKind::Artwork => Gerber
                    .import(&bytes)
                    .map_err(|why| format!("{name}: {why}"))?,
            };
            Ok(Layer {
                source: path,
                name,
                kind,
                function,
                polarity,
                geometry,
            })
        })
        .collect()
}

#[tauri::command]
pub async fn open_gerber_layers(state: tauri::State<'_, Store>) -> Result<Option<Preview>, String> {
    let extensions = [GERBER.extensions, DRILL.extensions, JOB.extensions].concat();
    let Some(files) = rfd::AsyncFileDialog::new()
        .set_title("Open a Gerber job or select artwork and drill layers")
        .add_filter("Gerber, drill and job files", &extensions)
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
