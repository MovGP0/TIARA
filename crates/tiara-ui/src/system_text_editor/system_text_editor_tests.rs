use super::*;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Debug, Default)]
struct PreferenceStore {
    values: BTreeMap<(String, String), i32>,
    writes: Vec<(String, String, i32)>,
}

impl TextDialogPreferenceStore for PreferenceStore {
    type Error = String;

    fn read_integer(&mut self, section: &str, key: &str, default: i32) -> Result<i32, Self::Error> {
        Ok(self
            .values
            .get(&(section.to_owned(), key.to_owned()))
            .copied()
            .unwrap_or(default))
    }

    fn write_integer(&mut self, section: &str, key: &str, value: i32) -> Result<(), Self::Error> {
        self.writes
            .push((section.to_owned(), key.to_owned(), value));
        Ok(())
    }
}

struct Runner {
    accepted: bool,
    result: SystemText,
    drops: Rc<Cell<u32>>,
}

struct PrefixTransformer;

impl HistoryTextTransformer for PrefixTransformer {
    fn transform(&self, text: &str, _font: &EquationFont) -> Result<String, String> {
        Ok(format!("history:{text}"))
    }
}

struct FailingTransformer;

impl HistoryTextTransformer for FailingTransformer {
    fn transform(&self, _text: &str, _font: &EquationFont) -> Result<String, String> {
        Err("history failed".to_owned())
    }
}

impl SystemTextDialogRunner for Runner {
    fn show_modal(&mut self, initial: SystemText) -> (bool, SystemText) {
        assert_eq!(initial.text, "original");
        (self.accepted, self.result.clone())
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}

#[test]
fn iced_editor_messages_route_through_update() {
    let mut window = Window::default();

    let _ = window.update(Message::EditorAction(text_editor::Action::Edit(
        text_editor::Edit::Paste(Arc::new("A".to_owned())),
    )));
    let _ = window.update(Message::ViewMode);
    let _ = window.update(Message::EditMode);
    let _ = window.update(Message::Insert("B".to_owned()));

    assert_eq!(window.memo_text(), "AB");
    assert_eq!(window.mode(), EditorMode::Edit);
}

#[test]
fn iced_file_messages_cover_success_error_and_cancel_routes() {
    let mut window = Window::default();

    let _ = window.update(Message::Open);
    let _ = window.update(Message::Opened(Ok(None)));
    let _ = window.update(Message::Opened(Ok(Some((
        PathBuf::from("equation.teq"),
        "loaded".to_owned(),
    )))));
    assert_eq!(window.memo_text(), "loaded");
    let _ = window.update(Message::Opened(Err("open failed".to_owned())));
    assert_eq!(window.last_error().map(String::as_str), Some("open failed"));

    let _ = window.update(Message::Save);
    let _ = window.update(Message::Saved(Ok(None)));
    let _ = window.update(Message::Saved(Ok(Some(PathBuf::from("equation.teq")))));
    let _ = window.update(Message::Saved(Err("save failed".to_owned())));
    assert_eq!(window.last_error().map(String::as_str), Some("save failed"));
}

#[test]
fn iced_clipboard_messages_route_through_update() {
    let mut window = Window::default();
    window.insert_markup("source");

    let _ = window.update(Message::CopyAll);
    let _ = window.update(Message::Cut);
    let _ = window.update(Message::Copy);
    let _ = window.update(Message::Paste);
    let _ = window.update(Message::PasteText(Some("pasted".to_owned())));
    let _ = window.update(Message::PasteText(None));
    let _ = window.update(Message::SelectAll);
    let _ = window.update(Message::ClipboardWritten);

    assert!(window.memo_text().contains("pasted"));
}

#[test]
fn iced_state_messages_route_through_update() {
    let mut window = Window::default();

    let _ = window.update(Message::ToggleWrap);
    let _ = window.update(Message::TogglePopupText);
    let _ = window.update(Message::Accept);

    assert!(window.accepted().is_some());
}

#[test]
fn close_synchronization_covers_plain_transformed_and_failed_history_text() {
    let mut plain = Window::default();
    plain.insert_markup("plain");
    plain
        .synchronize_on_close(None)
        .expect("plain synchronization");
    assert_eq!(plain.staged.text, "plain");

    let mut transformed = Window::default();
    transformed.insert_markup("source");
    transformed.set_history_text_checked(true);
    transformed
        .synchronize_on_close(Some(&PrefixTransformer))
        .expect("history synchronization");
    assert_eq!(transformed.staged.text, "history:source");

    let error = transformed
        .synchronize_on_close(Some(&FailingTransformer))
        .expect_err("history failure");
    assert_eq!(error, "history failed");
}

#[test]
fn edit_view_and_wrapping_states_build_the_editor_view() {
    let mut window = Window::default();
    let _ = window.view();
    window.show_view();
    let _ = window.view();
    window.toggle_wrap();
    let _ = window.view();
}

#[test]
fn direct_teq_load_and_error_display_cover_empty_missing_and_invalid_files() {
    let mut window = Window::default();
    window
        .load_teq(Path::new(""))
        .expect("empty path is ignored");

    let missing = window
        .load_teq(Path::new(".temp/system-text-editor-missing.teq"))
        .expect_err("missing file");
    assert!(!missing.to_string().is_empty());
    assert_eq!(
        TeqError::OddUtf16ByteCount.to_string(),
        "UTF-16 file has an odd byte count"
    );
    let invalid_utf8 = decode_teq(&[0x80]).expect_err("invalid UTF-8");
    assert!(!invalid_utf8.to_string().is_empty());
}

#[test]
fn host_bridge_commits_only_ok_and_always_drops_dialog() {
    let drops = Rc::new(Cell::new(0));
    let mut original = SystemText {
        text: "original".to_owned(),
        ..SystemText::default()
    };
    let changed = SystemText {
        text: "changed".to_owned(),
        ..SystemText::default()
    };
    assert!(!edit_system_text(
        &mut original,
        Runner {
            accepted: false,
            result: changed.clone(),
            drops: Rc::clone(&drops),
        },
    ));
    assert_eq!(original.text, "original");
    assert_eq!(drops.get(), 1);

    assert!(edit_system_text(
        &mut original,
        Runner {
            accepted: true,
            result: changed,
            drops: Rc::clone(&drops),
        },
    ));
    assert_eq!(original.text, "changed");
    assert_eq!(drops.get(), 2);
}

#[test]
fn form_create_restores_defaults_and_initializes_edit_layout() {
    let mut preferences = PreferenceStore::default();
    preferences.values.insert(
        (PREFERENCE_SECTION.to_owned(), BACKGROUND_KEY.to_owned()),
        1,
    );
    preferences.values.insert(
        (
            PREFERENCE_SECTION.to_owned(),
            BACKGROUND_COLOR_KEY.to_owned(),
        ),
        0x0033_2211,
    );
    preferences
        .values
        .insert((PREFERENCE_SECTION.to_owned(), BORDER_KEY.to_owned()), 2);

    let window = Window::create(EquationAutoformatSettings::default(), &mut preferences)
        .expect("preferences");

    assert_eq!(window.mode(), EditorMode::Edit);
    assert!(!window.tools_panel_visible());
    assert!(!window.ok_enabled());
    assert_eq!(
        window.staged().background,
        Background::Opaque([0x11, 0x22, 0x33, 255])
    );
    assert_eq!(window.staged().border, BorderStyle::Dotted);
    assert_eq!(window.layout(), DialogLayout::default());
}

#[test]
fn idle_enables_ok_only_for_nonempty_live_text() {
    let mut window = Window::default();
    assert!(!window.ok_enabled());
    window.paste_text("x".to_owned());
    assert!(!window.ok_enabled());
    window.synchronize_idle_state();
    assert!(window.ok_enabled());
    window.select_all();
    let _task = window.cut_native();
    window.synchronize_idle_state();
    assert!(!window.ok_enabled());
}

#[test]
fn destroy_persists_style_defaults_independently_of_acceptance() {
    let mut preferences = PreferenceStore::default();
    preferences.values.insert(
        (
            PREFERENCE_SECTION.to_owned(),
            BACKGROUND_COLOR_KEY.to_owned(),
        ),
        0x0066_5544,
    );
    let mut window = Window::create(EquationAutoformatSettings::default(), &mut preferences)
        .expect("preferences");
    window.select_transparent_background();
    window.select_solid_border();

    window
        .persist_defaults(&mut preferences)
        .expect("write preferences");

    assert_eq!(
        preferences.writes,
        vec![
            (PREFERENCE_SECTION.to_owned(), BACKGROUND_KEY.to_owned(), 0,),
            (
                PREFERENCE_SECTION.to_owned(),
                BACKGROUND_COLOR_KEY.to_owned(),
                0x0066_5544,
            ),
            (PREFERENCE_SECTION.to_owned(), BORDER_KEY.to_owned(), 1,),
        ]
    );
    assert!(window.accepted().is_none());
}

#[test]
fn resize_tabs_and_show_keep_the_recovered_layout_rules() {
    let mut window = Window::default();
    window.synchronize_responsive_layout(100, 10, 36, 164);
    assert_eq!(window.layout().client_width, 220);
    assert_eq!(window.layout().client_height, 36);
    window.synchronize_tools_page_layout();
    assert_eq!(window.layout().active_page_width, 150);
    window.synchronize_show_state(true);
    assert!(!window.preview_auto_scroll());
    window.synchronize_show_state(false);
    assert!(window.preview_auto_scroll());
    window.synchronize_show_state(true);
    assert!(window.preview_auto_scroll());
}

#[test]
fn markup_inserts_at_selection_start_without_replacing_selection() {
    let mut window = Window::new(
        SystemText {
            text: "abcd".to_owned(),
            ..SystemText::default()
        },
        EquationAutoformatSettings::default(),
    );
    window.document.perform(text_editor::Action::Move(
        text_editor::Motion::DocumentStart,
    ));
    window
        .document
        .perform(text_editor::Action::Select(text_editor::Motion::Right));
    window.insert_exponent();
    assert_eq!(window.memo_text(), "\\e(x,2)abcd");
}

#[test]
fn fixed_markup_tokens_are_exact() {
    let mut window = Window::default();
    window.insert_fraction();
    window.insert_exponent();
    window.insert_u_circumflex();
    window.insert_index();
    window.insert_beta();
    window.insert_external_link();
    assert_eq!(
        window.memo_text(),
        "\\f(n,d)\\e(x,2)\\o(U,^)\\i(a,i)\\s(b)\\a(Link,http://www.)"
    );
}

#[test]
fn view_refresh_synchronizes_filters_and_sizes_preview() {
    let mut window = Window::new(
        SystemText {
            style: EquationStyle {
                cached_bounds: Some(EquationBounds {
                    width: 1,
                    height: 1,
                }),
                ..EquationStyle::default()
            },
            ..SystemText::default()
        },
        EquationAutoformatSettings::default(),
    );
    window.document = text_editor::Content::with_text("one\\\ntwo\n# Hide from here\nsecret");
    window.show_view();
    assert_eq!(window.preview.text, "onetwo");
    assert!(window.preview.bounds.width > 10);
    assert_eq!(window.staged.style.cached_bounds, None);
    let generation = window.preview.generation;
    window.show_view();
    assert_eq!(window.preview.generation, generation + 1);
}

#[test]
fn font_cancel_still_refreshes_and_host_accepts_selected_font() {
    let mut window = Window::default();
    window.choose_font(None, false);
    assert_eq!(window.preview.generation, 1);
    let font = EquationFont {
        family: "Cambria Math".to_owned(),
        ..EquationFont::default()
    };
    window.choose_font(Some(font.clone()), true);
    assert_eq!(window.staged.style.font, font);
    assert!(window.accepted().is_some());
    assert_eq!(window.preview.generation, 2);
}

#[test]
fn properties_cancel_is_noop_and_accept_updates_shared_models() {
    let mut window = Window::default();
    window.apply_properties(None);
    assert_eq!(window.autoformat_cache_generation, 0);
    let style = EquationStyle {
        line_height: 1.5,
        ..EquationStyle::default()
    };
    let autoformat = EquationAutoformatSettings {
        enabled: false,
        rules: Vec::new(),
    };
    window.apply_properties(Some(EquationStyleSettingsResult {
        style: style.clone(),
        autoformat: autoformat.clone(),
    }));
    assert_eq!(window.staged.style, style);
    assert_eq!(window.autoformat, autoformat);
    assert_eq!(window.autoformat_cache_generation, 1);
}

#[test]
fn staged_decoration_commands_preserve_cancel_behavior() {
    let mut window = Window::default();
    window.select_opaque_background(None);
    assert_eq!(window.staged.background, Background::Opaque([255; 4]));
    window.select_opaque_background(Some([1, 2, 3, 255]));
    window.select_opaque_background(None);
    assert_eq!(window.staged.background, Background::Opaque([1, 2, 3, 255]));
    window.select_transparent_background();
    window.select_solid_border();
    window.select_dotted_border();
    assert_eq!(window.staged.border, BorderStyle::Dotted);
    window.select_no_border();
    assert_eq!(window.staged.border, BorderStyle::None);
}

#[test]
fn popup_geometry_uses_parent_origin_and_button_right_edge() {
    let mut window = Window::default();
    let parent = PopupAnchor { x: 20, y: 30 };
    window.open_action_links(parent, 4, 12);
    assert_eq!(
        window.popup(),
        Some(PopupMenu::ActionLinks(PopupAnchor { x: 36, y: 30 }))
    );
    window.open_text_tools(parent, 1, 2);
    assert_eq!(
        window.popup(),
        Some(PopupMenu::TextTools(PopupAnchor { x: 23, y: 30 }))
    );
}

#[test]
fn teq_decoder_supports_utf8_and_both_utf16_byte_orders() {
    assert_eq!(decode_teq(b"\xEF\xBB\xBFbeta").expect("UTF-8"), "beta");
    assert_eq!(
        decode_teq(&[0xFF, 0xFE, b'A', 0, 0xB2, 0x03]).expect("UTF-16 LE"),
        "A\u{03b2}"
    );
    assert_eq!(
        decode_teq(&[0xFE, 0xFF, 0, b'A', 0x03, 0xB2]).expect("UTF-16 BE"),
        "A\u{03b2}"
    );
}

#[test]
fn teq_load_refreshes_view_but_leaves_edit_staging_until_later() {
    let mut view = Window::default();
    view.show_view();
    view.load_teq_text("view");
    assert_eq!(view.preview.text, "view");
    let mut edit = Window::default();
    edit.show_edit();
    edit.load_teq_text("edit");
    assert_eq!(edit.memo_text(), "edit");
    assert_eq!(edit.staged.text, "");
}

#[test]
fn selection_commands_use_iced_content_semantics() {
    let mut window = Window::new(
        SystemText {
            text: "abc".to_owned(),
            ..SystemText::default()
        },
        EquationAutoformatSettings::default(),
    );
    window.select_all();
    window.paste_text("x".to_owned());
    assert_eq!(window.memo_text(), "x");
    window.select_all();
    let _task = window.cut_native();
    assert_eq!(window.memo_text(), "");
}

#[test]
fn wrap_popup_and_acceptance_follow_staged_lifecycle() {
    let mut window = Window::default();
    assert_eq!(window.scrollbar_mode(), ScrollbarMode::Both);
    window.toggle_wrap();
    assert_eq!(window.scrollbar_mode(), ScrollbarMode::Vertical);
    window.toggle_popup_text();
    window.accept();
    assert_eq!(window.accepted().expect("accepted").popup_text_mode, 3);
    window.paste_text("changed".to_owned());
    assert!(window.accepted().is_none());
}

#[test]
fn action_links_strip_mnemonics_and_use_exact_targets() {
    let mut window = Window::default();
    window.insert_temperature_analysis_link("&Temperature Analysis");
    window.insert_configuration_link("Set &config file");
    window.insert_main_parameter_link("Set &main parameter");
    window.insert_ac_transfer_link("&AC Transfer Characteristic");
    window.insert_transient_link("&Transient");
    window.insert_network_link("&Network Analysis");
    window.insert_noise_link("&Noise Analysis");
    window.insert_dc_transfer_link("&DC Transfer Characteristic");
    window.insert_digital_link("&Digital");
    window.insert_fourier_link("&Fourier Spectrum");
    assert_eq!(
        window.memo_text(),
        concat!(
            "\\a(Temperature Analysis,tdl://analysis.dc.temperature)",
            "\\a(Set config file,tdl://component.config:<label>:<cnf file path>)",
            "\\a(Set main parameter,tdl://set:{component_label|TEMP|global_par}:{value})",
            "\\a(AC Transfer Characteristic,tdl://analysis.ac.transfer)",
            "\\a(Transient,tdl://analysis.tr)",
            "\\a(Network Analysis,tdl://analysis.ac.network)",
            "\\a(Noise Analysis,tdl://analysis.noise)",
            "\\a(DC Transfer Characteristic,tdl://analysis.dc.transfer)",
            "\\a(Digital,tdl://analysis.dig)",
            "\\a(Fourier Spectrum,tdl://analysis.fourier.spectrum)",
        )
    );
}
