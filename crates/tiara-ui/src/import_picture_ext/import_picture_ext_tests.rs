use super::*;
use std::collections::BTreeMap;

#[derive(Debug, Default)]
struct Settings {
    strings: BTreeMap<(String, String), String>,
}

impl SettingStore for Settings {
    fn read_string(&self, section: &str, name: &str) -> Option<String> {
        self.strings
            .get(&(section.to_owned(), name.to_owned()))
            .cloned()
    }

    fn read_integer(&self, _section: &str, _name: &str, default: i32) -> i32 {
        default
    }

    fn write_string(&mut self, _section: &str, _name: &str, _value: &str) -> Result<(), String> {
        Ok(())
    }

    fn write_integer(&mut self, _section: &str, _name: &str, _value: i32) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn form_create_restores_full_paths_and_selects_complete_edits() {
    let mut settings = Settings::default();
    settings.strings.insert(
        ("ImportPicExt".to_owned(), "PicFileName".to_owned()),
        "C:\\images\\é😀.png".to_owned(),
    );
    settings.strings.insert(
        ("ImportPicExt".to_owned(), "CIRFileName".to_owned()),
        "C:\\circuits\\source.cir".to_owned(),
    );
    let mut window = Window::default();

    window.on_create(&settings);

    assert_eq!(window.picture_text(), "C:\\images\\é😀.png");
    assert_eq!(window.netlist_text(), "C:\\circuits\\source.cir");
    assert_eq!(
        window.selection().picture_path.as_deref(),
        Some(PathBuf::from("C:\\images\\é😀.png").as_path())
    );
    assert_eq!(
        window.picture_selection(),
        TextSelection {
            start: 0,
            length: "C:\\images\\é😀.png".encode_utf16().count(),
        }
    );
    assert_eq!(
        window.netlist_selection(),
        TextSelection {
            start: 0,
            length: "C:\\circuits\\source.cir".encode_utf16().count(),
        }
    );
}

#[test]
fn form_create_keeps_missing_paths_empty_and_selects_zero_length() {
    let mut window = Window::default();

    window.on_create(&Settings::default());

    assert_eq!(window.picture_text(), "");
    assert_eq!(window.netlist_text(), "");
    assert!(window.selection().picture_path.is_none());
    assert!(window.selection().netlist_path.is_none());
    assert_eq!(window.picture_selection(), TextSelection::default());
    assert_eq!(window.netlist_selection(), TextSelection::default());
}
