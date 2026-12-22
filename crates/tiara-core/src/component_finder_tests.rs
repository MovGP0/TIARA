use super::*;

fn entry(id: u32, name: &str, pass: CatalogPass) -> CatalogEntry {
    CatalogEntry {
        component_id: id,
        name: name.into(),
        category: "Devices".into(),
        pass,
    }
}

#[test]
fn search_preserves_ordered_passes_and_source_order_without_deduplicating() {
    let entries = [
        entry(1, "AMP B", CatalogPass::AllMacros),
        entry(2, "amp A", CatalogPass::Tina),
        entry(3, "AMP A", CatalogPass::Shared),
        entry(4, "AMP B", CatalogPass::Tina),
    ];
    assert_eq!(
        search(&entries, "amp", Some(MatchPosition::Start))
            .iter()
            .map(|entry| entry.component_id)
            .collect::<Vec<_>>(),
        [2, 4, 3, 1]
    );
    assert!(search(&entries, "amp", None).is_empty());
    assert!(search(&entries, "", Some(MatchPosition::Anywhere)).is_empty());
}

#[test]
fn end_matching_retains_the_recovered_first_occurrence_and_length_limits() {
    assert!(component_name_matches(
        "FAST OPAMP",
        "OPAMP",
        MatchPosition::End
    ));
    assert!(!component_name_matches(
        "OPAMP",
        "OPAMP",
        MatchPosition::End
    ));
    assert!(!component_name_matches(
        "OPAMP OPAMP",
        "OPAMP",
        MatchPosition::End
    ));
    assert!(!component_name_matches(
        "OPAMP FAST",
        "OPAMP",
        MatchPosition::End
    ));
    assert!(component_name_matches(
        "fast opamp",
        "OPAMP",
        MatchPosition::Anywhere
    ));
}

#[test]
fn pattern_length_is_limited_by_characters_and_whitespace_is_not_trimmed() {
    let name = "é".repeat(MAX_PATTERN_CHARACTERS);
    let entries = [entry(1, &name, CatalogPass::Tina)];
    assert_eq!(
        search(
            &entries,
            &format!("{name}ignored"),
            Some(MatchPosition::Start)
        )
        .len(),
        1
    );
    assert!(search(&entries, " é", Some(MatchPosition::Start)).is_empty());
}

struct Inventory;

impl CatalogueInventorySource for Inventory {
    fn append_tina_models(&self, lines: &mut Vec<String>) -> usize {
        lines.push("Tina model".into());
        1
    }
    fn append_shared_catalogue(&self, lines: &mut Vec<String>) -> usize {
        lines.push("Shared device".into());
        1
    }
}

#[test]
fn complete_inventory_uses_both_sources_crlf_and_the_actual_total() {
    let text = build_catalogue_inventory(&Inventory);
    assert!(text.starts_with("\r\n****************************************************\r\n"));
    assert!(text.contains("Tina model\r\nShared device\r\n"));
    assert!(text.ends_with("\r\n\r\n#Total number of components: 2\r\n"));
    assert!(!text.replace("\r\n", "").contains('\n'));
}

#[test]
fn typeahead_preserves_timeout_limit_clear_and_ignored_character_rules() {
    let mut search = IncrementalSearch::default();
    assert_eq!(
        search.apply_key('A', 10),
        IncrementalSearchOutcome::Search("A".into())
    );
    assert_eq!(
        search.apply_key('B', 10 + INCREMENTAL_SEARCH_TIMEOUT_MS),
        IncrementalSearchOutcome::Search("AB".into())
    );
    assert_eq!(
        search.apply_key('C', 11 + 2 * INCREMENTAL_SEARCH_TIMEOUT_MS),
        IncrementalSearchOutcome::Search("C".into())
    );
    assert_eq!(
        search.apply_key('\u{100}', 5000),
        IncrementalSearchOutcome::Ignored
    );
    assert_eq!(
        search.apply_key('\u{8}', 5000),
        IncrementalSearchOutcome::Cleared
    );
    for _ in 0..INCREMENTAL_SEARCH_MAX_LENGTH + 3 {
        search.apply_key('x', 6000);
    }
    assert_eq!(search.prefix().len(), INCREMENTAL_SEARCH_MAX_LENGTH);
    assert_eq!(
        search.apply_key('\u{1b}', 6000),
        IncrementalSearchOutcome::Cleared
    );
    assert!(search.prefix().is_empty());
}
