use std::path::{Path, PathBuf};

pub const TITLE: &str = "Select Tina folder";
pub const SCREENSHOT: &str = "screenshots/Select_Tina_Folder.png";
pub const FORM_RESOURCE: &str = "frmSelectTinaFolder";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01c44300");
use iced::widget::{button, checkbox, column, row, scrollable, text, tooltip};
use iced::{Element, Length, Task};
use rfd::AsyncFileDialog;

pub use tiara_core::tina_migration::*;

const BROWSE_ROW_CAPTION: &str = "Browse for another TINA installation...";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ImportStatus {
    #[default]
    Idle,
    Copying,
    NothingToCopy,
    Completed,
    Failed(String),
}

#[derive(Debug, Clone)]
pub enum Message {
    InstallationSelected(usize),
    BrowsePressed,
    BrowseFinished(Option<Installation>),
    IncludeExamplesChanged(bool),
    ImportPressed,
    ImportFinished(Result<ImportOutcome, ImportError>),
    OpenLogAnswered(bool),
    LogOpenFinished(Result<(), ImportError>),
    CancelPressed,
}

#[derive(Debug, Default)]
pub struct Window {
    installations: Vec<Installation>,
    browsed_installation: Option<Installation>,
    selected_installation: Option<usize>,
    destination: Option<ImportDestination>,
    request: Option<ImportRequest>,
    include_examples: bool,
    status: ImportStatus,
    completed_outcome: Option<ImportOutcome>,
    awaiting_open_log_answer: bool,
    close_requested: bool,
}

impl Window {
    #[must_use]
    pub fn new(request: ImportRequest) -> Self {
        Self {
            include_examples: request.include_examples,
            request: Some(request),
            ..Self::default()
        }
    }

    pub fn open_standard(&mut self) {
        self.open_with_installations(standard_installations(), ImportDestination::standard());
    }

    pub fn open_with_installations(
        &mut self,
        installations: Vec<Installation>,
        destination: ImportDestination,
    ) {
        self.installations = installations;
        self.browsed_installation = None;
        self.selected_installation = None;
        self.destination = Some(destination);
        self.request = None;
        self.include_examples = false;
        self.status = ImportStatus::Idle;
        self.completed_outcome = None;
        self.awaiting_open_log_answer = false;
        self.close_requested = false;
    }

    #[must_use]
    pub const fn status(&self) -> &ImportStatus {
        &self.status
    }

    #[must_use]
    pub const fn is_awaiting_open_log_answer(&self) -> bool {
        self.awaiting_open_log_answer
    }

    #[must_use]
    pub fn installations(&self) -> &[Installation] {
        &self.installations
    }

    #[must_use]
    pub const fn selected_installation(&self) -> Option<usize> {
        self.selected_installation
    }

    #[must_use]
    pub const fn is_configured(&self) -> bool {
        self.destination.is_some()
    }

    #[must_use]
    pub const fn can_import(&self) -> bool {
        self.request.is_some() && !matches!(self.status, ImportStatus::Copying)
    }

    #[must_use]
    pub const fn close_requested(&self) -> bool {
        self.close_requested
    }

    #[must_use]
    pub const fn take_close_requested(&mut self) -> bool {
        let requested = self.close_requested;
        self.close_requested = false;
        requested
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::InstallationSelected(index) => {
                self.select_installation(index);
                Task::none()
            }
            Message::BrowsePressed => self.browse_for_installation(),
            Message::BrowseFinished(installation) => {
                if let Some(installation) = installation {
                    self.select_browsed_installation(installation);
                }
                Task::none()
            }
            Message::IncludeExamplesChanged(value) => {
                self.include_examples = value;
                self.refresh_request();
                Task::none()
            }
            Message::ImportPressed => self.start_import(),
            Message::ImportFinished(result) => {
                self.finish_import(result);
                Task::none()
            }
            Message::OpenLogAnswered(answer_yes) => self.answer_open_log(answer_yes),
            Message::LogOpenFinished(result) => {
                if let Err(error) = result {
                    self.status = ImportStatus::Failed(error.to_string());
                }
                Task::none()
            }
            Message::CancelPressed => {
                self.close_requested = true;
                Task::none()
            }
        }
    }

    fn select_installation(&mut self, index: usize) {
        if index >= self.installations.len() {
            return;
        }
        self.selected_installation = Some(index);
        self.refresh_request();
    }

    fn select_browsed_installation(&mut self, installation: Installation) {
        self.browsed_installation = Some(installation);
        self.selected_installation = Some(self.installations.len());
        self.refresh_request();
    }

    fn refresh_request(&mut self) {
        let Some(destination) = &self.destination else {
            return;
        };
        let installation = self.selected_installation.and_then(|index| {
            self.installations
                .get(index)
                .or(self.browsed_installation.as_ref())
        });
        self.request = installation.and_then(|installation| {
            installation.import_request(destination, self.include_examples)
        });
    }

    fn browse_for_installation(&self) -> Task<Message> {
        let current = self
            .destination
            .as_ref()
            .map(|destination| destination.folders.tina.clone())
            .unwrap_or_default();
        Task::perform(
            choose_valid_installation_folder(current),
            Message::BrowseFinished,
        )
    }

    fn start_import(&mut self) -> Task<Message> {
        let Some(mut request) = self.request.clone() else {
            return Task::none();
        };
        if self.status == ImportStatus::Copying {
            return Task::none();
        }

        request.include_examples = self.include_examples;
        self.status = ImportStatus::Copying;
        self.completed_outcome = None;
        self.awaiting_open_log_answer = false;
        Task::perform(
            async move {
                let mut host = StandardMigrationHost;
                import_missing_files(&mut host, &request)
            },
            Message::ImportFinished,
        )
    }

    fn finish_import(&mut self, result: Result<ImportOutcome, ImportError>) {
        match result {
            Ok(ImportOutcome::NothingToCopy) => {
                self.status = ImportStatus::NothingToCopy;
                self.completed_outcome = Some(ImportOutcome::NothingToCopy);
                self.awaiting_open_log_answer = false;
            }
            Ok(outcome @ ImportOutcome::Copied { .. }) => {
                self.status = ImportStatus::Completed;
                self.awaiting_open_log_answer = true;
                self.completed_outcome = Some(outcome);
            }
            Err(error) => {
                self.status = ImportStatus::Failed(error.to_string());
                self.completed_outcome = None;
                self.awaiting_open_log_answer = false;
            }
        }
    }

    fn answer_open_log(&mut self, answer_yes: bool) -> Task<Message> {
        if !self.awaiting_open_log_answer {
            return Task::none();
        }
        self.awaiting_open_log_answer = false;
        let Some(path) = self
            .completed_outcome
            .as_ref()
            .and_then(ImportOutcome::log_path)
            .map(Path::to_path_buf)
        else {
            return Task::none();
        };
        if !answer_yes {
            return Task::none();
        }

        Task::perform(
            async move {
                let mut host = StandardMigrationHost;
                host.open_log(&path)
            },
            Message::LogOpenFinished,
        )
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let import_button = if self.can_import() {
            button("Go!").on_press(Message::ImportPressed)
        } else {
            button("Go!")
        };
        let status = match &self.status {
            ImportStatus::Idle => "Select an earlier TINA installation.".to_owned(),
            ImportStatus::Copying => "Copy in progress".to_owned(),
            ImportStatus::NothingToCopy => "Nothing to copy".to_owned(),
            ImportStatus::Completed => "Import completed".to_owned(),
            ImportStatus::Failed(message) => message.clone(),
        };
        let mut content = column![text("Import Libraries, Examples and Designs")].spacing(10);
        if self.destination.is_some() {
            let mut choices = column![].spacing(4);
            for (index, installation) in self.installations.iter().enumerate() {
                let marker = if self.selected_installation == Some(index) {
                    "●"
                } else {
                    "○"
                };
                let choice = button(text(format!("{marker} {}", installation.display_name)))
                    .on_press(Message::InstallationSelected(index))
                    .width(Length::Fill);
                choices = choices.push(
                    tooltip(
                        choice,
                        text(installation.hint()).size(12),
                        tooltip::Position::Bottom,
                    )
                    .gap(4),
                );
            }
            let browse_index = self.installations.len();
            let browse_caption = self
                .browsed_installation
                .as_ref()
                .map_or(BROWSE_ROW_CAPTION, |installation| {
                    installation.display_name.as_str()
                });
            let marker = if self.selected_installation == Some(browse_index) {
                "●"
            } else {
                "○"
            };
            choices = choices.push(
                button(text(format!("{marker} {browse_caption}")))
                    .on_press(Message::BrowsePressed)
                    .width(Length::Fill),
            );
            content = content
                .push(text(
                    "Select an earlier version of TINA to import Libraries, Examples and Designs",
                ))
                .push(scrollable(choices).height(Length::Fixed(190.0)));
        }
        content = content
            .push(
                checkbox("Include Examples and Designs", self.include_examples)
                    .on_toggle(Message::IncludeExamplesChanged),
            )
            .push(
                row![
                    import_button,
                    button("Cancel").on_press(Message::CancelPressed)
                ]
                .spacing(8),
            )
            .push(text(status));
        if self.awaiting_open_log_answer {
            content = content.push(
                row![
                    text("Open Library Import.log?"),
                    button("Yes").on_press(Message::OpenLogAnswered(true)),
                    button("No").on_press(Message::OpenLogAnswered(false)),
                ]
                .spacing(8),
            );
        }
        content.into()
    }
}

async fn choose_valid_installation_folder(current: PathBuf) -> Option<Installation> {
    while let Some(selected) = AsyncFileDialog::new()
        .set_title("Select an earlier TINA installation")
        .pick_folder()
        .await
    {
        if let Some(installation) = installation_from_folder(selected.path(), &current) {
            return Some(installation);
        }
    }
    None
}

#[cfg(test)]
mod select_tina_folder_tests;
