use super::*;

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9);
}

fn papers() -> Vec<PaperDefinition> {
    vec![
        PaperDefinition {
            code: 9,
            name: "A4".to_owned(),
            width_mm: 210.0,
            height_mm: 297.0,
        },
        PaperDefinition {
            code: CUSTOM_PAPER_CODE,
            name: "Custom".to_owned(),
            width_mm: 0.0,
            height_mm: 0.0,
        },
    ]
}

fn dialog() -> PageSettingsDialog {
    PageSettingsDialog::new(
        papers(),
        "A4",
        "21",
        "29.70",
        Orientation::Portrait,
        DisplayUnit::Centimetres,
    )
}

#[test]
fn orientation_updates_preview_and_standard_paper_dimensions() -> Result<(), PageSettingsError> {
    let mut dialog = dialog();
    dialog.update_orientation(Orientation::Landscape)?;
    assert!(!dialog.portrait_preview_enabled);
    assert!(dialog.landscape_preview_enabled);
    assert_eq!(dialog.width_text, "29.70");
    assert_eq!(dialog.height_text, "21");
    Ok(())
}

#[test]
fn unknown_paper_name_falls_back_to_first_definition() -> Result<(), PageSettingsError> {
    let mut dialog = dialog();
    dialog.selected_paper_name = "Unknown".to_owned();
    assert!(dialog.update_paper_dimensions()?);
    assert_eq!(dialog.selected_paper_code, 9);
    assert_eq!(dialog.selected_paper_name, "A4");
    Ok(())
}

#[test]
fn custom_paper_uses_entered_dimensions_and_orientation() -> Result<(), PageSettingsError> {
    let mut dialog = PageSettingsDialog::new(
        papers(),
        "Custom",
        "8.5",
        "11",
        Orientation::Landscape,
        DisplayUnit::Inches,
    );
    assert!(dialog.update_paper_dimensions()?);
    assert_eq!(dialog.selected_paper_code, CUSTOM_PAPER_CODE);
    assert_eq!(dialog.width_text, "11");
    assert_eq!(dialog.height_text, "8.50");
    Ok(())
}

#[test]
fn conversion_error_propagates_and_releases_guard() {
    let mut dialog = dialog();
    dialog.width_text = "not a number".to_owned();
    assert!(matches!(
        dialog.update_paper_dimensions(),
        Err(PageSettingsError::InvalidDimension { field: "Width", .. })
    ));
    assert!(!dialog.is_updating_dimensions());
    assert_eq!(dialog.height_text, "29.70");
}

#[test]
fn reentrant_size_update_is_a_noop() -> Result<(), PageSettingsError> {
    let mut dialog = dialog();
    dialog.updating_dimensions = true;
    assert!(!dialog.update_paper_dimensions()?);
    assert_eq!(dialog.width_text, "21");
    Ok(())
}

#[test]
fn iced_orientation_message_runs_without_a_live_window() {
    let mut dialog = dialog();
    drop(dialog.update(Message::LandscapeSelected));
    assert_eq!(dialog.orientation, Orientation::Landscape);
    assert!(dialog.last_error.is_none());
}

#[test]
fn form_show_loads_page_size_orientation_and_margins() {
    let mut dialog = dialog();

    dialog.form_show(ReportPageSettings {
        paper_code: 9,
        width_mm: 210.0,
        height_mm: 297.0,
        orientation: Orientation::Landscape,
        margin_left_mm: 10.0,
        margin_top_mm: 20.0,
        margin_right_mm: 30.0,
        margin_bottom_mm: 40.0,
    });

    assert_eq!(dialog.selected_paper_code, 9);
    assert_eq!(dialog.selected_paper_name, "A4");
    assert_eq!(dialog.width_text, "21");
    assert_eq!(dialog.height_text, "29.70");
    assert_eq!(dialog.margin_left_text, "1");
    assert_eq!(dialog.margin_top_text, "2");
    assert_eq!(dialog.margin_right_text, "3");
    assert_eq!(dialog.margin_bottom_text, "4");
    assert!(!dialog.portrait_preview_enabled);
    assert!(dialog.landscape_preview_enabled);
    assert!(!dialog.is_updating_dimensions());
}

#[test]
fn form_show_falls_back_to_custom_paper_for_unknown_code() {
    let mut dialog = dialog();

    dialog.form_show(ReportPageSettings {
        paper_code: 999,
        width_mm: 100.0,
        height_mm: 200.0,
        orientation: Orientation::Portrait,
        margin_left_mm: 0.0,
        margin_top_mm: 0.0,
        margin_right_mm: 0.0,
        margin_bottom_mm: 0.0,
    });

    assert_eq!(dialog.selected_paper_code, CUSTOM_PAPER_CODE);
    assert_eq!(dialog.selected_paper_name, "Custom");
    assert!(dialog.portrait_preview_enabled);
    assert!(!dialog.landscape_preview_enabled);
}

#[test]
fn form_hide_cancel_does_not_modify_the_report_page() -> Result<(), PageSettingsError> {
    let mut dialog = dialog();
    let mut page = ReportPageSettings {
        paper_code: 9,
        width_mm: 210.0,
        height_mm: 297.0,
        orientation: Orientation::Portrait,
        margin_left_mm: 10.0,
        margin_top_mm: 20.0,
        margin_right_mm: 30.0,
        margin_bottom_mm: 40.0,
    };
    let before = page;

    assert!(!dialog.form_hide(false, &mut page)?);
    assert_eq!(page, before);
    Ok(())
}

#[test]
fn form_hide_writes_accepted_dimensions_paper_and_margins() -> Result<(), PageSettingsError> {
    let mut dialog = dialog();
    dialog.orientation = Orientation::Landscape;
    dialog.selected_paper_name = "Custom".to_owned();
    dialog.width_text = "30".to_owned();
    dialog.height_text = "20".to_owned();
    dialog.margin_left_text = "1".to_owned();
    dialog.margin_top_text = "2".to_owned();
    dialog.margin_right_text = "3".to_owned();
    dialog.margin_bottom_text = "4".to_owned();
    let mut page = ReportPageSettings {
        paper_code: 9,
        width_mm: 210.0,
        height_mm: 297.0,
        orientation: Orientation::Portrait,
        margin_left_mm: 10.0,
        margin_top_mm: 20.0,
        margin_right_mm: 30.0,
        margin_bottom_mm: 40.0,
    };

    assert!(dialog.form_hide(true, &mut page)?);
    assert_eq!(page.paper_code, CUSTOM_PAPER_CODE);
    assert_close(page.width_mm, 300.0);
    assert_close(page.height_mm, 200.0);
    assert_eq!(page.orientation, Orientation::Landscape);
    assert_close(page.margin_left_mm, 10.0);
    assert_close(page.margin_top_mm, 20.0);
    assert_close(page.margin_right_mm, 30.0);
    assert_close(page.margin_bottom_mm, 40.0);
    Ok(())
}

#[test]
fn form_hide_restores_blank_rotated_dimensions_and_zeros_blank_margins()
-> Result<(), PageSettingsError> {
    let mut dialog = dialog();
    dialog.orientation = Orientation::Landscape;
    dialog.width_text.clear();
    dialog.height_text.clear();
    let mut page = ReportPageSettings {
        paper_code: 9,
        width_mm: 210.0,
        height_mm: 297.0,
        orientation: Orientation::Portrait,
        margin_left_mm: 10.0,
        margin_top_mm: 20.0,
        margin_right_mm: 30.0,
        margin_bottom_mm: 40.0,
    };

    assert!(dialog.form_hide(true, &mut page)?);
    assert_close(page.width_mm, 297.0);
    assert_close(page.height_mm, 210.0);
    assert_eq!(dialog.width_text, "29.70");
    assert_eq!(dialog.height_text, "21");
    assert_close(page.margin_left_mm, 0.0);
    assert_close(page.margin_top_mm, 0.0);
    assert_close(page.margin_right_mm, 0.0);
    assert_close(page.margin_bottom_mm, 0.0);
    Ok(())
}

#[test]
fn manual_width_or_height_change_selects_first_paper() {
    let mut dialog = dialog();
    dialog.selected_paper_code = CUSTOM_PAPER_CODE;
    dialog.selected_paper_name = "Custom".to_owned();

    drop(dialog.update(Message::WidthChanged("22".to_owned())));
    assert_eq!(dialog.selected_paper_code, 9);
    assert_eq!(dialog.selected_paper_name, "A4");

    dialog.selected_paper_code = CUSTOM_PAPER_CODE;
    dialog.selected_paper_name = "Custom".to_owned();
    drop(dialog.update(Message::HeightChanged("30".to_owned())));
    assert_eq!(dialog.selected_paper_code, 9);
    assert_eq!(dialog.selected_paper_name, "A4");
}

#[test]
fn dimension_change_during_form_load_preserves_paper_selection() {
    let mut dialog = dialog();
    dialog.selected_paper_code = CUSTOM_PAPER_CODE;
    dialog.selected_paper_name = "Custom".to_owned();
    dialog.updating_dimensions = true;

    dialog.dimension_changed();

    assert_eq!(dialog.selected_paper_code, CUSTOM_PAPER_CODE);
    assert_eq!(dialog.selected_paper_name, "Custom");
}

#[test]
fn f1_requests_page_settings_context_help() {
    let mut dialog = dialog();

    drop(dialog.update(Message::KeyDown(0x70)));

    assert_eq!(
        dialog.take_help_request(),
        Some(PageSettingsHelpRequest {
            form_resource: "frxPageSettingsForm",
        })
    );
}

#[test]
fn non_f1_key_does_not_request_help() {
    let mut dialog = dialog();

    dialog.form_key_down(0x1b);

    assert_eq!(dialog.take_help_request(), None);
}
