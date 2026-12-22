use super::*;

#[derive(Debug, Default)]
struct Machine {
    keys: Vec<(String, Vec<String>)>,
    values: Vec<((String, String), String)>,
}

impl Machine {
    fn with_subkeys(mut self, key: &str, names: &[&str]) -> Self {
        self.keys.push((
            key.to_owned(),
            names.iter().map(|name| (*name).to_owned()).collect(),
        ));
        self
    }

    fn with_value(mut self, key: &str, value: &str, held: &str) -> Self {
        self.values
            .push(((key.to_owned(), value.to_owned()), held.to_owned()));
        self
    }
}

impl MimeRegistry for Machine {
    fn subkeys(&mut self, key: &str) -> Vec<String> {
        self.keys
            .iter()
            .find(|(held, _)| held == key)
            .map(|(_, names)| names.clone())
            .unwrap_or_default()
    }

    fn read_value(&mut self, key: &str, value: &str) -> Option<String> {
        self.values
            .iter()
            .find(|((held_key, held_value), _)| held_key == key && held_value == value)
            .map(|(_, held)| held.clone())
    }
}

fn filled() -> MimeTable {
    let mut table = MimeTable::new();
    fill_built_in(&mut table);
    table
}

#[test]
fn the_built_in_table_holds_every_recovered_line() {
    assert_eq!(filled().len(), 384);
}

#[test]
fn a_few_ordinary_extensions_come_out_right() {
    let table = filled();

    assert_eq!(table.get(".gif"), Some("image/gif"));
    assert_eq!(table.get(".wav"), Some("audio/x-wav"));
    assert_eq!(table.get(".pdf"), Some("application/pdf"));
}

#[test]
fn an_extension_the_table_does_not_name_has_no_type() {
    assert_eq!(filled().get(".tsc"), None);
}

#[test]
fn the_first_of_two_lines_for_one_extension_is_the_one_answered() {
    let table = filled();

    // Written as a sound first and a film second.
    assert_eq!(table.get(".mp3"), Some("audio/x-mpg"));
    assert_eq!(table.get(".mp2"), Some("audio/x-mpg"));
}

#[test]
fn twelve_extensions_are_written_twice_and_eight_of_them_disagree() {
    let mut seen: Vec<&str> = BUILT_IN_MIME_TYPES
        .iter()
        .map(|(extension, _)| *extension)
        .collect();
    let before = seen.len();
    seen.sort_unstable();
    seen.dedup();
    let repeated = before - seen.len();

    let mut disagreeing = 0;
    for extension in &seen {
        let mut types: Vec<&str> = BUILT_IN_MIME_TYPES
            .iter()
            .filter(|(held, _)| held == extension)
            .map(|(_, mime)| *mime)
            .collect();
        let all = types.len();
        types.sort_unstable();
        types.dedup();
        if all > 1 && types.len() > 1 {
            disagreeing += 1;
        }
    }

    assert_eq!(repeated, 12);
    assert_eq!(disagreeing, 8);
}

#[test]
fn a_table_that_already_holds_anything_is_left_alone() {
    let mut table = MimeTable::new();
    table.append(".tsc", "application/x-tina-circuit");

    assert!(!fill_built_in(&mut table));
    assert_eq!(table.len(), 1);
    assert_eq!(table.get(".gif"), None);
}

#[test]
fn filling_twice_lays_nothing_down_the_second_time() {
    let mut table = MimeTable::new();

    assert!(fill_built_in(&mut table));
    assert!(!fill_built_in(&mut table));
    assert_eq!(table.len(), 384);
}

#[test]
fn writing_by_name_replaces_the_first_line_and_leaves_a_later_one() {
    let mut table = MimeTable::new();
    table.append(".mp3", "audio/x-mpg");
    table.append(".mp3", "video/mpeg");
    table.set(".mp3", "audio/mpeg");

    assert_eq!(table.get(".mp3"), Some("audio/mpeg"));
    assert_eq!(table.entries()[1].1, "video/mpeg");
}

#[test]
fn the_machines_own_extension_keys_override_what_was_compiled_in() {
    let mut table = filled();
    let mut machine = Machine::default()
        .with_subkeys("", &[".gif", "CLSID", ".tsc"])
        .with_value(".gif", CONTENT_TYPE_VALUE, "image/x-machine-gif")
        .with_value(".tsc", CONTENT_TYPE_VALUE, "application/x-tina");
    augment_from_registry(&mut table, &mut machine);

    assert_eq!(table.get(".gif"), Some("image/x-machine-gif"));
    assert_eq!(table.get(".tsc"), Some("application/x-tina"));
}

#[test]
fn a_key_that_does_not_begin_with_a_dot_is_passed_over() {
    let mut table = MimeTable::new();
    let mut machine = Machine::default().with_subkeys("", &["CLSID"]).with_value(
        "CLSID",
        CONTENT_TYPE_VALUE,
        "nonsense",
    );
    augment_from_registry(&mut table, &mut machine);

    assert!(table.is_empty());
}

#[test]
fn an_extension_key_with_no_type_of_its_own_adds_nothing() {
    let mut table = MimeTable::new();
    let mut machine = Machine::default()
        .with_subkeys("", &[".x", ".y"])
        .with_value(".y", CONTENT_TYPE_VALUE, "");
    augment_from_registry(&mut table, &mut machine);

    assert!(table.is_empty());
}

#[test]
fn the_type_database_is_read_the_other_way_round() {
    let mut table = MimeTable::new();
    let mut machine = Machine::default()
        .with_subkeys(MIME_DATABASE_KEY, &["image/png"])
        .with_value(
            &format!("{MIME_DATABASE_KEY}\\image/png"),
            EXTENSION_VALUE,
            ".png",
        );
    augment_from_registry(&mut table, &mut machine);

    assert_eq!(table.get(".png"), Some("image/png"));
}

#[test]
fn an_extension_recorded_without_a_dot_is_given_one() {
    let mut table = MimeTable::new();
    let mut machine = Machine::default()
        .with_subkeys(MIME_DATABASE_KEY, &["image/png"])
        .with_value(
            &format!("{MIME_DATABASE_KEY}\\image/png"),
            EXTENSION_VALUE,
            " png ",
        );
    augment_from_registry(&mut table, &mut machine);

    assert_eq!(table.get(".png"), Some("image/png"));
}

#[test]
fn the_second_pass_overrides_the_first() {
    let mut table = MimeTable::new();
    let mut machine = Machine::default()
        .with_subkeys("", &[".png"])
        .with_value(".png", CONTENT_TYPE_VALUE, "image/from-first-pass")
        .with_subkeys(MIME_DATABASE_KEY, &["image/from-second-pass"])
        .with_value(
            &format!("{MIME_DATABASE_KEY}\\image/from-second-pass"),
            EXTENSION_VALUE,
            ".png",
        );
    augment_from_registry(&mut table, &mut machine);

    assert_eq!(table.get(".png"), Some("image/from-second-pass"));
}

#[test]
fn loading_without_a_machine_gives_the_built_in_table_alone() {
    let mut table = MimeTable::new();
    load_mime_types::<Machine>(&mut table, None);

    assert_eq!(table.len(), 384);
}

#[test]
fn a_caller_with_its_own_table_is_corrected_but_not_overruled() {
    // The built-in half is skipped and the machine half is not.
    let mut table = MimeTable::new();
    table.append(".tsc", "application/x-mine");
    let mut machine = Machine::default().with_subkeys("", &[".tsc"]).with_value(
        ".tsc",
        CONTENT_TYPE_VALUE,
        "application/x-machine",
    );
    load_mime_types(&mut table, Some(&mut machine));

    assert_eq!(table.len(), 1);
    assert_eq!(table.get(".tsc"), Some("application/x-machine"));
}
