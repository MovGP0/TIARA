use std::time::{Duration, Instant};

use super::{FontDialogAdapter, Message, PREVIEW_DELAY, RatioKind, ResourceTextAdapter, Window};
use tiara_core::equation_style::{
    AutoformatRule, EquationAutoformatSettings, EquationFont, EquationStyle,
};

struct FontDialog {
    selection: Option<EquationFont>,
    seed: Option<EquationFont>,
}

impl FontDialogAdapter for FontDialog {
    fn select_font(&mut self, current: &EquationFont) -> Option<EquationFont> {
        self.seed = Some(current.clone());
        self.selection.clone()
    }
}

#[derive(Default)]
struct Resources {
    requests: Vec<u32>,
}

impl ResourceTextAdapter for Resources {
    fn text(&mut self, resource_id: u32) -> String {
        self.requests.push(resource_id);
        format!("resource-{resource_id:x}")
    }
}

#[test]
fn lifecycle_loads_grid_headers_refreshes_font_and_releases_staging() {
    let mut window = Window::new(
        EquationStyle::default(),
        EquationAutoformatSettings::default(),
    );
    let mut resources = Resources::default();

    window.on_create(&mut resources);

    assert_eq!(window.help_context(), super::HELP_CONTEXT);
    assert_eq!(resources.requests, [0x857, 0x858]);
    assert_eq!(
        window.autoformat_headers(),
        &["resource-857".to_owned(), "resource-858".to_owned()]
    );
    window.private_style.font.family = "Lifecycle Font".to_owned();
    window.on_activate();
    assert!(window.font_summary().contains("Lifecycle Font"));
    window.on_destroy();
}

#[test]
fn initialization_deep_copies_style_and_renders_the_first_sample() {
    let style = EquationStyle::default();
    let window = Window::new(style.clone(), EquationAutoformatSettings::default());

    assert_eq!(window.caller_style(), &style);
    assert_eq!(window.private_style().font, style.font);
    assert_eq!(window.private_style().ratios, style.ratios);
    assert!(window.private_style().cached_bounds.is_some());
    assert_eq!(window.sample().origin, (2, 2));
    assert_eq!(window.sample().generation, 1);
    assert_eq!(window.private_autoformat().rules.len(), 6);
}

#[test]
fn each_ratio_stages_percentage_and_restarts_one_delayed_refresh() {
    let mut window = Window::new(
        EquationStyle::default(),
        EquationAutoformatSettings::default(),
    );
    let start = Instant::now();
    window.stage_exponent_size(80, start);
    window.stage_exponent_overlap(15, start + Duration::from_millis(50));
    window.stage_index_size(75, start + Duration::from_millis(75));
    window.stage_index_overlap(20, start + Duration::from_millis(100));
    window.stage_fraction_distance(25, start + Duration::from_millis(125));
    window.stage_special_overlap(30, start + Duration::from_millis(150));

    assert!((window.private_style().ratios.exponent_size - 0.8).abs() <= f64::EPSILON);
    assert!((window.private_style().ratios.special_overlap - 0.3).abs() <= f64::EPSILON);
    let generation = window.sample().generation;
    assert!(!window.run_delayed_refresh(start + PREVIEW_DELAY));
    assert!(window.run_delayed_refresh(start + Duration::from_millis(350)));
    assert_eq!(window.sample().generation, generation + 1);
    assert!(!window.run_delayed_refresh(start + Duration::from_millis(400)));
}

#[test]
fn font_cancel_is_noop_and_acceptance_updates_private_summary_and_sample() {
    let mut window = Window::new(
        EquationStyle::default(),
        EquationAutoformatSettings::default(),
    );
    let generation = window.sample().generation;
    let mut cancel = FontDialog {
        selection: None,
        seed: None,
    };
    window.edit_font(&mut cancel);
    assert_eq!(window.sample().generation, generation);
    assert_eq!(cancel.seed, Some(EquationFont::default()));

    let selected = EquationFont {
        family: "Cambria Math".to_owned(),
        size_points: 14,
        italic: true,
        color_rgba: [255, 0, 0, 255],
        ..EquationFont::default()
    };
    let mut accept = FontDialog {
        selection: Some(selected.clone()),
        seed: None,
    };
    window.edit_font(&mut accept);
    assert_eq!(window.private_style().font, selected);
    assert!(window.font_summary().contains("Italic"));
    assert!(!window.font_summary().contains("255"));
    assert_eq!(window.sample().generation, generation + 1);
    assert_eq!(window.caller_style().font, EquationFont::default());
}

#[test]
fn autoformat_grid_extends_only_from_nonempty_source_at_editable_end() {
    let mut window = Window::new(
        EquationStyle::default(),
        EquationAutoformatSettings::default(),
    );
    let last = window.private_autoformat().rules.len() - 1;
    assert!(!window.select_autoformat_cell(0, last));
    assert!(!window.select_autoformat_cell(1, last));
    window.private_autoformat.rules[last].source = "alpha".to_owned();
    assert!(window.select_autoformat_cell(1, last));
    assert_eq!(window.private_autoformat().rules.len(), 7);
}

#[test]
fn cancel_discards_private_changes_and_accept_returns_filtered_settings() {
    let style = EquationStyle::default();
    let autoformat = EquationAutoformatSettings {
        enabled: true,
        rules: vec![AutoformatRule::new("a", "b")],
    };
    let mut cancel = Window::new(style.clone(), autoformat.clone());
    cancel.private_style.ratios.exponent_size = 0.5;
    cancel.cancel();
    assert_eq!(cancel.caller_style(), &style);

    let mut accept = Window::new(style, autoformat);
    accept.private_style.ratios.exponent_size = 0.5;
    accept.private_autoformat.rules[1] = AutoformatRule::new("x", "y");
    accept.accept();
    let Some(result) = accept.accepted_settings() else {
        panic!("accept must produce settings");
    };
    assert!((result.style.ratios.exponent_size - 0.5).abs() <= f64::EPSILON);
    assert_eq!(result.autoformat.rules.len(), 2);
    assert!(!accept.is_visible());
}

#[test]
fn update_routes_every_equation_style_message() {
    let mut window = Window::new(
        EquationStyle::default(),
        EquationAutoformatSettings::default(),
    );
    let first_generation = window.sample().generation;

    let _ = window.update(Message::RatioChanged(
        RatioKind::ExponentSize,
        "80".to_owned(),
    ));
    let _ = window.update(Message::RatioChanged(
        RatioKind::ExponentSize,
        "not-a-number".to_owned(),
    ));
    let _ = window.update(Message::TimerTick(Instant::now() + PREVIEW_DELAY));
    let _ = window.update(Message::RequestFont);
    assert!(window.pending_font_dialog().is_some());
    let _ = window.update(Message::FontSelected(None));
    let _ = window.update(Message::FontSelected(Some(EquationFont {
        family: "Route Font".to_owned(),
        ..EquationFont::default()
    })));
    let _ = window.update(Message::AutoformatEnabled(true));
    let _ = window.update(Message::AutoformatSourceChanged(0, "source".to_owned()));
    let _ = window.update(Message::AutoformatSourceChanged(
        usize::MAX,
        "ignored".to_owned(),
    ));
    let _ = window.update(Message::AutoformatTargetChanged(0, "target".to_owned()));
    let _ = window.update(Message::AutoformatTargetChanged(
        usize::MAX,
        "ignored".to_owned(),
    ));
    let last = window.private_autoformat().rules.len() - 1;
    let _ = window.update(Message::AutoformatCellSelected {
        column: 1,
        row: last,
    });

    assert!(window.sample().generation > first_generation);
    assert!(window.private_autoformat().enabled);
    assert_eq!(
        window.private_autoformat().rules[0],
        AutoformatRule::new("source", "target")
    );
    let view = window.view();
    drop(view);

    let _ = window.update(Message::Accept);
    assert!(window.accepted_settings().is_some());

    let mut cancelled = Window::new(
        EquationStyle::default(),
        EquationAutoformatSettings::default(),
    );
    let _ = cancelled.update(Message::Cancel);
    assert!(!cancelled.is_visible());
}
