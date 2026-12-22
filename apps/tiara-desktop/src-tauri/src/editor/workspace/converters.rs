//! Converter sessions over main's shared catalogue and real workspace files.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_core::converter_catalogue::{ConverterRow, Message, Selection, Topology};

use super::{Snapshot, Workspace};

mod files;
pub use files::PreparedConverterFiles;

static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default)]
pub(super) struct State {
    selection: Option<Selection>,
    roots: Option<(PathBuf, PathBuf)>,
    session: Option<Session>,
}

#[derive(Debug)]
struct Session {
    context: ConverterContext,
    phase: Phase,
    before_open: Option<Selection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Searching,
    Choosing,
    Opening,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConverterContext {
    pub session: String,
    pub revision: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConverterFilters {
    pub values: [String; 6],
    pub topology: Topology,
    pub manufacturer: String,
    pub automotive: bool,
    pub pmbus: bool,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ConverterAction {
    Open,
    Search {
        context: ConverterContext,
        filters: ConverterFilters,
    },
    Select {
        context: ConverterContext,
        filters: ConverterFilters,
        row: usize,
    },
    OpenSelected {
        context: ConverterContext,
        filters: ConverterFilters,
    },
    MissingDecision {
        context: ConverterContext,
        download: bool,
    },
    Cancel {
        context: ConverterContext,
        filters: ConverterFilters,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConverterInfo {
    pub context: ConverterContext,
    pub filters: ConverterFilters,
    pub manufacturers: Vec<String>,
    pub rows: Vec<ConverterRow>,
    pub selected_row: Option<usize>,
    pub missing_example: Option<String>,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConverterReply {
    pub info: Option<ConverterInfo>,
    pub document: Option<Snapshot>,
    pub notice: Option<String>,
}

#[derive(Debug)]
pub struct ConverterTask {
    pub download_requested: bool,
    pub job: ConverterJob,
}

#[derive(Debug)]
pub enum ConverterJob {
    Ready(Box<ConverterReply>),
    Search(Box<PreparedConverterSearch>),
    Files(Box<PreparedConverterFiles>),
}

#[derive(Debug, Clone)]
pub struct PreparedConverterSearch {
    context: ConverterContext,
    selection: Selection,
}

impl PreparedConverterSearch {
    #[must_use]
    pub fn execute(mut self) -> Self {
        self.selection.update(Message::Search);
        self
    }
}

impl State {
    fn current(
        &mut self,
        context: &ConverterContext,
        phase: Phase,
    ) -> Result<&mut Session, String> {
        self.session
            .as_mut()
            .filter(|session| session.context == *context && session.phase == phase)
            .ok_or_else(|| {
                "The converter selection changed or is busy. Open Converters again.".into()
            })
    }

    fn selection(&mut self) -> Result<&mut Selection, String> {
        self.selection
            .as_mut()
            .ok_or_else(|| "No converter catalogue is open.".into())
    }

    fn validate_filters(&self, filters: &ConverterFilters) -> Result<(), String> {
        let selection = self
            .selection
            .as_ref()
            .ok_or("No converter catalogue is open.")?;
        if !selection
            .data()
            .manufacturers
            .contains(&filters.manufacturer)
        {
            return Err("Choose a manufacturer from the current catalogue.".into());
        }
        Ok(())
    }

    fn filters(&mut self, filters: ConverterFilters) -> Result<(), String> {
        self.validate_filters(&filters)?;
        let selection = self.selection()?;
        for (index, value) in filters.values.into_iter().enumerate() {
            selection.update(Message::TextChanged(index, value));
        }
        selection.update(Message::TopologySelected(filters.topology));
        selection.update(Message::ManufacturerSelected(filters.manufacturer));
        selection.update(Message::AutomotiveToggled(filters.automotive));
        selection.update(Message::PmbusToggled(filters.pmbus));
        Ok(())
    }

    fn bump(&mut self, phase: Phase) -> Result<ConverterContext, String> {
        let session = self
            .session
            .as_mut()
            .ok_or("No converter session is open.")?;
        session.context.revision = NEXT.fetch_add(1, Ordering::Relaxed);
        session.phase = phase;
        Ok(session.context.clone())
    }

    fn reply(&self, error: Option<String>) -> Result<ConverterReply, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("No converter session is open.")?;
        let data = self
            .selection
            .as_ref()
            .ok_or("No converter catalogue is open.")?
            .data();
        Ok(ConverterReply {
            info: Some(ConverterInfo {
                context: session.context.clone(),
                filters: ConverterFilters {
                    values: data.values.clone(),
                    topology: data.topology,
                    manufacturer: data.manufacturers[data.selected_manufacturer].clone(),
                    automotive: data.automotive,
                    pmbus: data.pmbus,
                },
                manufacturers: data.manufacturers.to_vec(),
                rows: data.rows.to_vec(),
                selected_row: data.selected_row,
                missing_example: data.pending_missing_example.map(str::to_owned),
                status: data.status.into(),
                error: error.or_else(|| data.rebuilding.then(|| data.status.into())),
            }),
            document: None,
            notice: None,
        })
    }

    fn restore_open(&mut self) {
        if let Some(before) = self
            .session
            .as_mut()
            .and_then(|session| session.before_open.take())
        {
            self.selection = Some(before);
        }
    }

    fn close(&mut self, document: Option<Snapshot>) -> ConverterReply {
        self.restore_open();
        self.session = None;
        ConverterReply {
            info: None,
            document,
            notice: None,
        }
    }
}

impl Workspace {
    /// # Errors
    /// An unavailable installation is named; the working directory is not a fallback catalogue.
    pub fn begin_converters(
        &mut self,
        root: Option<PathBuf>,
        examples: Option<PathBuf>,
    ) -> Result<ConverterTask, String> {
        let root = root.ok_or("No installed converter catalogue was found.")?;
        let examples = examples.unwrap_or_else(|| root.join("Examples"));
        self.converters.restore_open();
        let fresh = self.converters.roots.as_ref() != Some(&(root.clone(), examples.clone()));
        if fresh {
            self.converters.selection = Some(Selection::at(root.clone(), examples.clone()));
            self.converters.roots = Some((root, examples));
        }
        let revision = NEXT.fetch_add(1, Ordering::Relaxed);
        self.converters.session = Some(Session {
            context: ConverterContext {
                session: format!("converters-{revision}"),
                revision,
            },
            phase: Phase::Idle,
            before_open: None,
        });
        let job = if fresh {
            self.converter_search_job()?
        } else {
            ConverterJob::Ready(Box::new(self.converters.reply(None)?))
        };
        Ok(ConverterTask {
            download_requested: false,
            job,
        })
    }

    /// # Errors
    /// Refuses stale replies, invalid rows, and actions during another operation.
    pub fn converters_action(&mut self, action: ConverterAction) -> Result<ConverterTask, String> {
        let mut download_requested = false;
        let job = match action {
            ConverterAction::Open => {
                return Err("Start Converters with its catalogue directory.".into());
            }
            ConverterAction::Search { context, filters } => {
                self.converters.current(&context, Phase::Idle)?;
                self.converters.filters(filters)?;
                self.converter_search_job()?
            }
            ConverterAction::Select {
                context,
                filters,
                row,
            } => {
                self.converters.current(&context, Phase::Idle)?;
                if row >= self.converters.selection()?.data().rows.len() {
                    return Err("That converter row no longer exists.".into());
                }
                self.converters.filters(filters)?;
                self.converters
                    .selection()?
                    .update(Message::RowSelected(row));
                self.converters.bump(Phase::Idle)?;
                ConverterJob::Ready(Box::new(self.converters.reply(None)?))
            }
            ConverterAction::OpenSelected { context, filters } => {
                self.converters.current(&context, Phase::Idle)?;
                self.converters.filters(filters)?;
                let before = self.converters.selection()?.clone();
                self.converters.current(&context, Phase::Idle)?.before_open = Some(before);
                self.converters.selection()?.update(Message::Open);
                self.converter_open_step()?
            }
            ConverterAction::MissingDecision { context, download } => {
                self.converters.current(&context, Phase::Choosing)?;
                self.converters
                    .selection()?
                    .update(Message::MissingExampleDecision(download));
                download_requested = self
                    .converters
                    .selection()?
                    .take_download_request()
                    .is_some();
                self.converter_open_step()?
            }
            ConverterAction::Cancel { context, filters } => {
                let phase = self
                    .converters
                    .session
                    .as_ref()
                    .map(|session| session.phase);
                if !matches!(phase, Some(Phase::Idle | Phase::Choosing)) {
                    return Err("The converter operation is still running.".into());
                }
                self.converters
                    .current(&context, phase.ok_or("No converter session is open.")?)?;
                self.converters.validate_filters(&filters)?;
                self.converters.restore_open();
                self.converters.filters(filters)?;
                ConverterJob::Ready(Box::new(self.converters.close(None)))
            }
        };
        Ok(ConverterTask {
            download_requested,
            job,
        })
    }

    fn converter_search_job(&mut self) -> Result<ConverterJob, String> {
        let context = self.converters.bump(Phase::Searching)?;
        Ok(ConverterJob::Search(Box::new(PreparedConverterSearch {
            context,
            selection: self.converters.selection()?.clone(),
        })))
    }

    /// # Errors
    /// Old and duplicate search completions cannot replace the current rows.
    pub fn finish_converter_search(
        &mut self,
        prepared: PreparedConverterSearch,
    ) -> Result<ConverterReply, String> {
        self.converters
            .current(&prepared.context, Phase::Searching)?;
        self.converters.selection = Some(prepared.selection);
        self.converters.bump(Phase::Idle)?;
        self.converters.reply(None)
    }

    /// # Errors
    /// A failed worker is recoverable only for the request that started it.
    pub fn fail_converter_search(
        &mut self,
        prepared: &PreparedConverterSearch,
        error: String,
    ) -> Result<ConverterReply, String> {
        self.converters
            .current(&prepared.context, Phase::Searching)?;
        self.converters.bump(Phase::Idle)?;
        self.converters.reply(Some(error))
    }

    fn converter_open_step(&mut self) -> Result<ConverterJob, String> {
        if self
            .converters
            .selection()?
            .data()
            .pending_missing_example
            .is_some()
        {
            self.converters.bump(Phase::Choosing)?;
            return Ok(ConverterJob::Ready(Box::new(self.converters.reply(None)?)));
        }
        let data = self.converters.selection()?.data();
        if data.modal_result != 1 || data.selected_paths.is_empty() {
            return Ok(ConverterJob::Ready(Box::new(self.converters.close(None))));
        }
        let paths = data.selected_paths.to_vec();
        let context = self.converters.bump(Phase::Opening)?;
        Ok(ConverterJob::Files(Box::new(
            self.prepare_converter_files(context, paths),
        )))
    }
}

#[cfg(test)]
mod tests;
