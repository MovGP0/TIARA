use super::*;

#[test]
fn instruction_load_errors_report_messages_and_sources() {
    use std::error::Error as _;

    let read =
        InstructionLoadError::Read(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"));
    let Err(parse_error) = serde_json::from_str::<serde_json::Value>("{") else {
        panic!("invalid JSON must fail");
    };
    let parse = InstructionLoadError::Parse(parse_error);
    let expected = InstructionLoadError::ExpectedJsonObject;

    assert!(read.to_string().contains("could not read instruction file"));
    assert!(
        parse
            .to_string()
            .contains("could not parse instruction JSON")
    );
    assert_eq!(expected.to_string(), "instruction JSON is not an object");
    assert!(read.source().is_some());
    assert!(parse.source().is_some());
    assert!(expected.source().is_none());
}

#[derive(Debug, Default, PartialEq, Eq)]
struct RecordingApiKeyStore {
    writes: Vec<(String, String)>,
}

impl ApiKeyStore for RecordingApiKeyStore {
    type Error = String;

    fn write_api_key(&mut self, value_name: &str, value: &str) -> Result<(), Self::Error> {
        self.writes.push((value_name.to_owned(), value.to_owned()));
        Ok(())
    }
}

#[test]
fn creation_resets_saved_selections_flag_and_help_context() {
    let mut window = Window::default();
    assert_eq!(window.primary_selection_index(), 0);
    assert_eq!(window.secondary_selection_index(), 0);
    assert!(!window.configuration_loaded());
    assert_eq!(window.help_context(), HELP_CONTEXT);

    window.primary_selection_index = 4;
    window.secondary_selection_index = 7;
    window.configuration_loaded = true;
    window.help_context = 0;
    window.update(Message::Created);

    assert_eq!(window.primary_selection_index(), 0);
    assert_eq!(window.secondary_selection_index(), 0);
    assert!(!window.configuration_loaded());
    assert_eq!(window.help_context(), HELP_CONTEXT);
}

#[test]
fn show_copies_prepared_configuration_into_visible_controls() {
    let mut window = Window {
        primary_selection_index: 2,
        secondary_selection_index: 3,
        prepared_models: vec!["model-a".to_owned(), "model-b".to_owned()],
        prepared_welcome: "welcome\r\ntext".to_owned(),
        prepared_instructions: "instruction text".to_owned(),
        ..Window::default()
    };

    window.update(Message::Shown);

    assert!(window.configuration_loaded);
    assert_eq!(window.visible_models, ["model-a", "model-b"]);
    assert_eq!(window.selected_primary_index, 2);
    assert_eq!(window.selected_secondary_index, 3);
    assert_eq!(window.visible_welcome, "welcome\r\ntext");
    assert_eq!(window.visible_instructions, "instruction text");
    assert!(window.dependent_controls_refreshed);
}

#[test]
fn ok_replaces_json_and_stages_controls_before_live_apply() {
    let mut window = Window {
        selected_primary_index: 1,
        selected_secondary_index: 4,
        visible_models: vec!["model-a".to_owned(), "model-b".to_owned()],
        visible_welcome: "welcome".to_owned(),
        visible_instructions: "instructions".to_owned(),
        history_size: 12,
        local_port_text: " -11434 ".to_owned(),
        local_port_slot: 1,
        interface_index: 2,
        voice_index: 3,
        extraction_mode: 1,
        tina_llm_versions: vec!["v1".to_owned(), "v2".to_owned()],
        tina_llm_version_index: 1,
        staged_configuration: StagedConfiguration {
            local_ports: [100, 200, 300],
            ..StagedConfiguration::default()
        },
        ..Window::default()
    };
    let mut assistant_json = "old".to_owned();

    window
        .apply_options(&mut assistant_json)
        .expect("apply options");

    assert_eq!(window.prepared_welcome, "welcome");
    assert_eq!(window.prepared_instructions, "instructions");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&assistant_json).expect("assistant JSON"),
        json!({
            "aiassistant": {
                "welcome": "welcome",
                "instructions": "instructions",
                "options": { "model": "" }
            }
        })
    );
    assert_eq!(
        window.staged_configuration,
        StagedConfiguration {
            model: "model-b".to_owned(),
            history_size: 12,
            language_index: 4,
            local_ports: [100, -11434, 300],
            interface_index: 2,
            voice_index: 3,
            extraction_mode: 1,
            tina_llm_version: "v2".to_owned(),
        }
    );
}

#[test]
fn invalid_port_keeps_json_and_earlier_staged_fields_without_rollback() {
    let mut window = Window {
        selected_primary_index: 0,
        selected_secondary_index: 5,
        visible_models: vec!["new-model".to_owned()],
        visible_welcome: "new welcome".to_owned(),
        visible_instructions: "new instructions".to_owned(),
        history_size: 7,
        local_port_text: "invalid".to_owned(),
        staged_configuration: StagedConfiguration {
            local_ports: [1, 2, 3],
            interface_index: 9,
            ..StagedConfiguration::default()
        },
        ..Window::default()
    };
    let mut assistant_json = "old".to_owned();

    assert!(window.apply_options(&mut assistant_json).is_err());

    assert_ne!(assistant_json, "old");
    assert_eq!(window.staged_configuration.model, "new-model");
    assert_eq!(window.staged_configuration.history_size, 7);
    assert_eq!(window.staged_configuration.language_index, 5);
    assert_eq!(window.staged_configuration.local_ports, [1, 2, 3]);
    assert_eq!(window.staged_configuration.interface_index, 9);
}

#[test]
fn instruction_newlines_follow_the_recovered_three_replacements() {
    assert_eq!(
        normalize_instruction_newlines("first\r\nsecond\nthird\rfourth"),
        "first\r\nsecond\r\nthird\rfourth"
    );
    assert_eq!(normalize_instruction_newlines("a$$NL$$b"), "a\r\nb");
    assert_eq!(normalize_instruction_newlines("unchanged"), "unchanged");
}

#[test]
fn json_prompt_newlines_replace_only_crlf_pairs() {
    let source = "first\r\nsecond\nthird\rfourth".to_owned();

    let normalized = normalize_json_prompt_newlines(&source);

    assert_eq!(normalized, "first\nsecond\nthird\rfourth");
    assert_eq!(source, "first\r\nsecond\nthird\rfourth");
    assert_eq!(normalize_json_prompt_newlines(""), "");
}

#[test]
fn json_slash_normalizer_replaces_only_escaped_forward_slashes() {
    let source = r#"{"url":"https:\/\/example.test\/a","backslash":"\\","plain":"/"}"#.to_owned();

    let normalized = normalize_json_forward_slashes(&source);

    assert_eq!(
        normalized,
        r#"{"url":"https://example.test/a","backslash":"\\","plain":"/"}"#
    );
    assert_eq!(
        source,
        r#"{"url":"https:\/\/example.test\/a","backslash":"\\","plain":"/"}"#
    );
}

#[test]
fn clear_instructions_changes_only_the_three_visible_memos() {
    let staged_configuration = StagedConfiguration {
        model: "staged model".to_owned(),
        ..StagedConfiguration::default()
    };
    let mut window = Window {
        prepared_welcome: "prepared welcome".to_owned(),
        visible_welcome: "visible welcome".to_owned(),
        prepared_instructions: "prepared instructions".to_owned(),
        visible_instructions: "visible instructions".to_owned(),
        visible_question: "visible question".to_owned(),
        staged_configuration: staged_configuration.clone(),
        selected_primary_index: 2,
        ..Window::default()
    };

    window.update(Message::ClearInstructions);

    assert_eq!(window.visible_welcome, "");
    assert_eq!(window.visible_instructions, "");
    assert_eq!(window.visible_question, "");
    assert_eq!(window.prepared_welcome, "prepared welcome");
    assert_eq!(window.prepared_instructions, "prepared instructions");
    assert_eq!(window.staged_configuration, staged_configuration);
    assert_eq!(window.selected_primary_index, 2);
}

#[test]
fn instruction_load_selection_preserves_cancel_and_accepted_filter_index() {
    let mut window = Window {
        visible_welcome: "welcome".to_owned(),
        visible_instructions: "instructions".to_owned(),
        visible_question: "question".to_owned(),
        ..Window::default()
    };

    window.handle_instruction_load_selection(None, 7);
    assert_eq!(window.take_instruction_load_request(), None);
    assert_eq!(window.visible_welcome, "welcome");
    assert_eq!(window.visible_instructions, "instructions");
    assert_eq!(window.visible_question, "question");

    window.handle_instruction_load_selection(Some(PathBuf::from("prompt.json")), 7);
    assert_eq!(
        window.take_instruction_load_request(),
        Some(InstructionLoadRequest {
            path: PathBuf::from("prompt.json"),
            filter_index: 7,
        })
    );
}

#[test]
fn instruction_save_selection_preserves_cancel_format_and_separator_flag() {
    let mut window = Window {
        visible_welcome: "welcome".to_owned(),
        visible_instructions: "instructions".to_owned(),
        visible_question: "question".to_owned(),
        ..Window::default()
    };

    window.handle_instruction_save_selection(None, 2);
    assert_eq!(window.take_instruction_save_request(), None);
    assert_eq!(window.visible_welcome, "welcome");
    assert_eq!(window.visible_instructions, "instructions");
    assert_eq!(window.visible_question, "question");

    window.handle_instruction_save_selection(Some(PathBuf::from("prompt.txt")), 2);
    assert_eq!(
        window.take_instruction_save_request(),
        Some(InstructionSaveRequest {
            path: PathBuf::from("prompt.txt"),
            filter_index: 2,
            blank_line_after_sections: true,
        })
    );
}

#[test]
fn json_instruction_load_updates_exact_string_keys_and_normalizes_newlines() {
    let mut window = Window {
        visible_welcome: "old welcome".to_owned(),
        visible_instructions: "old instructions".to_owned(),
        visible_question: "old question".to_owned(),
        ..Window::default()
    };

    window
        .load_instruction_contents(
            "{\"welcome\":\"line 1\\nline 2\",\"Instructions\":\"ignored\",\"question\":\"question\",\"extra\":\"ignored\"}",
            1,
        )
        .expect("load JSON instructions");

    assert_eq!(window.visible_welcome, "line 1\r\nline 2");
    assert_eq!(window.visible_instructions, "old instructions");
    assert_eq!(window.visible_question, "question");
}

#[test]
fn invalid_json_does_not_clear_existing_instruction_fields() {
    let mut window = Window {
        visible_welcome: "welcome".to_owned(),
        visible_instructions: "instructions".to_owned(),
        visible_question: "question".to_owned(),
        ..Window::default()
    };

    assert!(matches!(
        window.load_instruction_contents("not JSON", 1),
        Err(InstructionLoadError::Parse(_))
    ));
    assert_eq!(window.visible_welcome, "welcome");
    assert_eq!(window.visible_instructions, "instructions");
    assert_eq!(window.visible_question, "question");
}

#[test]
fn text_instruction_load_uses_marker_substrings_and_remaining_question_lines() {
    let mut window = Window {
        visible_welcome: "old welcome".to_owned(),
        visible_instructions: "old instructions".to_owned(),
        visible_question: "old question".to_owned(),
        ..Window::default()
    };

    window
        .load_instruction_contents(
            "// Keep the file structure\n// Welcome\nwelcome 1\nwelcome 2\nheading // Instructions\ninstruction\n// Question suffix\nquestion 1\nquestion 2\n",
            2,
        )
        .expect("load text instructions");

    assert_eq!(window.visible_welcome, "welcome 1\r\nwelcome 2\r\n");
    assert_eq!(window.visible_instructions, "instruction\r\n");
    assert_eq!(window.visible_question, "question 1\r\nquestion 2\r\n");
}

#[test]
fn text_instruction_load_does_not_require_or_reorder_markers() {
    let mut window = Window {
        visible_welcome: "old welcome".to_owned(),
        visible_instructions: "old instructions".to_owned(),
        visible_question: "old question".to_owned(),
        ..Window::default()
    };

    window
        .load_instruction_contents("preamble\n// Question\nremaining", 7)
        .expect("load text instructions");

    assert_eq!(window.visible_welcome, "old welcome");
    assert_eq!(window.visible_instructions, "preamble\r\n");
    assert_eq!(window.visible_question, "remaining\r\n");
}

#[test]
fn json_instruction_save_normalizes_values_and_preserves_field_order() {
    let window = Window {
        visible_welcome: "welcome\r\nline".to_owned(),
        visible_instructions: "visit https://example.test/a".to_owned(),
        visible_question: "question\nline".to_owned(),
        ..Window::default()
    };

    let serialized = window
        .serialize_instruction_contents(1, true)
        .expect("serialize JSON instructions");

    assert_eq!(
        serialized,
        "{\"welcome\":\"welcome\\nline\",\"instructions\":\"visit https://example.test/a\",\"question\":\"question\\nline\"}"
    );
    assert_eq!(window.visible_welcome, "welcome\r\nline");
    assert_eq!(window.visible_question, "question\nline");
}

#[test]
fn text_instruction_save_writes_headings_memo_lines_and_blank_separators() {
    let window = Window {
        visible_welcome: "welcome 1\r\nwelcome 2\r\n".to_owned(),
        visible_instructions: "instruction".to_owned(),
        visible_question: String::new(),
        ..Window::default()
    };

    let serialized = window
        .serialize_instruction_contents(2, true)
        .expect("serialize text instructions");

    assert_eq!(
        serialized,
        "// Keep the file structure\r\n// Welcome\r\nwelcome 1\r\nwelcome 2\r\n\r\n// Instructions\r\ninstruction\r\n\r\n// Question\r\n\r\n"
    );
}

#[test]
fn text_instruction_save_can_omit_blank_separators() {
    let window = Window {
        visible_welcome: "welcome".to_owned(),
        visible_instructions: "instructions".to_owned(),
        visible_question: "question".to_owned(),
        ..Window::default()
    };

    let serialized = window
        .serialize_instruction_contents(9, false)
        .expect("serialize text instructions");

    assert_eq!(
        serialized,
        "// Keep the file structure\r\n// Welcome\r\nwelcome\r\n// Instructions\r\ninstructions\r\n// Question\r\nquestion\r\n"
    );
}

#[test]
fn set_api_key_uses_x_and_y_from_two_pointer_reads() {
    let mut window = Window {
        visible_welcome: "unchanged".to_owned(),
        ..Window::default()
    };
    let points = [
        Some(ScreenPoint { x: 12, y: 99 }),
        Some(ScreenPoint { x: 88, y: 34 }),
    ];
    let mut reads = points.into_iter();

    window.set_api_key_click(|| reads.next().expect("pointer read"));

    assert_eq!(
        window.take_api_key_menu_position(),
        Some(ScreenPoint { x: 12, y: 34 })
    );
    assert_eq!(window.visible_welcome, "unchanged");
}

#[test]
fn failed_pointer_reads_still_open_api_key_menu_at_zero_coordinates() {
    let mut window = Window::default();
    let points = [None, Some(ScreenPoint { x: 10, y: 20 })];
    let mut reads = points.into_iter();

    window.set_api_key_click(|| reads.next().expect("pointer read"));

    assert_eq!(
        window.take_api_key_menu_position(),
        Some(ScreenPoint { x: 0, y: 20 })
    );
    assert_eq!(window.take_api_key_menu_position(), None);
}

#[test]
fn accepted_api_key_dialog_writes_exact_text_immediately() {
    let mut window = Window::default();
    let mut store = RecordingApiKeyStore::default();

    window
        .edit_api_key(
            1,
            "GROQ_API_KEY",
            |dialog| {
                assert_eq!(dialog.prompt(), "Enter your GROQ API Key:");
                dialog.update(set_api_key::Message::KeyChanged("  key\r\n".to_owned()));
                1
            },
            &mut store,
        )
        .expect("store accepted API key");

    assert_eq!(
        store.writes,
        [("GROQ_API_KEY".to_owned(), "  key\r\n".to_owned())]
    );
}

#[test]
fn cancelled_api_key_dialog_discards_text_without_store_access() {
    let mut window = Window::default();
    let mut store = RecordingApiKeyStore::default();

    window
        .edit_api_key(
            3,
            "OLLAMA_API_KEY",
            |dialog| {
                assert_eq!(dialog.prompt(), "Enter your Ollama API Key:");
                dialog.update(set_api_key::Message::KeyChanged("discarded".to_owned()));
                2
            },
            &mut store,
        )
        .expect("cancel dialog");

    assert!(store.writes.is_empty());
}

#[test]
fn accepted_empty_api_key_is_not_validated() {
    let mut window = Window::default();
    let mut store = RecordingApiKeyStore::default();

    window
        .edit_api_key(0, "OPENAI_API_KEY", |_| 1, &mut store)
        .expect("store empty API key");

    assert_eq!(store.writes, [("OPENAI_API_KEY".to_owned(), String::new())]);
}

#[test]
fn provider_menu_wrappers_use_exact_selectors_and_value_names() {
    let mut window = Window::default();
    let mut store = RecordingApiKeyStore::default();

    window
        .set_groq_api_key(
            |dialog| {
                assert_eq!(dialog.provider_selector(), 1);
                dialog.update(set_api_key::Message::KeyChanged("groq".to_owned()));
                1
            },
            &mut store,
        )
        .expect("set GROQ key");
    window
        .set_ollama_api_key(
            |dialog| {
                assert_eq!(dialog.provider_selector(), 3);
                dialog.update(set_api_key::Message::KeyChanged("ollama".to_owned()));
                1
            },
            &mut store,
        )
        .expect("set Ollama key");
    window
        .set_openai_api_key(
            |dialog| {
                assert_eq!(dialog.provider_selector(), 0);
                dialog.update(set_api_key::Message::KeyChanged("openai".to_owned()));
                1
            },
            &mut store,
        )
        .expect("set OpenAI key");
    window
        .set_openrouter_api_key(
            |dialog| {
                assert_eq!(dialog.provider_selector(), 2);
                dialog.update(set_api_key::Message::KeyChanged("openrouter".to_owned()));
                1
            },
            &mut store,
        )
        .expect("set OpenRouter key");

    assert_eq!(
        store.writes,
        [
            ("GROQ_API_KEY".to_owned(), "groq".to_owned()),
            ("OLLAMA_API_KEY".to_owned(), "ollama".to_owned()),
            ("OPENAI_API_KEY".to_owned(), "openai".to_owned()),
            ("OPENROUTER_API_KEY".to_owned(), "openrouter".to_owned()),
        ]
    );
}

#[test]
fn interface_port_click_obeys_setup_guard_and_formats_selected_staged_port() {
    let mut window = Window {
        configuration_loaded: false,
        local_port_slot: 1,
        local_port_text: "uncommitted".to_owned(),
        staged_configuration: StagedConfiguration {
            local_ports: [11434, -22, 8080],
            ..StagedConfiguration::default()
        },
        ..Window::default()
    };

    window.update(Message::InterfacePortClicked);
    assert_eq!(window.local_port_text(), "uncommitted");

    window.configuration_loaded = true;
    window.update(Message::InterfacePortClicked);
    assert_eq!(window.local_port_text(), "-22");
    assert_eq!(window.staged_configuration.local_ports, [11434, -22, 8080]);
}

#[test]
fn duplicate_voices_click_uses_interface_port_slot_and_overwrites_edit() {
    let mut window = Window {
        configuration_loaded: true,
        local_port_slot: 2,
        local_port_text: "edited but not committed".to_owned(),
        voice_index: 0,
        staged_configuration: StagedConfiguration {
            local_ports: [1, 2, 65_535],
            ..StagedConfiguration::default()
        },
        ..Window::default()
    };

    window.update(Message::VoicesClicked);

    assert_eq!(window.local_port_text(), "65535");
    assert_eq!(window.voice_index, 0);
}

#[test]
fn model_click_normalizes_local_suffix_and_updates_selected_mode_tokens() {
    let mut window = Window {
        configuration_loaded: true,
        visible_models: vec!["Local |   qwen model   ".to_owned()],
        selected_primary_index: 0,
        extraction_mode: 1,
        staged_configuration: StagedConfiguration {
            model: "staged model".to_owned(),
            ..StagedConfiguration::default()
        },
        ..Window::default()
    };

    window.model_clicked("|");

    assert_eq!(window.selected_model_token(), "<qwen model>");
    assert_eq!(window.intent_model_token(), "<qwen model>");
    assert_eq!(window.staged_configuration.model, "staged model");
    assert_eq!(
        window.extract_model_presentation,
        ExtractModelPresentation::HiddenDisabled
    );
}

#[test]
fn model_click_keeps_nonlocal_or_delimiter_free_model_text() {
    let mut window = Window {
        configuration_loaded: true,
        visible_models: vec!["OpenAI | gpt-model".to_owned(), "Local model".to_owned()],
        selected_primary_index: 0,
        extraction_mode: 0,
        intent_model_token: "<fast-model>".to_owned(),
        ..Window::default()
    };

    window.model_clicked("|");
    assert_eq!(window.selected_model_token(), "<OpenAI | gpt-model>");
    assert_eq!(window.intent_model_token(), "<fast-model>");
    assert_eq!(window.intent_model_text, "<fast-model>");
    assert_eq!(
        window.extract_model_presentation,
        ExtractModelPresentation::VisibleEnabled
    );

    window.selected_primary_index = 1;
    window.model_clicked("|");
    assert_eq!(window.selected_model_token(), "<Local model>");
}

#[test]
fn local_model_suffix_is_limited_to_255_characters_before_trim() {
    let suffix = format!("  {}tail", "x".repeat(255));
    let mut window = Window {
        visible_models: vec![format!("Local |{suffix}")],
        selected_primary_index: 0,
        ..Window::default()
    };

    window.model_clicked("|");

    assert_eq!(
        window.selected_model_token(),
        format!("<{}>", "x".repeat(253))
    );
}

#[test]
fn tina_llm_identifier_uses_long_form_except_for_lm_studio() {
    let mut window = Window {
        tina_llm_versions: vec!["3".to_owned(), "4".to_owned()],
        tina_llm_version_index: 1,
        interface_index: 0,
        ..Window::default()
    };

    window.build_tina_llm_identifier();
    assert_eq!(window.tina_llm_identifier(), "DesignSoft/TINA_AI4_Q4");

    window.interface_index = 1;
    window.build_tina_llm_identifier();
    assert_eq!(window.tina_llm_identifier(), "tina_ai4");

    window.interface_index = 2;
    window.build_tina_llm_identifier();
    assert_eq!(window.tina_llm_identifier(), "DesignSoft/TINA_AI4_Q4");
}

#[test]
fn negative_tina_llm_selection_falls_back_to_first_version() {
    let mut window = Window {
        tina_llm_versions: vec!["first".to_owned(), "second".to_owned()],
        tina_llm_version_index: -1,
        interface_index: 1,
        ..Window::default()
    };

    window.build_tina_llm_identifier();

    assert_eq!(window.tina_llm_identifier(), "tina_aifirst");
    assert_eq!(window.tina_llm_version_index, -1);
    assert_eq!(window.interface_index, 1);
}

#[test]
fn tina_llm_click_is_no_op_before_form_show_ready_state() {
    let mut window = Window {
        configuration_loaded: false,
        tina_llm_versions: vec!["4".to_owned()],
        tina_llm_identifier: "old identifier".to_owned(),
        intent_model_token: "<old token>".to_owned(),
        ..Window::default()
    };

    window.update(Message::TinaLlmClicked);

    assert_eq!(window.tina_llm_identifier(), "old identifier");
    assert_eq!(window.intent_model_token(), "<old token>");
}

#[test]
fn tina_llm_click_rebuilds_fast_token_and_presentation_only() {
    let mut window = Window {
        configuration_loaded: true,
        tina_llm_versions: vec!["4".to_owned()],
        tina_llm_version_index: 0,
        interface_index: 1,
        extraction_mode: 0,
        staged_configuration: StagedConfiguration {
            tina_llm_version: "staged".to_owned(),
            ..StagedConfiguration::default()
        },
        ..Window::default()
    };

    window.update(Message::TinaLlmClicked);

    assert_eq!(window.tina_llm_identifier(), "tina_ai4");
    assert_eq!(window.intent_model_token(), "<tina_ai4>");
    assert_eq!(window.intent_model_text, "<tina_ai4>");
    assert_eq!(
        window.extract_model_presentation,
        ExtractModelPresentation::VisibleEnabled
    );
    assert_eq!(window.staged_configuration.tina_llm_version, "staged");
    assert_eq!(window.interface_index, 1);
}

#[test]
fn extraction_mode_click_obeys_ready_guard() {
    let mut window = Window {
        configuration_loaded: false,
        extraction_mode: 0,
        intent_model_token: "<fast>".to_owned(),
        intent_model_text: "old text".to_owned(),
        extract_model_presentation: ExtractModelPresentation::HiddenDisabled,
        ..Window::default()
    };

    window.update(Message::ExtractionModeClicked);

    assert_eq!(window.intent_model_text, "old text");
    assert_eq!(
        window.extract_model_presentation,
        ExtractModelPresentation::HiddenDisabled
    );
}

#[test]
fn extraction_mode_click_shows_fast_controls_and_hides_other_modes() {
    let mut window = Window {
        configuration_loaded: true,
        extraction_mode: 0,
        intent_model_token: "<fast>".to_owned(),
        intent_model_text: "old text".to_owned(),
        staged_configuration: StagedConfiguration {
            extraction_mode: 7,
            ..StagedConfiguration::default()
        },
        ..Window::default()
    };

    window.update(Message::ExtractionModeClicked);
    assert_eq!(window.intent_model_text, "<fast>");
    assert_eq!(
        window.extract_model_presentation,
        ExtractModelPresentation::VisibleEnabled
    );

    window.extraction_mode = 2;
    window.update(Message::ExtractionModeClicked);
    assert_eq!(window.intent_model_text, "<fast>");
    assert_eq!(
        window.extract_model_presentation,
        ExtractModelPresentation::HiddenDisabled
    );
    assert_eq!(window.staged_configuration.extraction_mode, 7);
}
