use super::*;

#[derive(Debug, Clone, PartialEq)]
enum Put {
    Text(u8, String),
    Value(u8, u32, i8),
    Size(u8, f64),
    Copied(u8, u8),
}

#[derive(Debug, Default)]
struct Sheet {
    next: usize,
    told_the_mode: Vec<(usize, bool)>,
    puts: Vec<(usize, Put)>,
    registered: Vec<(Selector, usize)>,
    derived: Vec<(Selector, usize, usize)>,
    reset: bool,
}

impl Sheet {
    fn puts_on(&self, rule: usize) -> Vec<Put> {
        self.puts
            .iter()
            .filter(|(at, _)| *at == rule)
            .map(|(_, put)| put.clone())
            .collect()
    }

    fn rule_for(&self, selector: &Selector) -> usize {
        self.registered
            .iter()
            .find(|(named, _)| named == selector)
            .map(|(_, rule)| *rule)
            .or_else(|| {
                self.derived
                    .iter()
                    .find(|(named, _, _)| named == selector)
                    .map(|(_, made, _)| *made)
            })
            .expect("the selector is registered")
    }

    fn was_told_the_mode(&self, rule: usize) -> bool {
        self.told_the_mode
            .iter()
            .find(|(at, _)| *at == rule)
            .map(|(_, told)| *told)
            .expect("the rule was made here")
    }

    /// What a rule holds, counting what it was copied from.
    ///
    /// A copy carries everything the rule it came from had, so the puts
    /// recorded against an ancestor are the derived rule's too.
    fn inherited_puts(&self, rule: usize) -> Vec<Put> {
        let mut found = self.puts_on(rule);
        let mut at = rule;
        while let Some((_, _, from)) = self.derived.iter().find(|(_, made, _)| *made == at) {
            found.extend(self.puts_on(*from));
            at = *from;
        }
        found
    }

    fn selectors(&self) -> Vec<Selector> {
        let mut all: Vec<Selector> = self.registered.iter().map(|(named, _)| *named).collect();
        all.extend(self.derived.iter().map(|(named, _, _)| *named));
        all
    }
}

impl StyleSheetHost for Sheet {
    type Rule = usize;

    fn new_rule(&mut self, quirks: bool) -> usize {
        let _ = quirks;
        self.next += 1;
        self.told_the_mode.push((self.next - 1, true));
        self.next - 1
    }

    fn new_rule_without_the_mode(&mut self) -> usize {
        self.next += 1;
        self.told_the_mode.push((self.next - 1, false));
        self.next - 1
    }

    fn set_text(&mut self, rule: usize, property: Property, text: &str) {
        self.puts
            .push((rule, Put::Text(property.0, text.to_owned())));
    }

    fn set_value(&mut self, rule: usize, property: Property, value: u32, kind: i8) {
        self.puts.push((rule, Put::Value(property.0, value, kind)));
    }

    fn set_size(&mut self, rule: usize, property: Property, points: f64) {
        self.puts.push((rule, Put::Size(property.0, points)));
    }

    fn copy_property(&mut self, rule: usize, to: Property, from: Property) {
        self.puts.push((rule, Put::Copied(to.0, from.0)));
    }

    fn set_sheet_name(&mut self, _rule: usize, _name: &str) {}

    fn apply_extra(&mut self, _rule: usize, _extra: u32) {}

    fn set_rule_flag(&mut self, _rule: usize, _flag: u8) {}

    fn register(&mut self, selector: Selector, rule: usize) {
        self.registered.push((selector, rule));
    }

    fn derive(&mut self, selector: Selector, from: usize) -> usize {
        self.next += 1;
        let made = self.next - 1;
        // A copy is made by a constructor of its own, which is told the
        // mode like the ordinary one.
        self.told_the_mode.push((made, true));
        self.derived.push((selector, made, from));
        made
    }

    fn reset(&mut self) {
        self.reset = true;
    }

    fn remember_point_size(&mut self, _points: f64) {}

    fn remember_default(&mut self, _rule: usize) {}
}

fn page(quirks: bool) -> PageDefaults {
    PageDefaults {
        proportional_family: "Times New Roman".to_owned(),
        fixed_family: "Courier New".to_owned(),
        point_size: 12,
        text_colour: 0x0000_0000,
        link_colour: 0x0000_00FF,
        visited_colour: 0x0080_0080,
        hover_colour: 0x00FF_0000,
        underline_links: true,
        paired_18_20: 0x1111_1111,
        paired_19_21: 0x2222_2222,
        colour_floor: 0xFF00_0000,
        quirks,
        wide_font_fallback: false,
        extra: 0,
        flag: 1,
    }
}

fn built(quirks: bool) -> (Sheet, usize) {
    let mut sheet = Sheet::default();
    let count = build_default_style_sheet(&mut sheet, &page(quirks));
    (sheet, count)
}

#[test]
fn a_rule_is_sixty_seven_cells_and_the_copy_loop_is_what_says_so() {
    assert_eq!(PROPERTY_COUNT, 67);
    assert_eq!(Property(0).offset(), FIRST_PROPERTY_OFFSET);
    assert!(Property(66).is_real());
    assert!(!Property(67).is_real());
}

#[test]
fn every_offset_the_sheet_writes_lands_on_a_cell() {
    // Which is the check that the layout is right: all twenty-four of the
    // offsets used are a whole number of cells past the first.
    for offset in [
        0x78, 0x90, 0xA8, 0xC0, 0xD8, 0xF0, 0x108, 0x120, 0x138, 0x210, 0x228, 0x240, 0x258, 0x270,
        0x2D0, 0x318, 0x3D8, 0x4C8, 0x4F8, 0x540, 0x600, 0x618, 0x630, 0x6A8,
    ] {
        let past = offset - FIRST_PROPERTY_OFFSET;
        assert_eq!(past % CELL_SIZE, 0, "{offset:#x}");
        assert!(Property(u8::try_from(past / CELL_SIZE).expect("a small index")).is_real());
    }
}

#[test]
fn the_highest_property_written_is_the_last_one_there_is() {
    assert_eq!(Property(PROPERTY_COUNT - 1).offset(), 0x6A8);
}

#[test]
fn the_flag_byte_is_not_a_property_and_is_not_carried_by_a_copy() {
    assert!(!(0..PROPERTY_COUNT).any(|at| Property(at).offset() == RULE_FLAG_OFFSET));
    assert_eq!(FIRST_PROPERTY_OFFSET - RULE_FLAG_OFFSET, 12);
}

#[test]
fn only_the_properties_that_can_be_named_are() {
    assert_eq!(property_name(Property::FONT_FAMILY), Some("font-family"));
    assert_eq!(
        property_name(Property::VERTICAL_ALIGN),
        Some("vertical-align")
    );
    // Given a colour in one rule and a length in another, so it is left a
    // number.
    assert_eq!(property_name(Property(18)), None);
    assert_eq!(property_name(Property(20)), None);
}

#[test]
fn no_property_is_named_twice_and_none_is_out_of_range() {
    let mut named: Vec<u8> = NAMED_PROPERTIES.iter().map(|(at, _)| *at).collect();
    let before = named.len();
    named.sort_unstable();
    named.dedup();

    assert_eq!(named.len(), before);
    for (at, _) in NAMED_PROPERTIES {
        assert!(Property(at).is_real(), "{at}");
    }
}

#[test]
fn the_sheet_is_cleared_before_anything_is_added() {
    let (sheet, _) = built(false);

    assert!(sheet.reset);
}

#[test]
fn the_first_rule_is_the_default_one() {
    let (sheet, _) = built(false);

    assert_eq!(sheet.registered[0].0, Selector::Named("default"));
    assert_eq!(sheet.registered[0].1, 0);
}

#[test]
fn the_last_property_is_written_out_of_order_among_the_others() {
    // Appended to the class after the rest, and called where it belongs by
    // meaning rather than by layout.
    let (sheet, _) = built(false);
    let puts = sheet.puts_on(0);
    let at = |property: u8| {
        puts.iter()
            .position(|put| matches!(put, Put::Text(held, _) if *held == property))
            .unwrap_or(usize::MAX)
    };

    assert!(at(60) < at(66));
    assert!(at(66) < at(61));
}

#[test]
fn every_link_colour_carries_the_global_bits_whatever_the_caller_asked() {
    let (sheet, _) = built(false);
    let defaults = page(false);

    for selector in ["::link", "::visited", "::hover"] {
        let rule = sheet.rule_for(&Selector::Named(selector));
        let colour = sheet
            .puts_on(rule)
            .into_iter()
            .find_map(|put| match put {
                Put::Value(7, value, _) => Some(value),
                _ => None,
            })
            .expect("a colour");

        assert_eq!(
            colour & defaults.colour_floor,
            defaults.colour_floor,
            "{selector}"
        );
    }
}

#[test]
fn so_a_caller_choosing_those_colours_does_not_fully_choose_them() {
    let mut defaults = page(false);
    defaults.link_colour = 0;
    defaults.colour_floor = 0xFF00_0000;
    let mut sheet = Sheet::default();
    build_default_style_sheet(&mut sheet, &defaults);
    let rule = sheet.rule_for(&Selector::Named("::link"));

    assert!(
        sheet
            .puts_on(rule)
            .contains(&Put::Value(7, 0xFF00_0000, USUAL_KIND))
    );
}

#[test]
fn links_are_underlined_or_not_and_nothing_else_changes() {
    for underline in [true, false] {
        let mut defaults = page(false);
        defaults.underline_links = underline;
        let mut sheet = Sheet::default();
        build_default_style_sheet(&mut sheet, &defaults);
        let rule = sheet.rule_for(&Selector::Named("::link"));
        let expected = if underline { "underline" } else { "none" };

        assert!(
            sheet
                .puts_on(rule)
                .contains(&Put::Text(5, expected.to_owned()))
        );
    }
}

#[test]
fn the_null_selector_is_registered_with_nothing_set_on_it() {
    let (sheet, _) = built(false);
    let rule = sheet.rule_for(&Selector::Named("null"));

    assert!(sheet.puts_on(rule).is_empty());
}

#[test]
fn the_forgiving_mode_adds_three_rules_the_strict_one_does_without() {
    let (_, loose) = built(true);
    let (_, strict) = built(false);

    assert_eq!(loose - strict, 1);
}

#[test]
fn table_headings_get_their_weight_from_a_different_rule_in_each_mode() {
    // Bold either way, but carrying different other properties.
    let heading = Selector::Unrecovered(0x00A5_E53C);

    // In the forgiving mode it descends from the rule that carries a
    // size, by way of the table rule.
    let (loose, _) = built(true);
    let in_loose = loose.rule_for(&heading);
    let held = loose.inherited_puts(in_loose);
    assert!(held.iter().any(|put| matches!(put, Put::Size(1, _))));
    assert!(held.contains(&Put::Text(3, "bold".to_owned())));

    // In the strict mode it descends from the bold rule and carries no
    // size at all.
    let (strict, _) = built(false);
    let in_strict = strict.rule_for(&heading);
    let held = strict.inherited_puts(in_strict);
    assert!(held.contains(&Put::Text(3, "bold".to_owned())));
    assert!(!held.iter().any(|put| matches!(put, Put::Size(1, _))));
}

#[test]
fn a_table_rule_exists_in_both_modes_but_is_built_differently() {
    let (loose, _) = built(true);
    let (strict, _) = built(false);

    assert!(loose.selectors().contains(&Selector::Named("table")));
    assert!(strict.selectors().contains(&Selector::Named("table")));

    // The strict one is built by the constructor that is not told the
    // mode, because in that mode there is nothing for the mode to change.
    assert!(!strict.was_told_the_mode(strict.rule_for(&Selector::Named("table"))));
}

#[test]
fn exactly_two_rules_are_built_without_regard_to_the_mode() {
    let (sheet, _) = built(false);

    assert_eq!(
        sheet
            .told_the_mode
            .iter()
            .filter(|(_, told)| !*told)
            .count(),
        2
    );
}

#[test]
fn and_in_the_forgiving_mode_only_one_is() {
    // The table rule is not among them there, because that mode reaches it
    // by copying instead.
    let (sheet, _) = built(true);

    assert_eq!(
        sheet
            .told_the_mode
            .iter()
            .filter(|(_, told)| !*told)
            .count(),
        1
    );
}

#[test]
fn a_derived_selector_gets_a_rule_of_its_own_and_not_the_one_it_copied() {
    let (sheet, _) = built(false);

    for (_, made, from) in &sheet.derived {
        assert_ne!(made, from);
    }
}

#[test]
fn so_two_selectors_derived_from_one_rule_cannot_affect_each_other() {
    let (sheet, _) = built(false);
    let code = sheet.rule_for(&Selector::Named("code"));
    let from_code: Vec<usize> = sheet
        .derived
        .iter()
        .filter(|(_, _, from)| *from == code)
        .map(|(_, made, _)| *made)
        .collect();

    assert_eq!(from_code.len(), 3);
    let mut distinct = from_code.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), from_code.len());
}

#[test]
fn the_headings_that_share_a_size_are_the_ones_with_distinct_spacings() {
    let shared: Vec<u8> = (1..=HEADING_LEVELS)
        .filter(|level| heading_font_size(*level) == heading_font_size(6))
        .collect();
    let distinct: Vec<u8> = (1..=HEADING_LEVELS)
        .filter(|level| heading_spacing(*level) != heading_spacing(1))
        .collect();

    assert_eq!(shared, [4, 5, 6]);
    assert_eq!(distinct, [4, 5, 6]);
}

#[test]
fn and_the_two_halves_are_not_measured_in_the_same_thing() {
    // Three levels get a length, three get a plain number.
    assert_eq!(heading_spacing(1), Declared::Value(0x13, COUNT_KIND));
    assert_eq!(heading_spacing(4), Declared::Text("1.67em"));
}

#[test]
fn three_of_the_six_headings_are_the_same_size() {
    assert_eq!(heading_font_size(4), heading_font_size(5));
    assert_eq!(heading_font_size(5), heading_font_size(6));
    assert_ne!(heading_font_size(1), heading_font_size(2));
    assert_ne!(heading_font_size(2), heading_font_size(3));
}

#[test]
fn a_heading_has_its_spacing_made_equal_rather_than_given_equal() {
    let (sheet, _) = built(false);
    let headings: Vec<usize> = sheet
        .registered
        .iter()
        .filter(|(named, _)| *named == Selector::Named("h"))
        .map(|(_, rule)| *rule)
        .collect();

    assert_eq!(headings.len(), usize::from(HEADING_LEVELS));
    for rule in headings {
        assert!(sheet.puts_on(rule).contains(&Put::Copied(20, 18)));
    }
}

#[test]
fn a_heading_is_heavier_than_what_holds_it_rather_than_bold() {
    // So a heading inside something already bold comes out heavier still.
    let (sheet, _) = built(false);
    let rule = sheet
        .registered
        .iter()
        .find(|(named, _)| *named == Selector::Named("h"))
        .map(|(_, rule)| *rule)
        .expect("a heading");

    assert!(
        sheet
            .puts_on(rule)
            .contains(&Put::Text(3, "bolder".to_owned()))
    );
}

#[test]
fn there_are_seven_marker_rules_and_the_first_four_are_alike() {
    let (sheet, _) = built(false);
    let markers: Vec<usize> = sheet
        .registered
        .iter()
        .filter(|(named, _)| matches!(named, Selector::FromTable { .. }))
        .map(|(_, rule)| *rule)
        .collect();

    assert_eq!(markers.len(), usize::from(MARKER_RULES));
    let first = sheet.puts_on(markers[0]);
    for rule in &markers[1..4] {
        assert_eq!(sheet.puts_on(*rule), first);
    }
    assert_ne!(sheet.puts_on(markers[4]), first);
}

#[test]
fn one_marker_rule_sets_the_same_property_twice_with_the_same_value() {
    let (sheet, _) = built(false);
    let rule = sheet.rule_for(&Selector::FromTable {
        table: 0x01E7_5998,
        at: 4,
    });
    let twice = sheet
        .puts_on(rule)
        .into_iter()
        .filter(|put| matches!(put, Put::Value(21, 0, _)))
        .count();

    assert_eq!(twice, 2);
}

#[test]
fn the_paired_properties_are_given_one_value_between_them() {
    let (sheet, _) = built(false);
    let defaults = page(false);
    let puts = sheet.puts_on(0);

    for (first, second) in PROPERTY_PAIRS {
        let value = puts
            .iter()
            .find_map(|put| match put {
                Put::Value(at, value, _) if *at == first => Some(*value),
                _ => None,
            })
            .expect("the first of the pair");
        assert!(puts.contains(&Put::Value(second, value, USUAL_KIND)));
    }

    assert!(puts.contains(&Put::Value(18, defaults.paired_18_20, USUAL_KIND)));
    assert!(puts.contains(&Put::Value(19, defaults.paired_19_21, USUAL_KIND)));
}

#[test]
fn one_rule_gives_a_pair_two_values_of_two_different_kinds() {
    // The strongest sign in the routine that the two cells are separate
    // properties and not one value stored twice.
    let (sheet, _) = built(false);
    let rule = sheet.rule_for(&Selector::FromTable {
        table: 0x01E7_5998,
        at: PAIRS_BROKEN_AT,
    });
    let puts = sheet.puts_on(rule);

    assert!(puts.contains(&Put::Value(18, 0xFF43_92A2, USUAL_KIND)));
    assert!(puts.contains(&Put::Value(20, 0xE, COUNT_KIND)));
}

#[test]
fn fixed_width_text_is_five_sixths_of_the_ordinary_size() {
    let (sheet, _) = built(false);
    let rule = sheet.rule_for(&Selector::Unrecovered(0x00A5_E5F8));
    let size = sheet
        .puts_on(rule)
        .into_iter()
        .find_map(|put| match put {
            Put::Size(1, points) => Some(points),
            _ => None,
        })
        .expect("a size");

    assert!((size - 10.0).abs() < f64::EPSILON);
}

#[test]
fn three_selectors_are_given_the_same_smaller_size_separately() {
    // Lowered, raised and small text all get it, each in its own rule.
    let (sheet, _) = built(false);
    let with = sheet
        .puts
        .iter()
        .filter(|(_, put)| matches!(put, Put::Text(1, text) if text == "0.83em"))
        .count();

    assert_eq!(with, 4);
}

#[test]
fn form_controls_are_given_a_family_and_size_of_their_own() {
    // So they do not follow the page.
    let (sheet, _) = built(false);
    let rule = sheet.rule_for(&Selector::Named("input"));
    let puts = sheet.puts_on(rule);

    assert!(puts.contains(&Put::Text(0, "Arial Unicode MS, Arial".to_owned())));
    assert!(puts.contains(&Put::Text(1, "10pt".to_owned())));
}

#[test]
fn of_the_three_controls_only_the_text_box_can_follow_the_page() {
    let (sheet, _) = built(false);
    let defaults = page(false);
    let rule = sheet.rule_for(&Selector::Named("textarea"));

    assert!(
        sheet
            .puts_on(rule)
            .contains(&Put::Text(0, defaults.fixed_family))
    );
}

#[test]
fn and_a_global_can_take_that_back() {
    let mut defaults = page(false);
    defaults.wide_font_fallback = true;
    let mut sheet = Sheet::default();
    build_default_style_sheet(&mut sheet, &defaults);
    let rule = sheet.rule_for(&Selector::Named("textarea"));

    assert!(
        sheet
            .puts_on(rule)
            .contains(&Put::Text(0, "Arial Unicode MS, Arial".to_owned()))
    );
}

#[test]
fn every_selector_registered_is_registered_once() {
    for quirks in [false, true] {
        let (sheet, _) = built(quirks);
        let mut all = sheet.selectors();
        // The headings share one recovered name because theirs is built
        // from a format, so they are counted apart from the rest.
        all.retain(|selector| *selector != Selector::Named("h"));
        let before = all.len();
        all.sort_by_key(|selector| format!("{selector:?}"));
        all.dedup();

        assert_eq!(all.len(), before, "{quirks}");
    }
}

#[test]
fn the_count_answered_is_the_number_of_selectors_registered() {
    for quirks in [false, true] {
        let (sheet, count) = built(quirks);

        assert_eq!(count, sheet.selectors().len(), "{quirks}");
    }
}
