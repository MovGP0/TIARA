use super::*;

#[derive(Debug, Default)]
struct Settings {
    read: Vec<&'static str>,
    put_back: Vec<&'static str>,
}

impl SettingsReaderHost for Settings {
    fn read(&mut self, setting: &ReadSetting) -> String {
        self.read.push(setting.key);
        setting.key.to_owned()
    }

    fn write_back(&mut self, setting: &ReadSetting, _value: &str) {
        self.put_back.push(setting.key);
    }
}

#[test]
fn every_setting_is_read_in_the_recovered_order() {
    let mut settings = Settings::default();
    read_settings(&mut settings, true);
    let expected: Vec<&str> = READ_SETTINGS.iter().map(|setting| setting.key).collect();

    assert_eq!(settings.read, expected);
}

#[test]
fn nothing_is_read_without_a_file() {
    let mut settings = Settings::default();

    assert_eq!(read_settings(&mut settings, false), 0);
    assert!(settings.read.is_empty());
    assert!(settings.put_back.is_empty());
}

#[test]
fn reading_the_settings_changes_the_file() {
    let mut settings = Settings::default();
    read_settings(&mut settings, true);

    assert_eq!(settings.put_back, ["LastUpdated"]);
}

#[test]
fn the_one_put_back_is_written_where_it_sits_rather_than_at_the_end() {
    let at = READ_SETTINGS
        .iter()
        .position(|setting| setting.read_as == ReadAs::WrittenBack)
        .expect("one is put back");

    assert!(at < READ_SETTINGS.len() - 1);
}

#[test]
fn the_count_leaves_out_the_one_that_is_only_put_back() {
    let mut settings = Settings::default();
    let count = read_settings(&mut settings, true);

    assert_eq!(count, READ_SETTINGS.len() - 1);
}

#[test]
fn four_settings_are_read_that_the_writer_never_writes() {
    assert_eq!(
        read_but_never_written(),
        ["ColorScheme", "Enable3DShapes", "EvalOKLimit", "PCBRootDir"]
    );
}

#[test]
fn the_one_the_reader_puts_back_is_not_counted_among_them() {
    // It is written, just not by the writer.
    assert!(!read_but_never_written().contains(&"LastUpdated"));
    assert!(
        READ_SETTINGS
            .iter()
            .any(|setting| setting.read_as == ReadAs::WrittenBack && setting.key == "LastUpdated")
    );
}

#[test]
fn everything_the_writer_writes_for_the_editor_is_read_back() {
    let unread: Vec<&str> = crate::settings_writer::in_section("Schematic Editor")
        .into_iter()
        .filter(|written| {
            !READ_SETTINGS
                .iter()
                .any(|setting| setting.key == written.key)
        })
        .map(|written| written.key)
        .collect();

    assert!(unread.is_empty(), "{unread:?}");
}

#[test]
fn the_reader_covers_the_editor_and_one_setting_of_another_section() {
    let mut sections: Vec<&str> = READ_SETTINGS
        .iter()
        .map(|setting| setting.section)
        .collect();
    sections.sort_unstable();
    sections.dedup();

    assert_eq!(sections, ["EvalOptions", "Schematic Editor"]);
}

#[test]
fn the_hardware_description_settings_are_read_by_the_other_reader() {
    // Nothing here touches the Vhdl section, which the writer writes
    // thirty-six of.
    assert!(
        !READ_SETTINGS
            .iter()
            .any(|setting| setting.section == "Vhdl")
    );
    assert!(!crate::settings_writer::in_section("Vhdl").is_empty());
}
