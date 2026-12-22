use super::*;

fn populated() -> Settings {
    let mut settings = Settings::default();
    for message in [
        Message::TemperatureStartChanged(" -40 ".into()),
        Message::TemperatureEndChanged("125".into()),
        Message::TemperatureCasesChanged("10".into()),
        Message::TemperatureSeparateViewsToggled(true),
        Message::SweepTypeSelected(SweepType::List),
        Message::SteppingSelected(Stepping::Parallel),
        Message::ParameterSeparateViewsToggled(true),
        Message::WorstCaseCasesChanged("37".into()),
        Message::WorstCaseDrawNominalToggled(true),
        Message::WorstCaseMethodSelected(WorstCaseMethod::Analytic),
        Message::MonteCarloPopulationChanged("95%".into()),
        Message::MonteCarloCasesChanged("100".into()),
        Message::MonteCarloDrawNominalToggled(true),
    ] {
        settings.update(message);
    }
    settings
}

#[test]
fn switching_pages_and_non_field_commands_preserve_all_four_page_drafts() {
    let mut settings = populated();
    for mode in Mode::ALL {
        let mut expected = settings.clone();
        expected.mode = mode;
        settings.update(Message::ModeSelected(mode));
        assert_eq!(settings, expected);
        for command in [
            Message::EditListPressed,
            Message::Accepted,
            Message::Cancelled,
            Message::HelpRequested,
        ] {
            settings.update(command);
            assert_eq!(settings, expected);
        }
    }
}

#[test]
fn message_transport_keeps_literal_text_and_named_choices_without_accepting_wrong_shapes() {
    let mut settings = populated();
    let before = settings.clone();
    let text = "unparsed Ω😀\r\n1k\0";
    let message: Message = serde_json::from_value(serde_json::json!({
        "type": "temperatureStartChanged", "value": text
    }))
    .unwrap();
    let wire = serde_json::to_value(&message).unwrap();
    assert_eq!(wire["type"], "temperatureStartChanged");
    assert_eq!(wire["value"], text);
    settings.update(message);
    let mut expected = before;
    expected.temperature_start = text.into();
    assert_eq!(settings, expected);
    let mode: Message = serde_json::from_value(serde_json::json!({
        "type": "modeSelected", "value": "monteCarlo"
    }))
    .unwrap();
    settings.update(mode);
    assert_eq!(settings.mode, Mode::MonteCarlo);
    for invalid in [
        serde_json::json!({"type": "modeSelected", "value": "unknown"}),
        serde_json::json!({"type": "temperatureStartChanged", "value": 125}),
        serde_json::json!({"type": "temperatureSeparateViewsToggled", "value": "true"}),
        serde_json::json!({"type": "temperatureStartChanged", "value": "125", "extra": true}),
    ] {
        assert!(serde_json::from_value::<Message>(invalid).is_err());
    }
}

#[test]
fn settings_transport_retains_hidden_pages_and_requires_a_complete_known_state() {
    let mut settings = populated();
    settings.update(Message::ModeSelected(Mode::Single));
    let wire = serde_json::to_value(&settings).unwrap();
    assert_eq!(wire["mode"], "single");
    assert_eq!(wire["sweepType"], "list");
    assert_eq!(wire["stepping"], "parallel");
    assert_eq!(wire["worstCaseMethod"], "analytic");
    assert_eq!(wire["temperatureStart"], " -40 ");
    assert_eq!(wire["monteCarloPopulation"], "95%");
    assert_eq!(
        serde_json::from_value::<Settings>(wire.clone()).unwrap(),
        settings
    );
    let mut unknown = wire.clone();
    unknown["extra"] = true.into();
    assert!(serde_json::from_value::<Settings>(unknown).is_err());
    let mut incomplete = wire;
    incomplete
        .as_object_mut()
        .unwrap()
        .remove("monteCarloCases");
    assert!(serde_json::from_value::<Settings>(incomplete).is_err());
}
