//! The native picker owns the path. Only the inspected in-memory project can be
//! converted. Never run project scripts or follow paths from a project.
use super::{EditorState, LibraryState, library_files, with_editor, with_library, with_workspace};
use serde::Serialize;
pub(super) mod model_picker;
#[cfg(all(test, feature = "ipc-tests"))]
mod model_picker_tests;
mod models;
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
    drawing: Option<Vec<LogicPart>>,
    dc: Vec<DcReport>,
    wipers: Vec<WiperReport>,
    requirements: Vec<models::Group>,
}

#[derive(Serialize)]
struct WiperReport {
    device: usize,
    state: String,
    ohms: f64,
    nets: [usize; 3],
    arms: [Option<String>; 2],
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WiperAssignment {
    device: usize,
    basis_points: u16,
}

#[derive(Serialize)]
struct DcReport {
    device: usize,
    label: String,
    output: usize,
    ground: usize,
    inline: bool,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DcAssignment {
    device: usize,
    drive: Drive,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
enum Drive {
    Voltage,
    Inject,
    Sink,
}

impl DcAssignment {
    const fn binding(self) -> (usize, tiara_circuit::proteus::DcDrive) {
        use tiara_circuit::proteus::DcDrive;
        (
            self.device,
            match self.drive {
                Drive::Voltage => DcDrive::Voltage,
                Drive::Inject => DcDrive::Inject,
                Drive::Sink => DcDrive::Sink,
            },
        )
    }
}

#[derive(Serialize)]
struct LogicPart {
    device: usize,
    name: String,
    model: &'static str,
    high: Option<bool>,
    omitted: Option<String>,
}

fn logic_part(part: tiara_circuit::proteus::LogicPart<'_>) -> LogicPart {
    use tiara_circuit::proteus::Projection;
    let (model, high, omitted) = match part.projection {
        Projection::Switch { high, .. } => ("High/low switch", Some(high), None),
        Projection::Gate { .. } => ("TTL gate", None, None),
        Projection::Indicator { omitted: p, .. } => (
            "Logic indicator",
            None,
            Some(format!(
                "VF={} · IMAX={} · BV={} · RS={} · ROFF={} · TLITMIN={}",
                p.vf, p.imax, p.bv, p.rs, p.roff, p.tlitmin
            )),
        ),
    };
    LogicPart {
        device: part.device,
        name: part.name,
        model,
        high,
        omitted,
    }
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
    #[serde(skip_serializing_if = "Option::is_none")]
    meter: Option<MeterReport>,
    reference: String,
    device: String,
    value: String,
    model: Option<&'static str>,
    issue: Option<&'static str>,
    pins: Vec<Pin>,
}
#[derive(Serialize)]
struct MeterReport {
    name: String,
    shunt: Option<(String, String)>,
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
    groups: usize,
    analog_allowed: bool,
    models: Mutex<model_picker::Selections>,
    conversion: Conversion,
}

struct Conversion {
    ready: bool,
    logic_available: bool,
    review_available: bool,
}
#[derive(Default)]
pub struct Store(Mutex<Option<Arc<Opened>>>);
const STALE: &str = "Reopen the Proteus project on the active tab.";
static NEXT: AtomicU64 = AtomicU64::new(1);

fn part_report(
    d: tiara_circuit::proteus::Device<'_>,
    meter: Option<&tiara_circuit::proteus::Meter<'_>>,
) -> PartReport {
    PartReport {
        meter: meter.map(|m| MeterReport {
            name: m.name.clone(),
            shunt: m
                .shunt
                .as_ref()
                .map(|(name, load)| (name.clone(), (*load).to_owned())),
        }),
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
    }
}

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
    let groups_count = inspected.requirements.len();
    let report = Report {
        session: token.clone(),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        sheet: source.sheet.clone(),
        version: manifest.file_version,
        requirements: inspected
            .requirements
            .into_iter()
            .map(models::Group::from)
            .collect(),
        wipers: inspected
            .wipers
            .into_iter()
            .map(|(device, w)| WiperReport {
                device,
                state: w.state.into(),
                ohms: w.ohms,
                nets: w.nets,
                arms: w.arms,
            })
            .collect(),
        dc: inspected
            .dc
            .into_iter()
            .map(|g| DcReport {
                device: g.device,
                label: g.label.to_owned(),
                output: g.output,
                ground: g.ground,
                inline: g.inline,
            })
            .collect(),
        drawing: inspected
            .drawing
            .filter(|_| issues.is_empty())
            .map(|d| d.parts.into_iter().map(logic_part).collect()),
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
            .enumerate()
            .map(|(index, d)| part_report(d, inspected.meters.get(&index)))
            .collect(),
    };
    let ready = report.issues.is_empty() && report.devices.iter().all(|d| d.issue.is_none());
    let logic_available = report.drawing.is_some();
    let can_analyze = report.issues.is_empty() && report.gates.is_empty() && !logic_available;
    let pending = report.dc.len() + report.wipers.len();
    let review_available = report.issues.is_empty()
        && pending > 0
        && report.devices.iter().filter(|d| d.issue.is_some()).count() == pending;
    Ok((
        report,
        Opened {
            token,
            owner,
            source,
            groups: groups_count,
            analog_allowed: can_analyze,
            models: Mutex::default(),
            conversion: Conversion {
                ready,
                logic_available,
                review_available,
            },
        },
    ))
}

async fn choose<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    name: &str,
    extensions: &[&str],
    title: &str,
) -> Option<PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<tests::Picker>() {
            return picker.0.lock().ok()?.pop().flatten();
        }
    }
    rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter(name, extensions)
        .set_title(title)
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
    let Some(path) = choose(
        &window,
        FORMAT.name,
        FORMAT.extensions,
        "Import Proteus project",
    )
    .await
    else {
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
    logic_only: Option<bool>,
    dc_sources: Option<Vec<DcAssignment>>,
    wipers: Option<Vec<WiperAssignment>>,
) -> Result<crate::Snapshot, String> {
    let opened = store
        .0
        .lock()
        .map_err(|_| STALE)?
        .as_ref()
        .filter(|o| o.token == session)
        .cloned()
        .ok_or(STALE)?;
    let logic = logic_only.unwrap_or_default();
    let drives: Vec<_> = dc_sources
        .unwrap_or_default()
        .into_iter()
        .map(DcAssignment::binding)
        .collect();
    let settings: Vec<_> = wipers
        .unwrap_or_default()
        .into_iter()
        .map(|w| (w.device, w.basis_points))
        .collect();
    let allowed = match (logic, drives.is_empty() && settings.is_empty()) {
        (true, true) => opened.conversion.logic_available,
        (false, true) => opened.conversion.ready,
        (false, false) => opened.conversion.review_available,
        (true, false) => false,
    };
    if !allowed {
        return Err("This project does not support the requested conversion.".into());
    }
    let installation = with_library(&library, |l| Ok(l.root()))?;
    let (document, symbols, owner) = tauri::async_runtime::spawn_blocking(move || {
        let mut symbols =
            tiara_circuit::symbol_library::SymbolLibrary::with_migrated_catalogue(installation);
        let doc = if logic {
            tiara_circuit::proteus::to_logic_drawing(&opened.source, &mut symbols)
        } else {
            tiara_circuit::proteus::to_native_reviewed(
                &opened.source,
                &mut symbols,
                &drives,
                &settings,
            )
        };
        doc.map(|doc| (doc, symbols, opened.owner.clone()))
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
mod dc_tests;
#[cfg(all(test, feature = "ipc-tests"))]
mod divider;
#[cfg(all(test, feature = "ipc-tests"))]
mod meter_tests;
#[cfg(all(test, feature = "ipc-tests"))]
mod pot_tests;
#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
