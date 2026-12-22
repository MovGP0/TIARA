use super::{FITTED, NORMAL, choices, closer, for_command, further, is_fitted, percent, scale};

#[test]
fn the_list_is_the_toolbars_own() {
    let all = choices();
    assert_eq!(all.len(), 16);
    assert_eq!(all[0], "500%");
    assert_eq!(all[all.len() - 1], "Whole P.");
    assert!(all.contains(&NORMAL));
}

#[test]
fn a_percentage_is_read_and_a_fit_is_not() {
    assert_eq!(percent("250%"), Some(250));
    assert_eq!(percent(NORMAL), Some(100));
    assert_eq!(percent("All"), None);

    assert!(is_fitted("All"));
    assert!(is_fitted("Whole P."));
    assert!(!is_fitted(NORMAL));
}

#[test]
fn the_normal_size_draws_at_the_sheets_own_scale() {
    assert!((scale(NORMAL) - 1.0).abs() < f32::EPSILON);
    assert!((scale("50%") - 0.5).abs() < f32::EPSILON);
    assert!((scale("200%") - 2.0).abs() < f32::EPSILON);
}

#[test]
fn a_fit_draws_at_the_normal_size_until_there_is_a_page_to_fit_to() {
    for choice in FITTED {
        assert!((scale(choice) - 1.0).abs() < f32::EPSILON);
    }
}

#[test]
fn stepping_in_and_out_walks_the_list() {
    assert_eq!(closer(NORMAL), "150%");
    assert_eq!(further(NORMAL), "75%");
    assert_eq!(closer("150%"), "200%");
    assert_eq!(further("75%"), "50%");
}

#[test]
fn stepping_stops_at_either_end() {
    assert_eq!(closer("500%"), "500%");
    assert_eq!(further("10%"), "10%");
}

#[test]
fn stepping_never_lands_on_a_fit() {
    // `10%` is the last percentage; the three after it fit the page.
    assert_eq!(further("10%"), "10%");
    assert!(!is_fitted(further("25%")));
}

#[test]
fn stepping_from_a_fit_starts_at_the_normal_size() {
    assert_eq!(closer("All"), "150%");
    assert_eq!(further("Whole P."), "75%");
}

#[test]
fn the_nearest_choice_is_one_the_drop_down_offers() {
    assert_eq!(super::nearest(100), NORMAL);
    assert_eq!(super::nearest(210), "200%");
    assert_eq!(super::nearest(9999), "500%");
    assert_eq!(super::nearest(1), "10%");
    assert!(choices().contains(&super::nearest(137)));
}

#[test]
fn the_commands_reach_the_same_list() {
    assert_eq!(for_command("ZoomNormal", "25%"), Some(NORMAL));
    assert_eq!(for_command("ZoomIn", NORMAL), Some("150%"));
    assert_eq!(for_command("ZoomOut", NORMAL), Some("75%"));
    assert_eq!(for_command("ZoomAll", NORMAL), Some("All"));
    assert_eq!(for_command("PageWidth", NORMAL), Some("P. Width"));
    assert_eq!(for_command("WholePage", NORMAL), Some("Whole P."));
    assert_eq!(for_command("mnZoomWindow", NORMAL), None);
    assert_eq!(for_command("mnNew", NORMAL), None);
}
