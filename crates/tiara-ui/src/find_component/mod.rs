use std::fs;
use std::io;
use std::path::Path;

use iced::widget::{button, column, container, pick_list, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

// The compatibility exports preserve the original finder API. The shared
// FUN_01BAC450 matcher, FUN_01BAD2E0 inventory, and IncrementalSearch::apply_key
// (FUN_01BAD060) implementation now live in tiara-core.
use tiara_core::component_finder::build_catalogue_inventory;
#[cfg(test)]
use tiara_core::component_finder::component_name_matches;
pub use tiara_core::component_finder::{
    CatalogEntry, CatalogPass, CatalogueInventorySource, INCREMENTAL_SEARCH_MAX_LENGTH,
    INCREMENTAL_SEARCH_TIMEOUT_MS, IncrementalSearch, IncrementalSearchOutcome, MatchPosition,
    SearchResult,
};

use crate::shared::window_shell;

pub const TITLE: &str = "Find Component";
pub const SCREENSHOT: &str = "screenshots/Find_Component_Window.png";
pub const FORM_RESOURCE: &str = "ComponentFinder";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01bacc80");
const STATUS: &str = "Component catalogue search";

struct EmptyInventorySource;

impl CatalogueInventorySource for EmptyInventorySource {
    fn append_tina_models(&self, _lines: &mut Vec<String>) -> usize {
        0
    }

    fn append_shared_catalogue(&self, _lines: &mut Vec<String>) -> usize {
        0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    QueryChanged(String),
    MatchPositionChanged(MatchPosition),
    Search,
    SelectResult(usize),
    Insert,
    SaveList,
}

#[derive(Debug)]
pub struct Window {
    query: String,
    match_position: Option<MatchPosition>,
    catalogue: Vec<CatalogEntry>,
    backing_results: Vec<SearchResult>,
    visible_results: Vec<SearchResult>,
    selected_result: Option<usize>,
    insertion_blocked: bool,
    insert_enabled: bool,
    position_label: String,
    position_label_visible: bool,
    visible_capacity: usize,
    query_history: Vec<String>,
    no_match_message: Option<String>,
}

impl Default for Window {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl Window {
    #[must_use]
    pub fn new(catalogue: Vec<CatalogEntry>) -> Self {
        Self {
            query: String::new(),
            match_position: None,
            catalogue,
            backing_results: Vec::new(),
            visible_results: Vec::new(),
            selected_result: None,
            insertion_blocked: false,
            insert_enabled: false,
            position_label: "0/0".to_owned(),
            position_label_visible: false,
            visible_capacity: 8,
            query_history: Vec::new(),
            no_match_message: None,
        }
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::QueryChanged(query) => {
                self.query = query;
                self.invalidate_visible_results();
            }
            Message::MatchPositionChanged(position) => {
                self.match_position = Some(position);
                self.invalidate_visible_results();
            }
            Message::Search => self.search_catalogues(),
            Message::SelectResult(index) => {
                self.selected_result = (index < self.visible_results.len()).then_some(index);
                self.update_position_label();
            }
            Message::Insert => {
                let _ = self.insert_selected_result();
            }
            Message::SaveList => {
                // The application shell has not supplied a file-dialog path.
                // Preserve the recovered cancel behavior until it does.
                let _ = Self::save_catalogue_inventory(None, &EmptyInventorySource);
            }
        }
    }

    /// Searches the three ordered catalogue passes and rebuilds the visible
    /// results. This ports Ghidra function `FUN_01bac450` at `0x01BAC450`.
    pub fn search_catalogues(&mut self) {
        self.backing_results.clear();
        self.visible_results.clear();
        self.selected_result = None;
        self.no_match_message = None;

        self.backing_results =
            tiara_core::component_finder::search(&self.catalogue, &self.query, self.match_position);

        self.visible_results.clone_from(&self.backing_results);
        self.insert_enabled = !self.visible_results.is_empty() && !self.insertion_blocked;
        self.selected_result = (!self.visible_results.is_empty()).then_some(0);
        self.position_label_visible = self.visible_results.len() > self.visible_capacity;
        self.update_position_label();

        if self.visible_results.is_empty() {
            self.no_match_message = Some(format!("No component matches '{}'.", self.query));
        } else if !self
            .query_history
            .iter()
            .any(|query| query.eq_ignore_ascii_case(&self.query))
        {
            self.query_history.insert(0, self.query.clone());
        }
    }

    /// Clears only the visible result state and restores Search as the default
    /// action. This ports Ghidra function `FUN_01bacf50` at `0x01BACF50`.
    pub fn invalidate_visible_results(&mut self) {
        self.visible_results.clear();
        self.selected_result = None;
        self.insert_enabled = false;
    }

    /// Publishes the selected result identifier unless insertion is blocked.
    /// This ports Ghidra function `FUN_01bacfd0` at `0x01BACFD0`.
    #[must_use]
    pub fn publish_selected_result(&self) -> Option<u32> {
        if self.insertion_blocked {
            return None;
        }
        self.selected_result
            .and_then(|selected| self.visible_results.get(selected))
            .map(|result| result.component_id)
    }

    /// Delegates Insert to the shared selected-result transfer. This ports
    /// Ghidra function `FUN_01bad1e0` at `0x01BAD1E0`.
    #[must_use]
    pub fn insert_selected_result(&self) -> Option<u32> {
        self.publish_selected_result()
    }

    /// Updates the one-based selected-position label. This ports Ghidra
    /// function `FUN_01bad1f0` at `0x01BAD1F0`.
    pub fn update_position_label(&mut self) {
        let position = self.selected_result.map_or(0, |index| index + 1);
        self.position_label = format!("{position}/{}", self.visible_results.len());
    }

    /// Saves a complete catalogue inventory after a file choice is accepted.
    /// This ports Ghidra function `FUN_01bad2e0` at `0x01BAD2E0`.
    ///
    /// Rust's standard file API supplies the create, truncate, and complete
    /// write behavior, so no additional file crate is required.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the accepted target cannot be written.
    pub fn save_catalogue_inventory(
        path: Option<&Path>,
        source: &impl CatalogueInventorySource,
    ) -> io::Result<bool> {
        let Some(path) = path else {
            return Ok(false);
        };
        let text = build_catalogue_inventory(source);
        fs::write(path, text)?;
        Ok(true)
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let menu = window_shell::empty_menu();
        let insert_button = button("Insert...");
        let insert_button = if self.insert_enabled {
            insert_button.on_press(Message::Insert)
        } else {
            insert_button
        };
        let toolbar: Element<'_, Message> = container(
            row![
                button("Search...").on_press(Message::Search),
                insert_button,
                button("Save List...").on_press(Message::SaveList),
            ]
            .spacing(4),
        )
        .padding([3, 6])
        .width(Length::Fill)
        .into();

        let result_rows = self
            .visible_results
            .iter()
            .enumerate()
            .map(|(index, result)| {
                Element::from(
                    button(text(format!("{}    {}", result.name, result.category)))
                        .width(Length::Fill)
                        .on_press(Message::SelectResult(index)),
                )
            })
            .collect::<Vec<_>>();

        let body: Element<'_, Message> = container(scrollable(
            column![
                row![
                    text("Component to find").width(Length::FillPortion(2)),
                    text_input("", &self.query)
                        .on_input(Message::QueryChanged)
                        .width(Length::FillPortion(3)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    text("Match at").width(Length::FillPortion(2)),
                    pick_list(
                        MatchPosition::ALL,
                        self.match_position,
                        Message::MatchPositionChanged
                    )
                    .width(Length::FillPortion(3)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text(if self.position_label_visible {
                    &self.position_label
                } else {
                    ""
                }),
                column(result_rows).spacing(4),
                text(self.no_match_message.as_deref().unwrap_or_default()),
            ]
            .spacing(8),
        ))
        .padding(18)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        window_shell::frame(TITLE, menu, toolbar, body, STATUS)
    }
}

pub const HELP_CONTEXT: u32 = 0x0468;

/// The recovered separator the private result list stores.
pub const RESULT_LIST_SEPARATOR: char = '|';

/// The caption and status the double-click search window shows.
pub const SEARCH_WINDOW_TITLE: &str = "Searching...";
pub const SEARCH_WINDOW_STATUS: &str = "Searching in the library...";

pub trait ComponentFinderCreateHost {
    /// Saves the tree's current notification handler and installs the dialog's.
    fn install_tree_handler(&mut self);

    /// Blends the three designed form colours.
    fn blend_form_colors(&mut self);

    /// Attaches the shared image list to the parts list.
    fn attach_shared_images(&mut self);

    /// Creates the private result list with its separator.
    fn create_result_list(&mut self, separator: char);

    /// The file name the open dialog currently shows.
    fn current_dialog_file_name(&mut self) -> String;

    /// Writes the rebuilt file name back to the open dialog.
    fn set_dialog_file_name(&mut self, name: &str);

    fn set_help_context(&mut self, context: u32);

    /// Creates the catalog reader the search uses.
    fn create_catalog_reader(&mut self);
}

/// Implements Ghidra function `FUN_01BACC80` at `0x01BACC80`.
///
/// Prepares one Find Component session: it takes over the tree's notification
/// handler after saving the previous one, blends the three designed form
/// colours, attaches the shared image list to the parts list, creates the
/// private result list with its recovered separator, rebuilds the open dialog's
/// file name against the settings directory, assigns the help context, and
/// creates the catalog reader.
///
/// The handler searches nothing and reads no catalog; the first search happens
/// only when the user asks for one.
pub fn create_component_finder(host: &mut impl ComponentFinderCreateHost) -> String {
    host.install_tree_handler();
    host.blend_form_colors();
    host.attach_shared_images();
    host.create_result_list(RESULT_LIST_SEPARATOR);

    let name = host.current_dialog_file_name();
    host.set_dialog_file_name(&name);
    host.set_help_context(HELP_CONTEXT);
    host.create_catalog_reader();
    name
}

pub trait ComponentFinderTeardownHost {
    /// Releases every result object and then the private list itself.
    fn release_result_list(&mut self);

    /// Clears the shared image list and reattaches it from the parts list.
    fn reset_shared_images(&mut self);

    /// Puts the saved tree notification handler back.
    fn restore_tree_handler(&mut self);
}

/// Implements Ghidra function `FUN_01BACE90` at `0x01BACE90`.
///
/// Tears the session down in the reverse of the create order: the private
/// result list and everything in it is released, the shared image list is
/// cleared and reattached from the parts list, and the tree's original
/// notification handler is restored.
///
/// Restoring the handler last matters, because the other two steps still run
/// through the dialog's own handler. Nothing is saved.
pub fn destroy_component_finder(host: &mut impl ComponentFinderTeardownHost) {
    host.release_result_list();
    host.reset_shared_images();
    host.restore_tree_handler();
}

/// One row of the parts list and the record its info tip reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartsListRow {
    pub name: String,
    /// The description stored on the row's own record.
    pub description: String,
}

/// Implements Ghidra function `FUN_01BAD040` at `0x01BAD040`.
///
/// Answers the parts list's info-tip request with the description stored on the
/// hovered row's own record. The recovered handler formats nothing, truncates
/// nothing, and consults no catalog, so a row without a description shows an
/// empty tip.
#[must_use]
pub fn parts_info_tip(row: &PartsListRow) -> String {
    row.description.clone()
}

pub trait LibrarySearchHost {
    /// The file the open dialog has selected. `None` is the recovered
    /// no-selection branch.
    fn selected_library_file(&mut self) -> Option<String>;

    /// Shows the modal progress window with its recovered caption and status.
    fn show_search_window(&mut self, title: &str, status: &str);

    /// Lets the application process pending messages so the window paints.
    fn process_application_messages(&mut self);

    /// Runs the catalog search for one library file.
    fn search_library(&mut self, file: &str);

    fn close_search_window(&mut self);
}

/// Implements Ghidra function `FUN_01BAD590` at `0x01BAD590`.
///
/// Searches the selected library when the dialog is double-clicked.
///
/// With nothing selected the handler does nothing at all: no window appears and
/// no search runs. Otherwise the progress window is shown with its recovered
/// caption and status, the application is given a chance to paint it, the
/// search runs, and the window is destroyed afterwards.
///
/// The recovered handler has no local error handler around the search, so a
/// failure there leaves the progress window destroyed only by the normal path.
pub fn search_selected_library(host: &mut impl LibrarySearchHost) -> bool {
    let Some(file) = host.selected_library_file() else {
        return false;
    };

    host.show_search_window(SEARCH_WINDOW_TITLE, SEARCH_WINDOW_STATUS);
    host.process_application_messages();
    host.search_library(&file);
    host.close_search_window();
    true
}

impl Window {
    /// Implements Ghidra function `FUN_01BAD1D0` at `0x01BAD1D0`.
    ///
    /// The catalogue combo's change handler delegates straight to the shared
    /// result refresh. It reads no combo text of its own and starts no search,
    /// so switching catalogues only repaints what is already known.
    pub fn catalogue_selection_changed(&mut self) {
        self.invalidate_visible_results();
    }
}

#[cfg(test)]
mod find_component_tests;
