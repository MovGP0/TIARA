//! Shared catalogue matching, inventory output, and result-list type-ahead.

use serde::{Deserialize, Serialize};

pub const MAX_PATTERN_CHARACTERS: usize = 255;
pub const INCREMENTAL_SEARCH_TIMEOUT_MS: i32 = 2000;
pub const INCREMENTAL_SEARCH_MAX_LENGTH: usize = 0x32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(usize)]
pub enum MatchPosition {
    Start,
    Anywhere,
    End,
}

impl MatchPosition {
    pub const ALL: [Self; 3] = [Self::Start, Self::Anywhere, Self::End];
}

impl std::fmt::Display for MatchPosition {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(["start", "anywhere", "end"][*self as usize])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogPass {
    Tina,
    Shared,
    AllMacros,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub component_id: u32,
    pub name: String,
    pub category: String,
    pub pass: CatalogPass,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub component_id: u32,
    pub name: String,
    pub category: String,
}

pub trait CatalogueInventorySource {
    fn append_tina_models(&self, lines: &mut Vec<String>) -> usize;
    fn append_shared_catalogue(&self, lines: &mut Vec<String>) -> usize;
}

/// Shared matching from the search path in `FUN_01BAC450`.
#[must_use]
pub fn search(
    catalogue: &[CatalogEntry],
    query: &str,
    position: Option<MatchPosition>,
) -> Vec<SearchResult> {
    let Some(position) = position else {
        return Vec::new();
    };
    let pattern: String = query
        .to_ascii_uppercase()
        .chars()
        .take(MAX_PATTERN_CHARACTERS)
        .collect();
    let mut results = Vec::new();
    for pass in [
        CatalogPass::Tina,
        CatalogPass::Shared,
        CatalogPass::AllMacros,
    ] {
        results.extend(
            catalogue
                .iter()
                .filter(|entry| entry.pass == pass)
                .filter(|entry| component_name_matches(&entry.name, &pattern, position))
                .map(|entry| SearchResult {
                    component_id: entry.component_id,
                    name: entry.name.clone(),
                    category: entry.category.clone(),
                }),
        );
    }
    results
}

/// Tests a normalized pattern with the recovered first-occurrence End rule.
#[must_use]
pub fn component_name_matches(candidate: &str, pattern: &str, position: MatchPosition) -> bool {
    if pattern.is_empty() {
        return false;
    }
    let candidate = candidate.to_ascii_uppercase();
    let Some(first_position) = candidate.find(pattern) else {
        return false;
    };
    match position {
        MatchPosition::Start => first_position == 0,
        MatchPosition::Anywhere => true,
        MatchPosition::End => {
            pattern.len() < candidate.len()
                && first_position == candidate.len().saturating_sub(pattern.len())
        }
    }
}

/// Inventory text used by the Save List path in `FUN_01BAD2E0`.
#[must_use]
pub fn build_catalogue_inventory(source: &impl CatalogueInventorySource) -> String {
    let mut lines = vec![
        String::new(),
        "****************************************************".to_owned(),
        "********** Components in TINA catalogue ************".to_owned(),
        "****************************************************".to_owned(),
    ];
    let tina_count = source.append_tina_models(&mut lines);
    let shared_count = source.append_shared_catalogue(&mut lines);
    lines.push(String::new());
    lines.push(String::new());
    lines.push(format!(
        "#Total number of components: {}",
        tina_count + shared_count
    ));
    let mut text = lines.join("\r\n");
    text.push_str("\r\n");
    text
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IncrementalSearch {
    prefix: String,
    last_keystroke_ms: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "prefix", rename_all = "camelCase")]
pub enum IncrementalSearchOutcome {
    Ignored,
    Cleared,
    Search(String),
}

impl IncrementalSearch {
    #[must_use]
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The recovered result-list type-ahead handler, `FUN_01BAD060`.
    pub fn apply_key(&mut self, key: char, now_ms: i32) -> IncrementalSearchOutcome {
        if key == '\u{8}' || key == '\u{1b}' {
            self.prefix.clear();
            return IncrementalSearchOutcome::Cleared;
        }
        if !(' '..='\u{ff}').contains(&key) {
            return IncrementalSearchOutcome::Ignored;
        }
        if now_ms.wrapping_sub(self.last_keystroke_ms) > INCREMENTAL_SEARCH_TIMEOUT_MS {
            self.prefix.clear();
        }
        self.last_keystroke_ms = now_ms;
        if self.prefix.chars().count() < INCREMENTAL_SEARCH_MAX_LENGTH {
            self.prefix.push(key);
        }
        IncrementalSearchOutcome::Search(self.prefix.clone())
    }
}

#[cfg(test)]
#[path = "component_finder_tests.rs"]
mod tests;
