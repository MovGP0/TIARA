use super::*;

#[derive(Debug, Default)]
struct Settings {
    written: Vec<(&'static str, &'static str, WriteAs)>,
}

impl SettingsWriterHost for Settings {
    fn value(&mut self, setting: &WrittenSetting) -> String {
        setting.key.to_owned()
    }

    fn write(&mut self, setting: &WrittenSetting, _value: &str) {
        self.written
            .push((setting.section, setting.key, setting.write_as));
    }
}

#[test]
fn every_setting_is_written_once_and_in_order() {
    let mut settings = Settings::default();
    let count = write_settings(&mut settings, true);

    assert_eq!(count, WRITTEN_SETTINGS.len());
    let expected: Vec<(&str, &str, WriteAs)> = WRITTEN_SETTINGS
        .iter()
        .map(|setting| (setting.section, setting.key, setting.write_as))
        .collect();
    assert_eq!(settings.written, expected);
}

#[test]
fn nothing_is_written_without_a_file_and_nothing_is_said() {
    let mut settings = Settings::default();

    assert_eq!(write_settings(&mut settings, false), 0);
    assert!(settings.written.is_empty());
}

#[test]
fn the_recovered_sections_are_the_three() {
    assert_eq!(sections(), ["Schematic Editor", "Vhdl", "DesignTool"]);
}

#[test]
fn each_section_holds_the_settings_recovered_under_it() {
    let counted: usize = sections()
        .into_iter()
        .map(|section| in_section(section).len())
        .sum();

    assert_eq!(counted, WRITTEN_SETTINGS.len());
    assert!(in_section("No Such Section").is_empty());
}

#[test]
fn flags_go_out_two_different_ways() {
    // Which is the reason a reader of these files cannot assume one
    // convention.
    let as_flag = WRITTEN_SETTINGS
        .iter()
        .filter(|setting| setting.write_as == WriteAs::Flag)
        .count();
    let as_text = WRITTEN_SETTINGS
        .iter()
        .filter(|setting| setting.write_as == WriteAs::FlagAsText)
        .count();

    assert!(as_flag > 0);
    assert!(as_text > 0);
}

#[test]
fn the_two_conventions_are_used_within_one_section() {
    // So it is not a matter of one section being older than another.
    let editor = in_section("Schematic Editor");
    assert!(
        editor
            .iter()
            .any(|setting| setting.write_as == WriteAs::Flag)
    );
    assert!(
        editor
            .iter()
            .any(|setting| setting.write_as == WriteAs::FlagAsText)
    );
}

#[test]
fn no_setting_is_written_twice_under_one_section() {
    for section in sections() {
        let mut keys: Vec<&str> = in_section(section)
            .into_iter()
            .map(|setting| setting.key)
            .collect();
        let before = keys.len();
        keys.sort_unstable();
        keys.dedup();

        assert_eq!(keys.len(), before, "{section}");
    }
}

#[test]
fn the_two_toolchain_paths_go_out_as_themselves() {
    for key in ["ArduinoPath", "AtmelStudioPath"] {
        let setting = WRITTEN_SETTINGS
            .iter()
            .find(|setting| setting.key == key)
            .expect("the path is written");

        assert_eq!(setting.write_as, WriteAs::Text);
    }
}
