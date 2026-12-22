use super::*;

#[test]
fn form_create_selects_other_and_configures_the_zip_save_dialog() {
    let window = Window::new();

    assert_eq!(window.selected_development_tool(), DevelopmentTool::Other);
    assert_eq!(window.save_dialog_filter(), ZIP_FILE_FILTER);
    assert_eq!(window.save_dialog_default_extension(), ZIP_FILE_EXTENSION);
}

#[test]
fn form_create_restores_all_recovered_initial_values() {
    let mut window = Window::new();
    drop(window.update(Message::DevelopmentToolSelected(
        DevelopmentTool::ModusToolbox,
    )));
    window.save_dialog_filter.clear();
    window.save_dialog_default_extension.clear();

    window.on_create();

    assert_eq!(window.selected_development_tool(), DevelopmentTool::Other);
    assert_eq!(window.save_dialog_filter(), ZIP_FILE_FILTER);
    assert_eq!(window.save_dialog_default_extension(), ZIP_FILE_EXTENSION);
}
