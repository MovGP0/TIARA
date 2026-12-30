use super::wire::{Action, Format, Request, Target, View, generate};
use super::{ExitPending, Store, library_files};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, MutexGuard,
    atomic::{AtomicU64, Ordering},
};
use tiara_flowchart::Graph;
use tiara_format_ports::{Export, Import, ImportMapper};
use tiara_format_tfc::{Flowchart, GraphMapper, Tfc, edit, new_chart};

const STALE: &str = "The flowchart changed or closed. Reopen its current tab.";
const UNSAVED: &str = "Save the current flowchart or confirm discarding your changes.";
const LIMIT: usize = 8 * 1024 * 1024;
static NEXT: AtomicU64 = AtomicU64::new(1);

type Bytes = Arc<[u8]>;

pub struct Session {
    token: String,
    target: Target,
    revision: u32,
    path: Option<PathBuf>,
    origin: Bytes,
    history: VecDeque<Bytes>,
    cursor: usize,
    pub draft: bool,
}

fn encode(chart: &Flowchart) -> Result<Bytes, String> {
    let mut bytes = Vec::new();
    Tfc.export(chart, &mut bytes)
        .map_err(|why| why.to_string())?;
    if bytes.len() > LIMIT {
        return Err("Flowchart exceeds the 8 MiB editor limit.".into());
    }
    Ok(bytes.into())
}

fn decode(bytes: &[u8]) -> Result<(Flowchart, Graph), String> {
    let chart = Tfc
        .import(bytes)
        .map_err(|why| format!("Cannot read this TFC file. {why}"))?;
    let graph = GraphMapper
        .to_model(&chart)
        .map_err(|why| why.to_string())?;
    Ok((chart, graph))
}

fn checked(path: Option<PathBuf>, ext: &str) -> Result<PathBuf, String> {
    path.filter(|p| p.extension().is_some_and(|s| s.eq_ignore_ascii_case(ext)))
        .ok_or_else(|| format!("Select a .{ext} file."))
}

pub enum Picker {
    Open,
    Save(String, &'static str),
}

impl Session {
    fn new(path: Option<PathBuf>, data: Bytes) -> Self {
        Self {
            target: Target::Pic16F84A,
            token: format!("flowchart-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            revision: 0,
            path,
            origin: data.clone(),
            history: VecDeque::from([data]),
            cursor: 0,
            draft: false,
        }
    }

    fn name(&self) -> String {
        self.path.as_deref().and_then(Path::file_name).map_or_else(
            || "Untitled.tfc".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn dirty(&self) -> bool {
        self.history[self.cursor] != self.origin
    }

    fn view(&self, chart: &Flowchart, graph: Graph, notice: String) -> View {
        let (generated, problem) = match generate(self.target, &graph, chart) {
            Ok(output) => (Some(output.into()), String::new()),
            Err(why) => (None, why),
        };
        View {
            session: self.token.clone(),
            target: self.target,
            revision: self.revision,
            name: self.name(),
            dirty: self.dirty(),
            can_undo: self.cursor > 0,
            can_redo: self.cursor + 1 < self.history.len(),
            blocks: graph.blocks.into_iter().map(Into::into).collect(),
            connections: graph.connections.into_iter().map(Into::into).collect(),
            generated,
            problem,
            notice,
        }
    }

    fn record(&mut self, next: Bytes) {
        if self.history[self.cursor] == next {
            return;
        }
        self.history.truncate(self.cursor + 1);
        self.history.push_back(next);
        // Keep history as exact TFC bytes. Undo includes fields unknown to the UI.
        let mut size = self.history.iter().map(|b| b.len()).sum::<usize>();
        while self.history.len() > 64 || size > 32 * 1024 * 1024 {
            if let Some(old) = self.history.pop_front() {
                size -= old.len();
            } else {
                break;
            }
        }
        self.cursor = self.history.len() - 1;
    }

    fn save(&mut self, path: PathBuf) -> Result<String, String> {
        if self.path.as_ref() == Some(&path)
            && library_files::read(&path, LIMIT)?.as_slice() != &*self.origin
        {
            return Err("The file changed on disk. Use Save As to save a separate copy.".into());
        }
        let current = &self.history[self.cursor];
        tiara_formats::atomic_file::write(&path, current)
            .map_err(|why| format!("Cannot save flowchart. {why}"))?;
        self.origin = current.clone();
        self.path = Some(path);
        Ok(format!("Saved {}", self.name()))
    }

    fn export(
        &self,
        path: Option<PathBuf>,
        format: Format,
        chart: &Flowchart,
        graph: &Graph,
    ) -> Result<String, String> {
        let path = checked(path, format.extension())?;
        let output = generate(self.target, graph, chart)?;
        tiara_formats::atomic_file::write(&path, format.select(&output).as_bytes())
            .map_err(|why| format!("Cannot export firmware. {why}"))?;
        Ok(format!(
            "Exported {}",
            path.file_name().unwrap_or_default().to_string_lossy()
        ))
    }

    fn apply(&mut self, action: &Action, path: Option<PathBuf>) -> Result<View, String> {
        let revision = self
            .revision
            .checked_add(1)
            .ok_or("Reopen the flowchart before continuing.")?;
        let index = match action {
            Action::Undo => self
                .cursor
                .checked_sub(1)
                .ok_or("No flowchart change to undo.")?,
            Action::Redo if self.cursor + 1 == self.history.len() => {
                return Err("No flowchart change to redo.".into());
            }
            Action::Redo => self.cursor + 1,
            _ => self.cursor,
        };
        let (mut chart, mut graph) = decode(&self.history[index])?;
        let mut notice = String::new();
        match action {
            Action::Modify(change) => {
                let next = edit(&chart, change).map_err(|why| why.to_string())?;
                let bytes = encode(&next)?;
                (chart, graph) = decode(&bytes)?;
                if chart != next {
                    return Err("This edit cannot round-trip in the current TFC revision.".into());
                }
                self.record(bytes);
            }
            Action::Undo | Action::Redo => self.cursor = index,
            Action::Target { target } => self.target = *target,
            Action::Save | Action::SaveAs => {
                let target = if matches!(action, Action::Save) {
                    self.path.clone().or(path)
                } else {
                    path
                };
                notice = self.save(checked(target, "tfc")?)?;
            }
            Action::Export { format } => notice = self.export(path, *format, &chart, &graph)?,
            _ => return Err(STALE.into()),
        }
        self.revision = revision;
        Ok(self.view(&chart, graph, notice))
    }
}

impl Store {
    fn lock(&self, exiting: &ExitPending) -> Result<MutexGuard<'_, Option<Session>>, String> {
        let slot = self.0.lock().map_err(|_| "Flowchart lock failed.")?;
        if exiting.0.load(Ordering::Acquire) {
            return Err("TIARA is closing.".into());
        }
        Ok(slot)
    }

    pub fn draft(&self, exiting: &ExitPending, session: &str, dirty: bool) -> Result<(), String> {
        let mut slot = self.lock(exiting)?;
        let current = slot.as_mut().filter(|s| s.token == session).ok_or(STALE)?;
        current.draft = dirty;
        drop(slot);
        Ok(())
    }

    fn validate(
        &self,
        exiting: &ExitPending,
        request: &Request,
    ) -> Result<MutexGuard<'_, Option<Session>>, String> {
        let slot = self.lock(exiting)?;
        match slot.as_ref() {
            Some(s)
                if Some(&s.token) == request.session.as_ref() && s.revision == request.revision =>
            {
                if (s.dirty() || s.draft)
                    && matches!(
                        request.action,
                        Action::New { discard: false }
                            | Action::Open { discard: false }
                            | Action::Close { discard: false }
                    )
                {
                    return Err(UNSAVED.into());
                }
            }
            None if request.session.is_none()
                && request.revision == 0
                && matches!(request.action, Action::New { .. } | Action::Open { .. }) => {}
            _ => return Err(STALE.into()),
        }
        Ok(slot)
    }

    pub fn picker(
        &self,
        exiting: &ExitPending,
        request: &Request,
    ) -> Result<Option<Picker>, String> {
        let slot = self.validate(exiting, request)?;
        let current = slot.as_ref();
        let choice = match request.action {
            Action::Open { .. } => Some(Picker::Open),
            Action::Save if current.is_some_and(|s| s.path.is_some()) => None,
            Action::Save | Action::SaveAs => {
                Some(Picker::Save(current.ok_or(STALE)?.name(), "tfc"))
            }
            Action::Export { format } => {
                let s = current.ok_or(STALE)?;
                let name = Path::new(&s.name()).with_extension(format.extension());
                Some(Picker::Save(
                    name.to_string_lossy().into_owned(),
                    format.extension(),
                ))
            }
            _ => None,
        };
        drop(slot);
        Ok(choice)
    }

    pub fn dispatch(
        &self,
        exiting: &ExitPending,
        request: &Request,
        path: Option<PathBuf>,
    ) -> Result<Option<View>, String> {
        // Recheck identity after native pickers. A cancel never enters here.
        let mut slot = self.validate(exiting, request)?;
        match request.action {
            Action::Close { .. } => {
                *slot = None;
                Ok(None)
            }
            Action::Open { .. } | Action::New { .. } => {
                let next = if matches!(request.action, Action::New { .. }) {
                    Session::new(None, encode(&new_chart())?)
                } else {
                    let path = checked(path, "tfc")?;
                    let bytes = library_files::read(&path, LIMIT)?;
                    Session::new(Some(path), bytes.into())
                };
                let (chart, graph) = decode(&next.origin)?;
                let view = next.view(&chart, graph, String::new());
                *slot = Some(next);
                Ok(Some(view))
            }
            _ => slot
                .as_mut()
                .ok_or(STALE)?
                .apply(&request.action, path)
                .map(Some),
        }
    }
}
