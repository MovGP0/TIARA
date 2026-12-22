use super::*;

#[derive(Debug, Default)]
struct File {
    asked: Vec<String>,
    converted: Vec<(String, u32)>,
    flags: Vec<(&'static str, bool)>,
    numbers: Vec<(&'static str, i32)>,
    texts: Vec<(&'static str, &'static str)>,
}

impl HdlSettingsHost for File {
    fn read_flag(&mut self, section: &str, key: &str, fallback: bool) -> bool {
        assert_eq!(section, SETTINGS_SECTION);
        self.asked.push(key.to_owned());
        self.flags
            .iter()
            .find(|(held, _)| *held == key)
            .map_or(fallback, |(_, value)| *value)
    }

    fn read_number(&mut self, section: &str, key: &str, fallback: i32) -> i32 {
        assert_eq!(section, SETTINGS_SECTION);
        self.asked.push(key.to_owned());
        self.numbers
            .iter()
            .find(|(held, _)| *held == key)
            .map_or(fallback, |(_, value)| *value)
    }

    fn read_text(&mut self, section: &str, key: &str) -> String {
        assert_eq!(section, SETTINGS_SECTION);
        self.asked.push(key.to_owned());
        self.texts
            .iter()
            .find(|(held, _)| *held == key)
            .map_or_else(String::new, |(_, value)| (*value).to_owned())
    }

    fn to_code_page(&mut self, text: &str, code_page: u32) -> String {
        self.converted.push((text.to_owned(), code_page));
        format!("{text}!")
    }
}

fn value_of(read: &[(&str, SettingValue)], key: &str) -> SettingValue {
    read.iter()
        .find(|(held, _)| *held == key)
        .map(|(_, value)| value.clone())
        .expect("the setting is read")
}

#[test]
fn every_recovered_setting_is_read_from_the_one_section() {
    let mut file = File::default();
    let read = load_hdl_settings(&mut file);

    assert_eq!(read.len(), HDL_SETTINGS.len());
    assert_eq!(file.asked.len(), HDL_SETTINGS.len());
}

#[test]
fn the_settings_are_read_in_the_recovered_order() {
    let mut file = File::default();
    load_hdl_settings(&mut file);
    let expected: Vec<&str> = HDL_SETTINGS.iter().map(|setting| setting.key).collect();

    assert_eq!(file.asked, expected);
}

#[test]
fn a_silent_file_gives_every_setting_its_fallback() {
    let mut file = File::default();
    let read = load_hdl_settings(&mut file);

    for setting in HDL_SETTINGS {
        let held = value_of(&read, setting.key);
        match setting.kind {
            SettingKind::Flag(fallback) => assert_eq!(held, SettingValue::Flag(fallback)),
            SettingKind::Number(fallback) => assert_eq!(held, SettingValue::Number(fallback)),
            SettingKind::Text => assert_eq!(held, SettingValue::Text(String::new())),
            SettingKind::Utf8Text => {
                assert_eq!(held, SettingValue::Utf8Text("!".to_owned()));
            }
        }
    }
}

#[test]
fn the_settings_that_are_on_by_default_are_the_recovered_ones() {
    let on: Vec<&str> = HDL_SETTINGS
        .iter()
        .filter(|setting| setting.kind == SettingKind::Flag(true))
        .map(|setting| setting.key)
        .collect();

    assert_eq!(
        on,
        ["Enable VHDL Mixed-mode", "Display digital node states"]
    );
}

#[test]
fn the_numbers_that_fall_back_to_something_are_the_recovered_ones() {
    let nonzero: Vec<(&str, i32)> = HDL_SETTINGS
        .iter()
        .filter_map(|setting| match setting.kind {
            SettingKind::Number(fallback) if fallback != 0 => Some((setting.key, fallback)),
            _ => None,
        })
        .collect();

    assert_eq!(
        nonzero,
        [
            ("SpiceTiming", 1),
            ("UseRollBack", 2),
            ("RollBackDiv", 1),
            ("FastMCU", 1)
        ]
    );
}

#[test]
fn only_the_two_toolchain_paths_are_converted() {
    let mut file = File::default();
    file.texts.push(("ArduinoPath", r"C:\arduino"));
    file.texts.push(("AtmelStudioPath", r"C:\atmel"));
    let read = load_hdl_settings(&mut file);

    assert_eq!(file.converted.len(), 2);
    for (_, code_page) in &file.converted {
        assert_eq!(*code_page, UTF8_CODE_PAGE);
    }
    assert_eq!(
        value_of(&read, "ArduinoPath"),
        SettingValue::Utf8Text(r"C:\arduino!".to_owned())
    );
}

#[test]
fn the_other_text_settings_are_kept_as_the_platform_gave_them() {
    let converted: Vec<&str> = HDL_SETTINGS
        .iter()
        .filter(|setting| setting.kind == SettingKind::Utf8Text)
        .map(|setting| setting.key)
        .collect();

    assert_eq!(converted, ["ArduinoPath", "AtmelStudioPath"]);
}

#[test]
fn exactly_one_setting_is_read_and_thrown_away() {
    let thrown: Vec<&str> = HDL_SETTINGS
        .iter()
        .filter(|setting| setting.discarded)
        .map(|setting| setting.key)
        .collect();

    assert_eq!(thrown, ["Synth2 (ports only a/m)"]);
}

#[test]
fn the_thrown_away_setting_is_still_read_from_the_file() {
    // The reading is what the file sees, so it has to happen.
    let mut file = File::default();
    load_hdl_settings(&mut file);

    assert!(
        file.asked
            .iter()
            .any(|key| key == "Synth2 (ports only a/m)")
    );
}

#[test]
fn a_setting_can_be_found_by_name_and_an_unknown_one_cannot() {
    assert_eq!(
        setting("FastMCU").map(|held| held.kind),
        Some(SettingKind::Number(1))
    );
    assert!(setting("NoSuchSetting").is_none());
}

#[test]
fn what_the_file_says_wins_over_the_fallback() {
    let mut file = File::default();
    file.flags.push(("Enable VHDL Mixed-mode", false));
    file.numbers.push(("UseRollBack", 9));
    let read = load_hdl_settings(&mut file);

    assert_eq!(
        value_of(&read, "Enable VHDL Mixed-mode"),
        SettingValue::Flag(false)
    );
    assert_eq!(value_of(&read, "UseRollBack"), SettingValue::Number(9));
}

#[test]
fn no_setting_is_named_twice() {
    let mut keys: Vec<&str> = HDL_SETTINGS.iter().map(|setting| setting.key).collect();
    let before = keys.len();
    keys.sort_unstable();
    keys.dedup();

    assert_eq!(keys.len(), before);
}
