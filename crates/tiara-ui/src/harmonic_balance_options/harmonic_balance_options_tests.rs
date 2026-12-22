use super::Window;

#[test]
fn load_text_copies_raw_multiline_options_without_validation() {
    let mut window = Window::default();

    window.load_text("TAHB=2\nunknown option\n");

    assert_eq!(window.text(), "TAHB=2\nunknown option\n");
}

#[test]
fn load_text_accepts_empty_text() {
    let mut window = Window::default();
    window.load_text("previous");

    window.load_text("");

    assert_eq!(window.text(), "");
}

#[test]
fn export_text_returns_complete_owned_memo_value() {
    let mut window = Window::default();
    window.load_text("first=1\nsecond=raw value");

    let exported = window.export_text();
    window.load_text("changed");

    assert_eq!(exported, "first=1\nsecond=raw value");
    assert_eq!(window.export_text(), "changed");
}
