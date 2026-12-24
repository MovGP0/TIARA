//! Keep selected files and declaration bodies inside the project session.
//! The webview can confirm a preview token, never submit a path or a model.
use super::{EditorState, NEXT, Opened, STALE, Store, choose, inspect, library_files, with_editor};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
};
use tiara_circuit::proteus::{ModelSource, match_model};
use tiara_format_spice_library::{FORMAT, MAX_BYTES, index::index};

const CHANGED: &str = "The model preview has changed. Choose the library again.";

#[derive(Default)]
pub(super) struct Selections {
    pending: BTreeMap<usize, Arc<Snapshot>>,
    selected: BTreeMap<usize, Arc<Snapshot>>,
}

struct Snapshot {
    path: PathBuf,
    bytes: Vec<u8>,
    preview: Preview,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    token: String,
    file: String,
    line: usize,
    name: String,
    family: String,
    terminals: Vec<(String, String)>,
    positional: bool,
    different_library: bool,
}

fn with_session<T>(
    state: &EditorState<'_>,
    store: &Store,
    token: &str,
    group: Option<usize>,
    action: impl FnOnce(&Arc<Opened>, &mut Selections) -> Result<T, String>,
) -> Result<T, String> {
    with_editor(state, |editor| {
        let guard = store.0.lock().map_err(|_| STALE)?;
        let opened = guard
            .as_ref()
            .filter(|o| o.token == token && o.owner == editor.interactive_owner())
            .ok_or(STALE)?;
        if group.is_some_and(|i| i >= opened.groups) {
            return Err("Unknown model group.".into());
        }
        let mut selections = opened.models.lock().map_err(|_| STALE)?;
        let result = action(opened, &mut selections);
        drop(selections);
        drop(guard);
        result
    })
}

fn preview(opened: &Opened, group: usize, path: PathBuf) -> Result<Snapshot, String> {
    if !path.extension().is_some_and(|ext| {
        FORMAT
            .extensions
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    }) {
        return Err("Choose a SPICE .lib or .mod file.".into());
    }
    let bytes = library_files::read(&path, MAX_BYTES)?;
    let records = index(&bytes).map_err(|e| e.to_string())?;
    let inspection = inspect(&opened.source).map_err(|e| e.to_string())?;
    let model = match_model(&inspection, group, &records)?;
    let different_library = match inspection.requirements[group].source {
        ModelSource::Spice { library, .. } => !path
            .file_stem()
            .is_some_and(|s| s.eq_ignore_ascii_case(library)),
        ModelSource::Proteus { .. } => false,
    };
    let preview = Preview {
        token: format!("model-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
        file: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        line: model.line,
        name: model.name,
        family: model.family,
        terminals: model.terminals,
        positional: model.positional,
        different_library,
    };
    Ok(Snapshot {
        path,
        bytes,
        preview,
    })
}

#[tauri::command]
pub async fn preview_proteus_model<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    store: tauri::State<'_, Store>,
    session: String,
    group: usize,
) -> Result<Option<Preview>, String> {
    let opened = with_session(&state, &store, &session, Some(group), |opened, _| {
        Ok(Arc::clone(opened))
    })?;
    let Some(path) = choose(
        &window,
        FORMAT.name,
        FORMAT.extensions,
        "Choose a SPICE model library",
    )
    .await
    else {
        return Ok(None);
    };
    let candidate = tauri::async_runtime::spawn_blocking(move || preview(&opened, group, path))
        .await
        .map_err(|e| e.to_string())??;
    with_session(&state, &store, &session, Some(group), |_, models| {
        let used: usize = models
            .selected
            .values()
            .chain(
                models
                    .pending
                    .iter()
                    .filter_map(|(&k, v)| (k != group).then_some(v)),
            )
            .map(|s| s.bytes.len())
            .sum();
        if used + candidate.bytes.len() > 32 * 1024 * 1024 {
            return Err(
                "Selected libraries and previews exceed 32 MiB. Remove a selection first.".into(),
            );
        }
        let result = candidate.preview.clone();
        models.pending.insert(group, Arc::new(candidate));
        Ok(Some(result))
    })
}

#[derive(serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Confirm,
    Discard,
    Remove,
}

#[tauri::command]
pub async fn set_proteus_model(
    state: EditorState<'_>,
    store: tauri::State<'_, Store>,
    session: String,
    group: usize,
    token: String,
    action: Action,
) -> Result<(), String> {
    let pending = with_session(&state, &store, &session, Some(group), |_, models| {
        let entries = if action == Action::Remove {
            &mut models.selected
        } else {
            &mut models.pending
        };
        let candidate = entries
            .get(&group)
            .filter(|s| s.preview.token == token)
            .ok_or(CHANGED)?;
        if action == Action::Confirm {
            return Ok(Some(Arc::clone(candidate)));
        }
        entries.remove(&group);
        Ok(None)
    })?;
    let Some(candidate) = pending else {
        return Ok(());
    };
    tauri::async_runtime::spawn_blocking(move || {
        if library_files::read(&candidate.path, MAX_BYTES)? != candidate.bytes {
            return Err("The library changed after preview. Choose it again.".to_owned());
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    with_session(&state, &store, &session, Some(group), |_, models| {
        if models
            .pending
            .get(&group)
            .is_none_or(|s| s.preview.token != token)
        {
            return Err(CHANGED.into());
        }
        let snapshot = models.pending.remove(&group).ok_or(CHANGED)?;
        models.selected.insert(group, snapshot);
        Ok(())
    })
}

fn confirmed(opened: &Opened, models: &Selections, tokens: &[String]) -> Result<(), String> {
    if !opened.analog_allowed {
        return Err("This project cannot run analog analysis.".into());
    }
    if opened.groups != tokens.len()
        || tokens.iter().enumerate().any(|(i, token)| {
            models
                .selected
                .get(&i)
                .is_none_or(|s| s.preview.token != *token)
        })
    {
        return Err("Confirm the current model for every group before running analysis.".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn proteus_operating_point(
    state: EditorState<'_>,
    store: tauri::State<'_, Store>,
    session: String,
    models: Vec<String>,
    dc_sources: Vec<super::DcAssignment>,
    wipers: Vec<super::WiperAssignment>,
) -> Result<Vec<f64>, String> {
    solve(
        state,
        store,
        session,
        models,
        dc_sources,
        wipers,
        tiara_simulation::proteus::operating_point,
    )
    .await
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sweep {
    source: usize,
    output: usize,
    start: f64,
    stop: f64,
    points: u32,
    logarithmic: bool,
}

#[tauri::command]
pub async fn proteus_ac_sweep(
    state: EditorState<'_>,
    store: tauri::State<'_, Store>,
    session: String,
    models: Vec<String>,
    dc_sources: Vec<super::DcAssignment>,
    wipers: Vec<super::WiperAssignment>,
    sweep: Sweep,
) -> Result<Vec<[f64; 3]>, String> {
    let request = tiara_simulation::proteus::AcSweep {
        source: sweep.source,
        output: sweep.output,
        start: sweep.start,
        stop: sweep.stop,
        points: sweep.points,
        logarithmic: sweep.logarithmic,
    };
    solve(
        state,
        store,
        session,
        models,
        dc_sources,
        wipers,
        move |projection| tiara_simulation::proteus::ac_sweep(projection, request),
    )
    .await
}

use tiara_simulation::proteus::{Excitation, Integration, TransientRequest};

#[derive(serde::Deserialize)]
#[serde(
    remote = "Excitation",
    tag = "kind",
    rename_all = "camelCase",
    deny_unknown_fields
)]
enum Wave {
    Constant {
        value: f64,
    },
    Sine {
        offset: f64,
        peak: f64,
        frequency: f64,
    },
    Pulse {
        low: f64,
        high: f64,
        delay: f64,
        rise: f64,
        width: f64,
        fall: f64,
        period: f64,
    },
}

#[derive(serde::Deserialize)]
#[serde(remote = "Integration", rename_all = "camelCase")]
enum Method {
    BackwardEuler,
    Trapezoidal,
}

#[derive(serde::Deserialize)]
#[serde(
    remote = "TransientRequest",
    rename_all = "camelCase",
    deny_unknown_fields
)]
struct Trace {
    source: usize,
    output: usize,
    stop: f64,
    intervals: u32,
    #[serde(with = "Wave")]
    waveform: Excitation,
    #[serde(with = "Method")]
    method: Integration,
    zero_storage: bool,
}

#[derive(serde::Deserialize)]
#[serde(transparent)]
pub struct Timing(#[serde(with = "Trace")] TransientRequest);

#[tauri::command]
pub async fn proteus_transient(
    state: EditorState<'_>,
    store: tauri::State<'_, Store>,
    session: String,
    models: Vec<String>,
    dc_sources: Vec<super::DcAssignment>,
    wipers: Vec<super::WiperAssignment>,
    timing: Timing,
) -> Result<Vec<[f64; 3]>, String> {
    solve(
        state,
        store,
        session,
        models,
        dc_sources,
        wipers,
        move |projection| tiara_simulation::proteus::transient(projection, timing.0),
    )
    .await
}

async fn solve<T: Send + 'static>(
    state: EditorState<'_>,
    store: tauri::State<'_, Store>,
    session: String,
    models: Vec<String>,
    dc_sources: Vec<super::DcAssignment>,
    wipers: Vec<super::WiperAssignment>,
    evaluate: impl FnOnce(&tiara_circuit::proteus::operating_point::Network) -> Result<T, String>
    + Send
    + 'static,
) -> Result<T, String> {
    // Check both sides of the calculation. An older solve can finish after a
    // different library has been confirmed or the active tab has changed.
    let (project, snapshots) =
        with_session(&state, &store, &session, None, |opened, selections| {
            confirmed(opened, selections, &models)?;
            Ok((
                Arc::clone(opened),
                selections.selected.values().cloned().collect::<Vec<_>>(),
            ))
        })?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let drives = dc_sources
            .into_iter()
            .map(super::DcAssignment::binding)
            .collect::<Vec<_>>();
        let positions = wipers
            .into_iter()
            .map(|w| (w.device, w.basis_points))
            .collect::<Vec<_>>();
        let libraries = snapshots
            .iter()
            .map(|s| s.bytes.as_slice())
            .collect::<Vec<_>>();
        let projection = tiara_circuit::proteus::operating_point::reviewed_dc(
            &project.source,
            &drives,
            &positions,
            &libraries,
        )?;
        evaluate(&projection)
    })
    .await
    .map_err(|e| e.to_string())?;
    with_session(&state, &store, &session, None, |opened, selections| {
        confirmed(opened, selections, &models)?;
        result
    })
}
