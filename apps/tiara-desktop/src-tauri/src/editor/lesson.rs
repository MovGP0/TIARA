//! Run a task set without opening the teacher's files as student editor tabs.
//! Validate the owner and revision again after any asynchronous file operation.
use super::{Editor, Snapshot, Workspace};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use tiara_circuit::schematic_document::{Document, Sheet};
use tiara_core::interpreter::Bindings;
use tiara_core::lesson::interpreter::{Output, evaluate_bound};
use tiara_core::lesson::session::class::{Class, Display, Format, Phase, Roster, Teacher};
use tiara_core::lesson::{Kind, TaskSet, session};

mod files;

const STALE: &str = "The active exercise changed. Check the current task before trying again.";
static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Command {
    Control(Control),
    Student(session::Action),
    Teacher(Teacher),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Open,
    Reset,
    Browse,
    Load,
    Save {
        set: TaskSet,
    },
    Start {
        set: TaskSet,
        student: String,
        mode: session::Mode,
        code: String,
    },
    Interpret {
        source: String,
    },
    Export {
        format: Format,
    },
    Back,
    Close,
}

#[derive(Serialize)]
pub struct Reply {
    token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    interpreted: Option<Output>,
    #[serde(flatten)]
    stage: Stage,
}

#[derive(Serialize)]
#[serde(tag = "stage", rename_all = "camelCase")]
enum Stage {
    Author {
        #[serde(skip_serializing_if = "Option::is_none")]
        folder: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        set: Option<TaskSet>,
        #[serde(skip_serializing_if = "Option::is_none")]
        picked: Option<Picked>,
    },
    Student {
        view: session::View,
        sheet: Arc<Snapshot>,
        #[serde(skip_serializing_if = "Option::is_none")]
        measurements: Option<String>,
        elapsed: u64,
    },
    Finished {
        elapsed: u64,
    },
    Report {
        #[serde(rename = "classSize")]
        class_size: usize,
        elapsed: u64,
        report: session::Report,
    },
    Supervisor {
        roster: Roster,
    },
}

#[derive(Serialize)]
pub struct Picked {
    file: String,
    versions: Vec<u32>,
}

#[derive(Debug, Default)]
pub(super) struct Classroom {
    token: String,
    folder: Option<PathBuf>,
    set: Option<TaskSet>,
    run: Option<Run>,
}

#[derive(Debug)]
struct Circuit {
    sheet: Arc<Snapshot>,
    measurements: Option<String>,
}

impl Circuit {
    fn new(document: &Document, task: &tiara_core::lesson::Task) -> Result<Self, String> {
        let mut editor = Editor {
            sheet: Sheet::holding(document.exam_preview(task.version)?),
            ..Editor::default()
        };
        // A fault-finding task shows nominal markings and actual readings.
        // Never send the faulted netlist or the list of faulted components.
        let measurements = if matches!(task.kind, Kind::Troubleshooting) {
            let readings = editor
                .operating_point()
                .map_err(|why| format!("{} requires a solvable DC circuit. {why}", task.name))?;
            editor.sheet = Sheet::holding(document.exam_preview(0)?);
            Some(format!(
                "{readings}\nNominal connections\n{}",
                editor.netlist()
            ))
        } else {
            None
        };
        editor.refresh_symbol_projection();
        Ok(Self {
            sheet: Arc::new(editor.snapshot()),
            measurements,
        })
    }
}

pub struct Run {
    group: Class,
    circuits: Vec<Circuit>,
}

impl std::fmt::Debug for Run {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Run")
            .field("phase", &self.group.phase())
            .finish_non_exhaustive()
    }
}

impl Run {
    fn new(
        set: &TaskSet,
        folder: &Path,
        student: String,
        mode: session::Mode,
        code: String,
    ) -> Result<Self, String> {
        let documents = set.load(folder)?;
        let circuits = documents
            .iter()
            .zip(&set.tasks)
            .map(|(document, task)| Circuit::new(document, task))
            .collect::<Result<_, _>>()?;
        let session = session::Session::new(set.clone(), documents, student, mode)?;
        Ok(Self {
            group: Class::new(session, code, Instant::now())?,
            circuits,
        })
    }

    fn view(&self) -> Stage {
        match self.group.display(Instant::now()) {
            Display::Student { view, elapsed } => {
                let circuit = &self.circuits[view.current];
                Stage::Student {
                    view,
                    sheet: Arc::clone(&circuit.sheet),
                    measurements: circuit.measurements.clone(),
                    elapsed,
                }
            }
            Display::Finished { elapsed } => Stage::Finished { elapsed },
            Display::Report {
                elapsed,
                report,
                count,
            } => Stage::Report {
                elapsed,
                report,
                class_size: count,
            },
            Display::Supervisor(roster) => Stage::Supervisor { roster },
        }
    }
}

pub enum Prepared {
    Immediate(Command),
    Pick(PathBuf, Picked),
    Load(PathBuf, TaskSet),
    Save {
        folder: PathBuf,
        path: PathBuf,
        set: TaskSet,
        bytes: Vec<u8>,
    },
    Start(TaskSet, Box<Run>),
    Interpreted(Output),
    Export {
        format: Format,
        path: PathBuf,
    },
}

impl Prepared {
    pub(crate) fn interpret(source: &str, ac: bool, bindings: &Bindings) -> Result<Self, String> {
        evaluate_bound(source, ac, bindings).map(Self::Interpreted)
    }

    pub(crate) fn prepare(
        command: Command,
        folder: Option<&Path>,
        chosen: Option<&Path>,
    ) -> Result<Self, String> {
        let base = || folder.ok_or("Choose a saved circuit before saving or running the task set.");
        let path = || chosen.ok_or("No file selected.");
        match command {
            Command::Control(Control::Browse) => files::pick(folder, path()?),
            Command::Control(Control::Load) => files::load(path()?),
            Command::Control(Control::Export { format }) => files::export(format, path()?),
            Command::Control(Control::Interpret { .. }) => Err(STALE.into()),
            Command::Control(Control::Save { set }) => files::save(set, base()?, path()?),
            Command::Control(Control::Start {
                set,
                student,
                mode,
                code,
            }) => {
                let run = Run::new(&set, base()?, student, mode, code)?;
                Ok(Self::Start(set, Box::new(run)))
            }
            other => Ok(Self::Immediate(other)),
        }
    }
}

impl Classroom {
    fn authorize(&self, token: Option<&str>, command: &Command) -> Result<(), String> {
        if token != Some(self.token.as_str()) {
            return Err(STALE.into());
        }
        match (&self.run, command) {
            (
                None,
                Command::Control(
                    Control::Browse
                    | Control::Save { .. }
                    | Control::Load
                    | Control::Reset
                    | Control::Start { .. }
                    | Control::Close,
                ),
            )
            | (Some(_), Command::Teacher(_)) => Ok(()),
            (Some(run), Command::Student(_) | Command::Control(Control::Interpret { .. }))
                if run.group.phase() == Phase::Student =>
            {
                Ok(())
            }
            (Some(run), Command::Control(Control::Export { .. }))
                if run.group.phase() == Phase::Supervisor =>
            {
                Ok(())
            }
            (Some(run), Command::Control(Control::Back | Control::Close))
                if run.group.can_end() =>
            {
                Ok(())
            }
            _ => Err("That action is unavailable during this exercise.".into()),
        }
    }

    fn apply(&mut self, prepared: Prepared) -> Result<Option<Picked>, String> {
        match prepared {
            Prepared::Immediate(Command::Control(Control::Reset)) => {
                self.set = None;
                self.folder = None;
            }
            Prepared::Pick(folder, picked) => {
                self.folder = Some(folder);
                return Ok(Some(picked));
            }
            Prepared::Load(folder, set) => {
                self.folder = Some(folder);
                self.set = Some(set);
            }
            Prepared::Save {
                folder,
                set,
                path,
                bytes,
            } => {
                tiara_formats::atomic_file::write(&path, &bytes).map_err(|why| why.to_string())?;
                self.folder = Some(folder);
                self.set = Some(set);
            }
            Prepared::Start(set, run) => {
                self.set = Some(set);
                self.run = Some(*run);
            }
            Prepared::Immediate(Command::Student(action)) => {
                self.run
                    .as_mut()
                    .ok_or(STALE)?
                    .group
                    .student(action, Instant::now())?;
            }
            Prepared::Immediate(Command::Teacher(action)) => {
                self.run
                    .as_mut()
                    .ok_or(STALE)?
                    .group
                    .teacher(action, Instant::now())?;
            }
            Prepared::Export { format, path } => {
                let group = &mut self.run.as_mut().ok_or(STALE)?.group;
                let bytes = group.export(format)?;
                tiara_formats::atomic_file::write(&path, &bytes).map_err(|why| why.to_string())?;
                group.mark_exported();
            }
            Prepared::Interpreted(output) => {
                if output.submit {
                    self.run.as_mut().ok_or(STALE)?.group.student(
                        session::Action::Submit {
                            answer: output.answer,
                        },
                        Instant::now(),
                    )?;
                }
            }
            Prepared::Immediate(Command::Control(Control::Back)) => self.run = None,
            Prepared::Immediate(_) => return Err(STALE.into()),
        }
        Ok(None)
    }

    fn reply(&mut self, picked: Option<Picked>) -> Reply {
        self.token = format!("lesson-{}", NEXT_REVISION.fetch_add(1, Ordering::Relaxed));
        let stage = self.run.as_ref().map_or_else(
            || Stage::Author {
                folder: self.folder.as_ref().map(|path| files::display(path)),
                set: if picked.is_some() {
                    None
                } else {
                    self.set.clone()
                },
                picked,
            },
            Run::view,
        );
        Reply {
            token: self.token.clone(),
            interpreted: None,
            stage,
        }
    }
}

impl Workspace {
    fn check_lesson_owner(&self, owner: &str) -> Result<(), String> {
        let editor = self.active();
        if owner != editor.interactive_owner()
            || editor.sheet.inside_macro()
            || editor.native_file
            || !editor.exam_manager.visible
        {
            return Err("Open Task sets from Exam Manager on the main draft sheet.".into());
        }
        Ok(())
    }

    pub(crate) fn lesson_folder(
        &self,
        owner: &str,
        token: Option<&str>,
        command: &Command,
    ) -> Result<Option<PathBuf>, String> {
        self.check_lesson_owner(owner)?;
        if matches!(command, Command::Control(Control::Open)) && token.is_none() {
            return Ok(None);
        }
        let classroom = self.active().lesson.as_ref().ok_or(STALE)?;
        classroom.authorize(token, command)?;
        Ok(classroom.folder.clone())
    }

    pub(crate) fn lesson_inputs(
        &self,
        owner: &str,
        token: Option<&str>,
    ) -> Result<(bool, Bindings), String> {
        self.check_lesson_owner(owner)?;
        let room = self.active().lesson.as_ref().ok_or(STALE)?;
        if token != Some(room.token.as_str()) {
            return Err(STALE.into());
        }
        room.run.as_ref().ok_or(STALE)?.group.inputs()
    }

    pub(crate) fn finish_lesson_action(
        &mut self,
        owner: &str,
        token: Option<&str>,
        prepared: Prepared,
    ) -> Result<Option<Reply>, String> {
        self.check_lesson_owner(owner)?;
        if let Prepared::Save { path, .. } | Prepared::Export { path, .. } = &prepared {
            self.protect_output_path(path)?;
        }
        let slot = &mut self.active_mut().lesson;
        if matches!(
            prepared,
            Prepared::Immediate(Command::Control(Control::Open))
        ) && token.is_none()
        {
            return Ok(Some(slot.get_or_insert_with(Box::default).reply(None)));
        }
        let classroom = slot.as_mut().ok_or(STALE)?;
        if token != Some(classroom.token.as_str()) {
            return Err(STALE.into());
        }
        if matches!(
            prepared,
            Prepared::Immediate(Command::Control(Control::Close))
        ) {
            *slot = None;
            return Ok(None);
        }
        let interpreted = match &prepared {
            Prepared::Interpreted(output) => Some(output.clone()),
            _ => None,
        };
        let picked = classroom.apply(prepared)?;
        let mut reply = classroom.reply(picked);
        reply.interpreted = interpreted;
        Ok(Some(reply))
    }
}

#[cfg(test)]
mod tests;
