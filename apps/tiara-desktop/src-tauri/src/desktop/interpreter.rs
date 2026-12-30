//! One application-wide Interpreter, kept separate from schematic undo and TEQ files.
use super::{EditorState, ExitPending, with_workspace};
use crate::editor::interpreter_values::{Owner, Pending, Proposal};
use crate::{
    DrawingPreferencesAction, DrawingPreferencesInfo, DrawingPreferencesReply,
    DrawingPreferencesState,
};
use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use tauri::State;
use tiara_core::interpreter::{InterpreterSymbol, Options, Report, SignalProgram, run_bound};
use tiara_format_ipr::Program;

pub(super) mod numerical;

#[cfg(test)]
mod tests;

const LIMIT: usize = 4 * 1024 * 1024;

#[derive(Default)]
struct Document {
    program: Program,
    path: Option<PathBuf>,
    original: Vec<u8>,
    drawing: DrawingPreferencesState,
    dialog: Option<(String, Option<String>)>,
    proposal: Option<Box<Pending>>,
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    std::fs::File::open(path)
        .and_then(|file| file.take(LIMIT as u64 + 1).read_to_end(&mut bytes))
        .map_err(|why| format!("{}: {why}", path.display()))?;
    if bytes.len() > LIMIT {
        return Err("The Interpreter file exceeds 4 MiB.".into());
    }
    Ok(bytes)
}

impl Document {
    fn open(path: PathBuf) -> Result<Self, String> {
        let original = read(&path)?;
        let program = Program::parse(&original).map_err(|why| why.to_string())?;
        Ok(Self {
            path: Some(path),
            program,
            original,
            drawing: DrawingPreferencesState::default(),
            dialog: None,
            proposal: None,
        })
    }

    fn options(&self) -> Options {
        let cfg = self.program.configuration.as_ref();
        // Preserve files with unknown drawing types. Only a Draw statement
        // requires interpreting the type.
        DrawingPreferencesState::for_program(cfg).map_or_else(
            |_| Options {
                drawing: None,
                ..DrawingPreferencesState::default().execution_options(cfg)
            },
            |state| state.execution_options(cfg),
        )
    }

    fn save(&mut self, path: &Path, source: &str) -> Result<(), String> {
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("ipr"))
        {
            return Err("Choose an Interpreter program with the .ipr extension.".into());
        }
        if self.path.as_deref() == Some(path) && read(path)? != self.original {
            return Err("The program changed on disk. Use Save As to keep your edits.".into());
        }
        if source.len() > LIMIT {
            return Err("The Interpreter program exceeds 4 MiB.".into());
        }
        let mut next = self.program.clone();
        let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
        if normalized
            != self
                .program
                .source
                .replace("\r\n", "\n")
                .replace('\r', "\n")
        {
            next.source = if self.program.source.contains("\r\n") {
                normalized.replace('\n', "\r\n")
            } else {
                normalized
            };
        }
        let bytes = next.encode().map_err(|why| why.to_string())?;
        if bytes.len() > LIMIT {
            return Err("The Interpreter file exceeds 4 MiB.".into());
        }
        tiara_formats::atomic_file::write(path, &bytes).map_err(|why| why.to_string())?;
        self.program = next;
        self.path = Some(path.to_owned());
        self.original = bytes;
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Session {
    document: Mutex<Document>,
    design: Mutex<numerical::Design>,
    allow_values: AtomicBool,
    busy: AtomicBool,
    dirty: AtomicBool,
    cancelled: Arc<AtomicBool>,
}

struct Operation<'a>(&'a Session);

impl Drop for Operation<'_> {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::Release);
    }
}

impl Session {
    pub(super) fn dirty(&self) -> bool {
        self.dirty.load(Ordering::Acquire)
    }
    pub(super) fn busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }
    fn begin(&self, exiting: &ExitPending) -> Result<Operation<'_>, String> {
        if self.busy.swap(true, Ordering::AcqRel) {
            return Err("Wait for the current Interpreter operation.".into());
        }
        let operation = Operation(self);
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        self.cancelled.store(false, Ordering::Release);
        Ok(operation)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Document>, String> {
        self.document
            .lock()
            .map_err(|_| "The Interpreter document lock failed.".into())
    }
}

#[derive(Serialize)]
pub struct Opened {
    source: String,
    path: String,
}

fn picker() -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new().add_filter("Interpreter program", &["ipr"])
}

#[tauri::command]
pub async fn open_interpreter(
    session: State<'_, Session>,
    exiting: State<'_, ExitPending>,
) -> Result<Option<Opened>, String> {
    let _operation = session.begin(&exiting)?;
    let Some(file) = picker().pick_file().await else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    let next = tauri::async_runtime::spawn_blocking(move || Document::open(path))
        .await
        .map_err(|why| why.to_string())??;
    let opened = Opened {
        source: next.program.source.clone(),
        path: file.path().display().to_string(),
    };
    *session.lock()? = next;
    Ok(Some(opened))
}

#[tauri::command]
pub async fn save_interpreter(
    session: State<'_, Session>,
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    source: String,
    save_as: bool,
) -> Result<Option<String>, String> {
    let _operation = session.begin(&exiting)?;
    let current = session.lock()?.path.clone();
    let path = if let Some(path) = current.as_ref().filter(|_| !save_as) {
        path.clone()
    } else {
        let name = current
            .as_deref()
            .and_then(Path::file_name)
            .and_then(|n| n.to_str())
            .unwrap_or("noname.ipr");
        let Some(file) = picker().set_file_name(name).save_file().await else {
            return Ok(None);
        };
        file.path().to_owned()
    };
    with_workspace(&state, |workspace| {
        workspace.protect_output_path(&path)?;
        session.lock()?.save(&path, &source)
    })?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub fn new_interpreter(
    session: State<'_, Session>,
    exiting: State<'_, ExitPending>,
) -> Result<(), String> {
    let _operation = session.begin(&exiting)?;
    *session.lock()? = Document::default();
    Ok(())
}

#[tauri::command]
pub fn interpreter_dirty(session: State<'_, Session>, dirty: bool) {
    session.dirty.store(dirty, Ordering::Release);
}

#[tauri::command]
pub fn open_interpreter_drawing(
    interpreter: State<'_, Session>,
    exiting: State<'_, ExitPending>,
) -> Result<DrawingPreferencesInfo, String> {
    let _operation = interpreter.begin(&exiting)?;
    let mut document = interpreter.lock()?;
    document.drawing =
        DrawingPreferencesState::for_program(document.program.configuration.as_ref())?;
    Ok(document.drawing.open())
}

#[tauri::command]
pub fn change_interpreter_drawing(
    interpreter: State<'_, Session>,
    exiting: State<'_, ExitPending>,
    session: String,
    action: DrawingPreferencesAction,
) -> Result<DrawingPreferencesReply, String> {
    let _operation = interpreter.begin(&exiting)?;
    let mut doc = interpreter.lock()?;
    let accept = matches!(action, DrawingPreferencesAction::Accept { .. });
    let reply = doc.drawing.change_program(&session, action)?;
    if accept && reply.info.is_none() {
        let cfg = doc
            .drawing
            .configuration(doc.program.configuration.as_ref());
        doc.program.configuration = Some(cfg);
        drop(doc);
        interpreter.dirty.store(true, Ordering::Release);
    }
    Ok(reply)
}

#[derive(Serialize)]
pub struct Execution {
    #[serde(skip_serializing_if = "Option::is_none")]
    proposal: Option<Proposal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    analysis: Option<crate::AnalysisStatus>,
    output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    diagnostic: Option<Diagnostic>,
}

#[derive(Serialize)]
struct Diagnostic {
    line: usize,
    column: usize,
    message: String,
}

impl Execution {
    fn failed(why: tiara_core::interpreter::Diagnostic) -> Self {
        Self {
            proposal: None,
            output: String::new(),
            analysis: None,
            diagnostic: Some(Diagnostic {
                line: why.line,
                column: why.column,
                message: why.message,
            }),
        }
    }
}

#[tauri::command]
pub fn interpreter_symbols(state: EditorState<'_>) -> Result<Vec<InterpreterSymbol>, String> {
    super::with_editor(&state, |editor| Ok(editor.interpreter_bindings().symbols()))
}

#[tauri::command]
pub async fn test_interpreter_signal(
    state: EditorState<'_>,
    session: String,
    source: String,
    start: f64,
    end: f64,
    subdivisions: u32,
) -> Result<Vec<[f64; 2]>, String> {
    let (owner, bindings) = super::with_editor(&state, |editor| {
        editor.check_signal_session(&session)?;
        Ok((editor.interactive_owner(), editor.interpreter_bindings()))
    })?;
    let points = tauri::async_runtime::spawn_blocking(move || {
        SignalProgram::compile(&source)?.preview(
            start,
            end,
            subdivisions,
            &bindings,
            &AtomicBool::new(false),
        )
    })
    .await
    .map_err(|why| format!("Signal worker failed: {why}"))?
    .map_err(|why| format!("Line {}, column {}: {}", why.line, why.column, why.message))?;
    super::with_editor(&state, |editor| {
        if editor.interactive_owner() != owner {
            return Err("The active circuit changed while testing the signal.".into());
        }
        editor.check_signal_session(&session)?;
        Ok(points)
    })
}

#[tauri::command]
pub async fn run_interpreter(
    state: EditorState<'_>,
    session: State<'_, Session>,
    exiting: State<'_, ExitPending>,
    source: String,
    evaluate: bool,
) -> Result<Execution, String> {
    let _operation = session.begin(&exiting)?;
    let may_propose = !evaluate && session.allow_values.load(Ordering::Acquire);
    let (owner, bindings, target) = super::with_editor(&state, |editor| {
        Ok((
            editor.interactive_owner(),
            editor.interpreter_bindings(),
            may_propose.then(|| Owner::capture(editor)),
        ))
    })?;
    let (mut options, config) = {
        let mut doc = session.lock()?;
        doc.proposal = None;
        let inputs = (doc.options(), doc.program.configuration.clone());
        drop(doc);
        inputs
    };
    options.format = Some(numerical::program_format(config.as_ref())?);
    let cancel = Arc::clone(&session.cancelled);
    let (response, drawing) = tauri::async_runtime::spawn_blocking(move || {
        let response = run_bound(&source, evaluate, &cancel, &options, &bindings);
        (response, options.drawing)
    })
    .await
    .map_err(|why| format!("Interpreter worker failed: {why}"))?;
    let Report {
        output,
        traces,
        assignments,
    } = match response {
        Ok(report) => report,
        Err(why) => return Ok(Execution::failed(why)),
    };
    let pending = if let Some(target) = target {
        let values = assignments
            .into_iter()
            .map(|(key, z)| (key, (z.re, z.im)))
            .collect();
        super::with_editor(&state, |editor| target.preview(editor, values))?
    } else {
        None
    };
    let analysis = if traces.is_empty() {
        super::with_editor(&state, |editor| {
            if editor.interactive_owner() != owner {
                return Err("The active circuit changed during execution.".into());
            }
            Ok(None)
        })?
    } else {
        let config =
            config.unwrap_or_else(|| DrawingPreferencesState::default().configuration(None));
        let drawing = drawing.ok_or("Missing Interpreter drawing settings.")?;
        Some(super::with_editor(&state, |editor| {
            if exiting.0.load(Ordering::Acquire) || session.cancelled.load(Ordering::Acquire) {
                return Err("Execution stopped.".into());
            }
            editor.publish_interpreter(&owner, &config, &drawing, traces)
        })?)
    };
    Ok(Execution {
        proposal: if let Some((request, info)) = pending {
            session.lock()?.proposal = Some(Box::new(request));
            Some(info)
        } else {
            None
        },
        output,
        diagnostic: None,
        analysis,
    })
}

#[tauri::command]
pub fn apply_interpreter_values(
    state: EditorState<'_>,
    interpreter: State<'_, Session>,
    exiting: State<'_, ExitPending>,
    id: String,
) -> Result<crate::Snapshot, String> {
    let _operation = interpreter.begin(&exiting)?;
    if !interpreter.allow_values.load(Ordering::Acquire) {
        return Err("Modifying component values is disabled.".into());
    }
    let proposal = interpreter
        .lock()?
        .proposal
        .take_if(|p| p.matches(&id))
        .ok_or("Run the program again to review component values.")?;
    super::with_snapshot(&state, |editor| proposal.apply(editor))
}

#[tauri::command]
pub fn discard_interpreter_values(
    interpreter: State<'_, Session>,
    id: String,
) -> Result<(), String> {
    interpreter.lock()?.proposal.take_if(|p| p.matches(&id));
    Ok(())
}

#[tauri::command]
pub fn stop_interpreter(session: State<'_, Session>) {
    session.cancelled.store(true, Ordering::Release);
}

#[tauri::command]
pub fn translate_equation(source: String) -> Result<String, String> {
    tiara_text::equation_program::translate(&source)
}

#[tauri::command]
pub fn help_interpreter() -> Result<(), String> {
    crate::help::show_context(Some(5001))
}
