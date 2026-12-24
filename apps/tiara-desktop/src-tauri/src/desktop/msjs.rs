//! Multisim Live file inspection is independent of the active schematic.
//! The webview can request reference edits but cannot supply paths or raw JSON.
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tiara_format_msjs::{Circuit, FORMAT, Msjs, Session};
use tiara_format_ports::{Export, Import};

const LIMIT: usize = 16 * 1024 * 1024;
static NEXT: AtomicU64 = AtomicU64::new(1);
const STALE: &str = "This Multisim Live session is no longer open.";

#[derive(Serialize)]
pub struct Report {
    session: String,
    name: String,
    components: Vec<Component>,
    nets: Vec<String>,
    connectors: Vec<(String, String)>,
}

#[derive(Serialize)]
struct Component {
    guid: String,
    kind: String,
    reference: String,
    symbol: String,
    parameters: BTreeMap<String, Option<String>>,
    pins: Vec<Pin>,
}

#[derive(Serialize)]
struct Pin {
    name: String,
    number: String,
    net: Option<usize>,
}

impl Report {
    fn new(session: String, path: &Path, circuit: Circuit) -> Self {
        let membership: BTreeMap<_, _> = circuit
            .nets
            .iter()
            .enumerate()
            .flat_map(|(i, net)| net.objects.iter().map(move |end| (end, i)))
            .collect();
        let components = circuit
            .components
            .into_iter()
            .map(|part| Component {
                guid: part.guid,
                kind: part.kind,
                reference: part.reference,
                symbol: part.symbol,
                parameters: part
                    .parameters
                    .into_iter()
                    .map(|(key, value)| (key, value.string_value))
                    .collect(),
                pins: part
                    .pins
                    .into_iter()
                    .map(|pin| Pin {
                        net: membership.get(&pin.endpoint).copied(),
                        name: pin.name,
                        number: pin.endpoint.pin,
                    })
                    .collect(),
            })
            .collect();
        Self {
            session,
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            components,
            nets: circuit.nets.into_iter().map(|net| net.name).collect(),
            connectors: circuit
                .connectors
                .into_iter()
                .map(|c| (c.guid, c.component))
                .collect(),
        }
    }
}

struct Opened {
    token: String,
    path: PathBuf,
    file: Session,
}

#[derive(Default, Clone)]
pub struct Store(Arc<Mutex<Option<Arc<Opened>>>>);

impl Store {
    fn current(&self, token: &str) -> Result<Arc<Opened>, String> {
        self.0
            .lock()
            .map_err(|_| STALE)?
            .as_ref()
            .filter(|opened| opened.token == token)
            .cloned()
            .ok_or_else(|| STALE.into())
    }

    fn open(&self, path: PathBuf) -> Result<Report, String> {
        let file = read(&path)?;
        let circuit = file.circuit().map_err(|e| e.to_string())?;
        let token = format!("msjs-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let report = Report::new(token.clone(), &path, circuit);
        *self.0.lock().map_err(|_| STALE)? = Some(Arc::new(Opened { token, path, file }));
        Ok(report)
    }

    fn save(&self, opened: &Opened, changed: &Session, path: &Path) -> Result<String, String> {
        extension(path)?;
        if read(&opened.path)? != opened.file {
            return Err("The source changed on disk. Reopen it before saving a copy.".into());
        }
        let mut bytes = vec![];
        Msjs.export(changed, &mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > LIMIT || Msjs.import(&bytes).as_ref().ok() != Some(changed) {
            return Err("Cannot verify the edited Multisim Live session.".into());
        }
        let folder = path.parent().ok_or("Choose a destination folder.")?;
        let mut output = tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut output, &bytes).map_err(|e| e.to_string())?;
        output.as_file().sync_all().map_err(|e| e.to_string())?;
        let current = self.0.lock().map_err(|_| STALE)?;
        if current
            .as_ref()
            .is_none_or(|active| active.token != opened.token)
        {
            return Err(STALE.into());
        }
        output.persist_noclobber(path).map_err(|e| {
            if e.error.kind() == std::io::ErrorKind::AlreadyExists {
                "Choose a new file name. Existing files are never replaced.".to_owned()
            } else {
                e.to_string()
            }
        })?;
        drop(current);
        Ok(path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned())
    }
}

fn extension(path: &Path) -> Result<(), String> {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("msjs"))
    {
        Ok(())
    } else {
        Err("Select a Multisim Live file with the .msjs extension.".into())
    }
}

fn read(path: &Path) -> Result<Session, String> {
    extension(path)?;
    Msjs.import(&super::library_files::read(path, LIMIT)?)
        .map_err(|e| e.to_string())
}

async fn choose<R: tauri::Runtime>(window: &tauri::Window<R>, save: bool) -> Option<PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<tests::Picker>() {
            return picker.choose();
        }
    }
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter(FORMAT.name, FORMAT.extensions);
    let file = if save {
        dialog
            .set_title("Save a new Multisim Live copy")
            .set_file_name("Circuit-copy.msjs")
            .save_file()
            .await
    } else {
        dialog
            .set_title("Inspect Multisim Live circuit")
            .pick_file()
            .await
    };
    file.map(|f| f.path().to_owned())
}

#[tauri::command]
pub async fn open_msjs<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: tauri::State<'_, Store>,
) -> Result<Option<Report>, String> {
    let Some(path) = choose(&window, false).await else {
        return Ok(None);
    };
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.open(path))
        .await
        .map_err(|e| e.to_string())?
        .map(Some)
}

fn renumber(file: &Session, edits: Vec<(String, String)>) -> Result<Session, String> {
    let mut labels = BTreeMap::new();
    for (guid, label) in edits {
        if labels.insert(guid, label).is_some() {
            return Err("A component reference can be edited only once.".into());
        }
    }
    let changed = file.renumber(&labels).map_err(|e| e.to_string())?;
    if !labels.is_empty() {
        let mut seen = BTreeSet::new();
        for part in changed.circuit().map_err(|e| e.to_string())?.components {
            if !seen.insert(part.reference.to_ascii_lowercase()) {
                return Err(format!(
                    "Repeated reference {}. Choose a unique number.",
                    part.reference
                ));
            }
        }
    }
    Ok(changed)
}

#[tauri::command]
pub async fn save_msjs_copy<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: tauri::State<'_, Store>,
    session: String,
    edits: Vec<(String, String)>,
) -> Result<Option<String>, String> {
    let opened = state.current(&session)?;
    let source = opened.clone();
    let changed = tauri::async_runtime::spawn_blocking(move || renumber(&source.file, edits))
        .await
        .map_err(|e| e.to_string())??;
    let Some(path) = choose(&window, true).await else {
        return Ok(None);
    };
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.save(&opened, &changed, &path))
        .await
        .map_err(|e| e.to_string())?
        .map(Some)
}

#[tauri::command]
pub fn close_msjs(state: tauri::State<'_, Store>, session: String) -> Result<(), String> {
    let mut active = state.inner().0.lock().map_err(|_| STALE)?;
    if active
        .as_ref()
        .is_some_and(|opened| opened.token == session)
    {
        *active = None;
        drop(active);
    }
    Ok(())
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
