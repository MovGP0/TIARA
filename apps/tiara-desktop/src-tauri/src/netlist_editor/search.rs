//! Main's modeless search and grouped replacement adapters.

use serde::{Deserialize, Serialize};
use tiara_core::netlist_viewer::{
    ReplaceMode, SearchDirection, SearchOptions, SearchOutcome, find_next, replace_matches,
};

use super::{NetlistEditorState, NetlistSelectionSource};

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FindDirection {
    #[default]
    Forward,
    Backward,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetlistFindOptions {
    pub query: String,
    pub direction: FindDirection,
    pub case_sensitive: bool,
    pub whole_word: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetlistReplaceOptions {
    pub query: String,
    pub replacement: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
}

impl NetlistReplaceOptions {
    fn find_options(&self) -> NetlistFindOptions {
        NetlistFindOptions {
            query: self.query.clone(),
            direction: FindDirection::Forward,
            case_sensitive: self.case_sensitive,
            whole_word: self.whole_word,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NetlistReplaceMode {
    One,
    All,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FindOutcome {
    Found,
    NotFound,
    Replaced,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetlistFindInfo {
    pub open: bool,
    pub again_enabled: bool,
    pub replace_open: bool,
    pub options: NetlistFindOptions,
    pub replace_options: NetlistReplaceOptions,
    pub outcome: Option<FindOutcome>,
    pub replacement_count: Option<usize>,
}

impl NetlistEditorState {
    pub(super) const fn close_search(&mut self) {
        self.search.open = false;
        self.search.replace_open = false;
        self.search.outcome = None;
        self.search.replacement_count = None;
    }

    pub(super) fn find_source(
        &mut self,
        source: &NetlistSelectionSource,
        options: NetlistFindOptions,
    ) -> Result<(), String> {
        if !self.search.open {
            return Err("Open the Netlist Editor Find dialog first.".into());
        }
        self.apply_find(source, options)
    }

    pub(super) fn search_again(&mut self, source: &NetlistSelectionSource) -> Result<(), String> {
        if !self.search.again_enabled {
            return Err("Open Find before using Search Again.".into());
        }
        if let Some(options) = self.last_find.clone() {
            self.apply_find(source, options)
        } else {
            // Main search_again is a no-op before the first submitted search.
            self.validate_find_source(source)?;
            Ok(())
        }
    }

    pub(super) fn find_replacement_source(
        &mut self,
        source: &NetlistSelectionSource,
        options: NetlistReplaceOptions,
    ) -> Result<(), String> {
        if !self.search.replace_open {
            return Err("Open the Netlist Editor Replace dialog first.".into());
        }
        self.apply_find(source, options.find_options())?;
        self.search.replace_options = options;
        Ok(())
    }

    pub(super) fn replace_source(
        &mut self,
        source: &NetlistSelectionSource,
        options: NetlistReplaceOptions,
        replace_mode: NetlistReplaceMode,
    ) -> Result<(), String> {
        if !self.search.replace_open {
            return Err("Open the Netlist Editor Replace dialog first.".into());
        }
        if self.document.editor.read_only {
            return Err("This netlist source is read-only.".into());
        }
        self.validate_find_source(source)?;
        let mode = self.document.editor.selection_mode;
        self.document
            .editor
            .set_selection(source.selection.start..source.selection.end, mode);
        // FUN_01534030 maps case, whole-word and replacement flags, not backward search.
        let core_options = SearchOptions {
            query: options.query.clone(),
            replacement: options.replacement.clone(),
            case_sensitive: options.case_sensitive,
            whole_word: options.whole_word,
            replace_mode: match replace_mode {
                NetlistReplaceMode::One => ReplaceMode::One,
                NetlistReplaceMode::All => ReplaceMode::All,
            },
            ..SearchOptions::default()
        };
        let count = match replace_matches(&mut self.document.editor, &core_options) {
            SearchOutcome::Replaced(count) => Some(count),
            SearchOutcome::Found | SearchOutcome::NotFound => None,
        };
        self.search.outcome = Some(if count.is_some() {
            FindOutcome::Replaced
        } else {
            FindOutcome::NotFound
        });
        self.search.replacement_count = count;
        let confirmed = options.find_options();
        self.last_find = Some(confirmed.clone());
        self.search.options = confirmed;
        self.search.replace_options = options;
        Ok(())
    }

    fn validate_find_source(&self, source: &NetlistSelectionSource) -> Result<(), String> {
        if source.generation != self.document.reset_generation
            || source.text != self.document.editor.text
        {
            return Err("This netlist source is no longer current.".into());
        }
        let range = source.selection.start..source.selection.end;
        if self.document.editor.text.get(range).is_none() {
            return Err("Select a valid netlist source range.".into());
        }
        Ok(())
    }

    fn apply_find(
        &mut self,
        source: &NetlistSelectionSource,
        options: NetlistFindOptions,
    ) -> Result<(), String> {
        self.validate_find_source(source)?;
        let range = source.selection.start..source.selection.end;
        let mode = self.document.editor.selection_mode;
        self.document.editor.set_selection(range, mode);
        let core_options = SearchOptions {
            query: options.query.clone(),
            direction: match options.direction {
                FindDirection::Forward => SearchDirection::Forward,
                FindDirection::Backward => SearchDirection::Backward,
            },
            case_sensitive: options.case_sensitive,
            whole_word: options.whole_word,
            ..SearchOptions::default()
        };
        self.search.outcome = Some(match find_next(&mut self.document.editor, &core_options) {
            SearchOutcome::Found => FindOutcome::Found,
            SearchOutcome::NotFound | SearchOutcome::Replaced(_) => FindOutcome::NotFound,
        });
        self.last_find = Some(options.clone());
        self.search.options = options;
        self.search.replacement_count = None;
        Ok(())
    }
}

#[cfg(test)]
mod again_tests;
#[cfg(test)]
mod replace_tests;
#[cfg(test)]
mod tests;
