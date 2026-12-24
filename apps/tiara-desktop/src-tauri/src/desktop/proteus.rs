//! The native picker owns the path. Only the inspected in-memory project can be
//! converted. Never run project scripts or follow paths from a project.
use super::{EditorState, LibraryState, library_files, with_editor, with_library, with_workspace};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tiara_circuit::proteus::inspect;
use tiara_format_pdsprj::{FORMAT, Proteus, Schematic};
use tiara_format_ports::Import;

#[derive(Serialize)]
pub struct Report {
    session: String,
    name: String,
    sheet: String,
    version: u32,
    issues: Vec<String>,
    devices: Vec<PartReport>,
    nets: Vec<String>,
    gates: Vec<GateReport>,
}

#[derive(Serialize)]
struct GateReport {
    device: usize,
    nets: [usize; 3],
    inputs: [bool; 2],
    probe: bool,
    table: [bool; 4],
}

#[derive(Serialize)]
struct PartReport {
    reference: String,
    device: String,
    value: String,
    model: Option<&'static str>,
    issue: Option<&'static str>,
    pins: Vec<Pin>,
}
#[derive(Serialize)]
struct Pin {
    name: String,
    number: String,
    net: Option<usize>,
}

struct Opened {
    token: String,
    owner: String,
    source: Schematic,
    ready: bool,
}
#[derive(Default)]
pub struct Store(Mutex<Option<Arc<Opened>>>);
const STALE: &str = "Reopen the Proteus project on the active tab.";
static NEXT: AtomicU64 = AtomicU64::new(1);

fn read(path: &Path, owner: String) -> Result<(Report, Opened), String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdsprj"))
    {
        return Err("Choose a Proteus .pdsprj file.".into());
    }
    let bytes = library_files::read(path, 32 * 1024 * 1024)?;
    let project = Proteus.import(&bytes).map_err(|e| e.to_string())?;
    let manifest = project.manifest().map_err(|e| e.to_string())?;
    let source = project.schematic().map_err(|e| e.to_string())?;
    let inspected = inspect(&source).map_err(|e| e.to_string())?;
    let token = format!("proteus-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let mut issues: Vec<_> = inspected.issues.into_iter().map(str::to_owned).collect();
    if manifest.requires_script_review {
        issues.push("The project contains unverified scripts or rail bindings. They cannot be run or converted.".to_owned());
    }
    let report = Report {
        session: token.clone(),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        sheet: source.sheet.clone(),
        version: manifest.file_version,
        issues,
        gates: inspected
            .gates
            .into_iter()
            .map(|gate| GateReport {
                device: gate.device,
                nets: gate.nets,
                inputs: gate.inputs,
                probe: gate.probe,
                table: gate.table,
            })
            .collect(),
        nets: inspected.nets.into_iter().map(str::to_owned).collect(),
        devices: inspected
            .devices
            .into_iter()
            .map(|d| PartReport {
                reference: d.reference.into(),
                device: d.device.into(),
                value: d.value.into(),
                model: d.model.ok(),
                issue: d.model.err(),
                pins: d
                    .pins
                    .into_iter()
                    .map(|p| Pin {
                        name: p.name.into(),
                        number: p.number.into(),
                        net: p.net,
                    })
                    .collect(),
            })
            .collect(),
    };
    let ready = report.issues.is_empty() && report.devices.iter().all(|d| d.issue.is_none());
    Ok((
        report,
        Opened {
            token,
            owner,
            source,
            ready,
        },
    ))
}

async fn choose<R: tauri::Runtime>(window: &tauri::Window<R>) -> Option<PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<tests::Picker>() {
            return picker.0.lock().ok()?.pop().flatten();
        }
    }
    rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter(FORMAT.name, FORMAT.extensions)
        .set_title("Import Proteus project")
        .pick_file()
        .await
        .map(|f| f.path().to_owned())
}

#[tauri::command]
pub async fn open_proteus<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    store: tauri::State<'_, Store>,
    owner: String,
) -> Result<Option<Report>, String> {
    with_editor(&state, |e| {
        if e.interactive_owner() == owner {
            Ok(())
        } else {
            Err(STALE.into())
        }
    })?;
    let Some(path) = choose(&window).await else {
        return Ok(None);
    };
    let (report, opened) = tauri::async_runtime::spawn_blocking(move || read(&path, owner))
        .await
        .map_err(|e| e.to_string())??;
    with_editor(&state, |e| {
        if e.interactive_owner() != opened.owner {
            return Err(STALE.into());
        }
        *store.0.lock().map_err(|_| STALE)? = Some(Arc::new(opened));
        Ok(Some(report))
    })
}

#[tauri::command]
pub async fn convert_proteus(
    state: EditorState<'_>,
    store: tauri::State<'_, Store>,
    library: LibraryState<'_>,
    session: String,
) -> Result<crate::Snapshot, String> {
    let opened = store
        .0
        .lock()
        .map_err(|_| STALE)?
        .as_ref()
        .filter(|o| o.token == session)
        .cloned()
        .ok_or(STALE)?;
    if !opened.ready {
        return Err("Resolve the project and model issues before converting.".into());
    }
    let installation = with_library(&library, |l| Ok(l.root()))?;
    let (document, symbols, owner) = tauri::async_runtime::spawn_blocking(move || {
        let mut symbols =
            tiara_circuit::symbol_library::SymbolLibrary::with_migrated_catalogue(installation);
        tiara_circuit::proteus::to_native(&opened.source, &mut symbols)
            .map(|doc| (doc, symbols, opened.owner.clone()))
    })
    .await
    .map_err(|e| e.to_string())??;
    with_workspace(&state, |workspace| {
        let mut active = store.0.lock().map_err(|_| STALE)?;
        if active.as_ref().is_none_or(|o| o.token != session) {
            return Err(STALE.into());
        }
        let result = workspace.adopt_proteus(&owner, document, symbols)?;
        *active = None;
        drop(active);
        Ok(result)
    })
}

#[tauri::command]
pub fn close_proteus(store: tauri::State<'_, Store>, session: String) -> Result<(), String> {
    let mut active = store.0.lock().map_err(|_| STALE)?;
    if active.as_ref().is_some_and(|o| o.token == session) {
        *active = None;
    }
    drop(active);
    Ok(())
}

#[cfg(all(test, feature = "ipc-tests"))]
mod divider;
#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
