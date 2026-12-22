use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum NavigationEvent {
    Resolve(String),
    Open(String),
}

#[derive(Debug, Default)]
struct NavigationRecorder {
    resolved: Option<String>,
    events: Vec<NavigationEvent>,
}

impl LinkNavigation for NavigationRecorder {
    fn resolve_prefixed_target(&mut self, target: &str) -> Option<String> {
        self.events
            .push(NavigationEvent::Resolve(target.to_owned()));
        self.resolved.clone()
    }

    fn open_external(&mut self, target: &str) {
        self.events.push(NavigationEvent::Open(target.to_owned()));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EffectEvent {
    Configure(String, String),
    Temperature(String),
    Parameter(String, String, Option<String>),
    Analysis(AnalysisKind),
    Tool(String),
    FourierPreflight,
    FourierRequest(String),
    SharedResults,
    FourierGenerate(FourierDataHandle, FourierOptions),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum PreflightResult {
    #[default]
    Continue,
    Stop,
}

#[derive(Debug, Default)]
struct EffectRecorder {
    events: Vec<EffectEvent>,
    preflight: PreflightResult,
    data: Option<FourierDataHandle>,
    options: FourierOptions,
}

impl TdlEffects for EffectRecorder {
    fn configure_component(&mut self, _: &SchematicContext, label: &str, path: &str) {
        self.events
            .push(EffectEvent::Configure(label.to_owned(), path.to_owned()));
    }

    fn set_temperature(&mut self, _: &SchematicContext, value: &str) {
        self.events.push(EffectEvent::Temperature(value.to_owned()));
    }

    fn set_parameter(
        &mut self,
        _: &SchematicContext,
        target: &str,
        value: &str,
        parameter_index: Option<&str>,
    ) {
        self.events.push(EffectEvent::Parameter(
            target.to_owned(),
            value.to_owned(),
            parameter_index.map(str::to_owned),
        ));
    }

    fn run_analysis(&mut self, _: &SchematicContext, analysis: AnalysisKind) {
        self.events.push(EffectEvent::Analysis(analysis));
    }

    fn run_tool(&mut self, _: &SchematicContext, command: &str) {
        self.events.push(EffectEvent::Tool(command.to_owned()));
    }

    fn fourier_preflight_stops(&mut self, _: &SchematicContext) -> bool {
        self.events.push(EffectEvent::FourierPreflight);
        self.preflight == PreflightResult::Stop
    }

    fn request_fourier_data(
        &mut self,
        _: &SchematicContext,
        selector: &str,
    ) -> Option<FourierDataHandle> {
        self.events
            .push(EffectEvent::FourierRequest(selector.to_owned()));
        self.data
    }

    fn show_shared_results(&mut self, _: &SchematicContext) {
        self.events.push(EffectEvent::SharedResults);
    }

    fn fourier_options(&self) -> FourierOptions {
        self.options
    }

    fn generate_fourier_results(
        &mut self,
        _: &SchematicContext,
        data: FourierDataHandle,
        options: FourierOptions,
    ) {
        self.events
            .push(EffectEvent::FourierGenerate(data, options));
    }
}

fn linked_text(target: &str) -> RenderedTextState {
    RenderedTextState {
        text: "link".to_owned(),
        links: vec![ActionLink {
            range: 1..4,
            target: target.to_owned(),
        }],
        ..RenderedTextState::default()
    }
}

#[test]
fn complete_copy_replaces_all_state_and_derives_popup_flag() {
    let source = SystemText {
        rendered: RenderedTextState {
            text: "copied".to_owned(),
            font_family: "Tina Sans".to_owned(),
            font_size: 14,
            dimensions: DimensionCache {
                width: Some(80),
                height: Some(20),
            },
            popup_text: false,
            ..RenderedTextState::default()
        },
        enabled: false,
        size: 18,
        mode: SystemTextMode::POPUP,
        geometry: TextGeometry {
            left: 1,
            top: 2,
            right: 81,
            bottom: 22,
            rotation: 90,
        },
        foreground: TextColor([1, 2, 3, 255]),
        border_color: TextColor([4, 5, 6, 255]),
        border: BorderStyle::Dotted,
        background_color: TextColor([7, 8, 9, 255]),
        background: BackgroundStyle::Opaque,
        link: Some("https://example.test".to_owned()),
        curve_link: Some(DiagramCurveLink {
            curve_id: 14,
            first_marker: 15,
            second_marker: 16,
        }),
        extension: SystemTextExtension {
            tag: 11,
            layer: 12,
            application_flags: 13,
        },
    };
    let mut destination = SystemText::default();

    destination.copy_complete_from(&source);

    let mut expected = source;
    expected.rendered.popup_text = true;
    assert_eq!(destination, expected);
}

#[test]
fn diagram_text_constructor_applies_recovered_owned_defaults() {
    let text = SystemText::new_diagram_text();

    assert!(text.enabled);
    assert_eq!(text.size, 12);
    assert_eq!(text.rendered.font_family, "Arial");
    assert_eq!(text.rendered.font_size, 12);
    assert_eq!(text.background, BackgroundStyle::Transparent);
    assert_eq!(text.background_color, TextColor([255, 255, 255, 255]));
    assert_eq!(text.border, BorderStyle::None);
    assert_eq!(text.curve_link, None);
    assert_eq!(text.link, None);
    assert_eq!(text.extension, SystemTextExtension::default());
}

#[test]
fn invalidation_clears_both_dimension_caches() {
    let mut rendered = RenderedTextState {
        dimensions: DimensionCache {
            width: Some(120),
            height: Some(40),
        },
        ..RenderedTextState::default()
    };

    rendered.invalidate_dimensions();

    assert_eq!(rendered.dimensions, DimensionCache::default());
}

#[test]
fn activation_returns_false_when_position_has_no_link() {
    let rendered = linked_text("https://example.test");
    let mut navigation = NavigationRecorder::default();
    let mut effects = EffectRecorder::default();

    let handled =
        rendered.activate_link(4, Some(&SchematicContext(1)), &mut navigation, &mut effects);

    assert!(!handled);
    assert!(navigation.events.is_empty());
    assert!(effects.events.is_empty());
}

#[test]
fn activation_opens_resolved_path_before_tdl_routing() {
    let rendered = linked_text("tdl://analysis.dig");
    let mut navigation = NavigationRecorder {
        resolved: Some("C:\\Tina\\analysis.dig".to_owned()),
        events: Vec::new(),
    };
    let mut effects = EffectRecorder::default();

    let handled =
        rendered.activate_link(2, Some(&SchematicContext(1)), &mut navigation, &mut effects);

    assert!(handled);
    assert_eq!(
        navigation.events,
        vec![
            NavigationEvent::Resolve("tdl://analysis.dig".to_owned()),
            NavigationEvent::Open("C:\\Tina\\analysis.dig".to_owned()),
        ]
    );
    assert!(effects.events.is_empty());
}

#[test]
fn activation_routes_tdl_target_but_still_handles_missing_context() {
    let rendered = linked_text("tdl://analysis.dig");
    let mut navigation = NavigationRecorder::default();
    let mut effects = EffectRecorder::default();

    let handled = rendered.activate_link(2, None, &mut navigation, &mut effects);

    assert!(handled);
    assert_eq!(
        navigation.events,
        vec![NavigationEvent::Resolve("tdl://analysis.dig".to_owned())]
    );
    assert!(effects.events.is_empty());
}

#[test]
fn dispatcher_routes_supported_command_namespaces() {
    let context = SchematicContext(7);
    let mut effects = EffectRecorder::default();

    dispatch_tdl(
        "tdl://component.config:R1:C:\\parts\\r.cnf;set:TEMP:27;set:R1:12k:2;analysis.ac.transfer;tools.report",
        Some(&context),
        &mut effects,
    );

    assert_eq!(
        effects.events,
        vec![
            EffectEvent::Configure("R1".to_owned(), "C:\\parts\\r.cnf".to_owned()),
            EffectEvent::Temperature("27".to_owned()),
            EffectEvent::Parameter("R1".to_owned(), "12k".to_owned(), Some("2".to_owned())),
            EffectEvent::Analysis(AnalysisKind::AcTransfer),
            EffectEvent::Tool("report".to_owned()),
        ]
    );
}

#[test]
fn fourier_preflight_can_stop_all_later_effects() {
    let mut effects = EffectRecorder {
        preflight: PreflightResult::Stop,
        ..EffectRecorder::default()
    };

    dispatch_tdl(
        "tdl://analysis.fourier.spectrum",
        Some(&SchematicContext(1)),
        &mut effects,
    );

    assert_eq!(effects.events, vec![EffectEvent::FourierPreflight]);
}

#[test]
fn fourier_shows_shared_results_without_a_data_handle() {
    let mut effects = EffectRecorder::default();

    dispatch_tdl(
        "tdl://analysis.fourier.spectrum",
        Some(&SchematicContext(1)),
        &mut effects,
    );

    assert_eq!(
        effects.events,
        vec![
            EffectEvent::FourierPreflight,
            EffectEvent::FourierRequest(EVERY_CURVE_SELECTOR.to_owned()),
            EffectEvent::SharedResults,
        ]
    );
}

#[test]
fn fourier_uses_default_mask_only_when_configured_mask_is_zero() {
    let data = FourierDataHandle(9);
    let mut effects = EffectRecorder {
        data: Some(data),
        options: FourierOptions {
            output_mask: 0,
            first_option: 4,
            second_option: 5,
        },
        ..EffectRecorder::default()
    };

    dispatch_tdl(
        "tdl://analysis.fourier.spectrum",
        Some(&SchematicContext(1)),
        &mut effects,
    );

    assert_eq!(
        effects.events.last(),
        Some(&EffectEvent::FourierGenerate(
            data,
            FourierOptions {
                output_mask: DEFAULT_FOURIER_OUTPUT_MASK,
                first_option: 4,
                second_option: 5,
            }
        ))
    );
}
