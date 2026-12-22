use super::*;

#[test]
fn update_routes_each_macro_property_message() {
    let mut window = Window::default();
    for message in [
        Message::NameChanged("Macro".to_owned()),
        Message::DefaultLabelChanged("Label".to_owned()),
        Message::DefaultParametersChanged("A=1".to_owned()),
        Message::BrowseShape,
        Message::StoreByContent,
        Message::EmbedMacro,
        Message::UpdateAutoShape,
        Message::Accept,
        Message::Cancel,
        Message::NoOp,
    ] {
        drop(window.update(message));
    }
    assert_eq!(window.take_action(), Some(Action::CloseCancelled));
}

#[derive(Debug, Default)]
struct FixedMeasurer;

impl TextMeasurer for FixedMeasurer {
    fn measure(&self, text: &str, role: TextRole) -> TextExtent {
        let multiplier = match role {
            TextRole::Caption => 7,
            TextRole::PinLabel { emphasized: false } => 9,
            TextRole::PinLabel { emphasized: true } => 12,
        };
        TextExtent {
            width: i32::try_from(text.len()).unwrap_or(i32::MAX) * multiplier,
            height: 10,
        }
    }
}

#[derive(Debug)]
struct FakeDialog {
    result: ShapeDialogResult,
    calls: usize,
    initial_shape: Option<String>,
}

impl ShapeDialog for FakeDialog {
    fn select_shape(&mut self, _circuit: &MacroCircuit, current_shape: &str) -> ShapeDialogResult {
        self.calls += 1;
        self.initial_shape = Some(current_shape.to_owned());
        self.result.clone()
    }
}

fn definition() -> MacroDefinition {
    MacroDefinition {
        name: "Old name".into(),
        default_label: "Old label".into(),
        default_parameters: "R=1k".into(),
        shape: ShapeReference {
            library_qualifier: Some("Library".into()),
            name: "Old shape".into(),
        },
        referenced_storage: true,
        storage_reference: "library.tsm".into(),
        active_shape: None,
        live_graphic_shape: Some(AutoShape {
            name: "Old shape".into(),
            body: Bounds {
                left: -8,
                top: -8,
                right: 8,
                bottom: 8,
            },
            caption_position: Point { x: 0, y: 0 },
            pins: Vec::new(),
        }),
    }
}

fn circuit() -> MacroCircuit {
    MacroCircuit {
        terminals: vec![
            Terminal {
                label: "IN_B".into(),
                side: TerminalSide::Left,
                order: 20,
                emphasized: false,
            },
            Terminal {
                label: "IN_A".into(),
                side: TerminalSide::Left,
                order: 10,
                emphasized: true,
            },
            Terminal {
                label: "CLOCK".into(),
                side: TerminalSide::Top,
                order: 0,
                emphasized: false,
            },
            Terminal {
                label: "OUT".into(),
                side: TerminalSide::Right,
                order: 0,
                emphasized: false,
            },
            Terminal {
                label: "GROUND".into(),
                side: TerminalSide::Bottom,
                order: 0,
                emphasized: false,
            },
        ],
    }
}

#[test]
fn auto_shape_groups_orders_and_aligns_terminals() {
    let shape = generate_auto_shape(&circuit(), "Amplifier", &FixedMeasurer);

    assert_eq!(shape.name, "Amplifier");
    assert_eq!(shape.body.width() % PIN_SPACING, 0);
    assert_eq!(shape.body.height() % PIN_SPACING, 0);
    assert_eq!(shape.pins.len(), 5);
    assert_eq!(shape.pins[0].label, "IN_A");
    assert_eq!(shape.pins[1].label, "IN_B");
    assert_eq!(shape.pins[0].position.x, shape.body.left);
    assert_eq!(shape.pins[2].position.y, shape.body.top);
    assert_eq!(shape.pins[3].position.x, shape.body.right);
    assert_eq!(shape.pins[4].position.y, shape.body.bottom);
}

#[test]
fn shape_browse_no_op_paths_preserve_staged_values() {
    let mut no_circuit = Window::new(definition(), MacroInstance::default(), None);
    let mut dialog = FakeDialog {
        result: ShapeDialogResult::Accepted(Some(ShapeSelection {
            display_name: "New".into(),
            library_qualifier: "Other".into(),
        })),
        calls: 0,
        initial_shape: None,
    };
    no_circuit.browse_shape(&mut dialog);
    assert_eq!(dialog.calls, 0);
    assert_eq!(no_circuit.shape_name(), "Old shape");

    let mut window = Window::new(definition(), MacroInstance::default(), Some(circuit()));
    dialog.result = ShapeDialogResult::Cancelled;
    window.browse_shape(&mut dialog);
    assert_eq!(window.shape_name(), "Old shape");
    dialog.result = ShapeDialogResult::Accepted(None);
    window.browse_shape(&mut dialog);
    assert_eq!(window.shape_qualifier(), "Library");
}

#[test]
fn shape_browse_stages_both_selected_values() {
    let mut window = Window::new(definition(), MacroInstance::default(), Some(circuit()));
    let mut dialog = FakeDialog {
        result: ShapeDialogResult::Accepted(Some(ShapeSelection {
            display_name: "New shape".into(),
            library_qualifier: "Other library".into(),
        })),
        calls: 0,
        initial_shape: None,
    };

    window.browse_shape(&mut dialog);

    assert_eq!(dialog.initial_shape.as_deref(), Some("Old shape"));
    assert_eq!(window.shape_name(), "New shape");
    assert_eq!(window.shape_qualifier(), "Other library");
    assert_eq!(window.definition().shape.name, "Old shape");
}

#[test]
fn storage_and_embed_commands_only_change_staged_state() {
    let instance = MacroInstance {
        embed_reference: "external.tsm".into(),
    };
    let mut window = Window::new(definition(), instance, Some(circuit()));

    window.stage_store_by_content();
    window.stage_embed_macro();

    assert!(!window.staged_referenced_storage());
    assert!(!window.change_storage_enabled());
    assert_eq!(window.staged_embed_reference(), "");
    assert!(!window.embed_enabled());
    assert!(window.definition().referenced_storage);
    assert_eq!(window.instance().embed_reference, "external.tsm");
}

#[test]
fn accept_applies_staged_fields_and_clears_reference_storage() {
    let instance = MacroInstance {
        embed_reference: "external.tsm".into(),
    };
    let mut window = Window::new(definition(), instance, Some(circuit()));
    let _ = window.update(Message::NameChanged("New name".into()));
    let _ = window.update(Message::DefaultLabelChanged("New label".into()));
    let _ = window.update(Message::DefaultParametersChanged("C=2u".into()));
    let mut dialog = FakeDialog {
        result: ShapeDialogResult::Accepted(Some(ShapeSelection {
            display_name: "Catalog shape".into(),
            library_qualifier: "Catalog".into(),
        })),
        calls: 0,
        initial_shape: None,
    };
    window.browse_shape(&mut dialog);
    window.stage_store_by_content();
    window.stage_embed_macro();

    window.accept();

    assert!(window.is_accepted());
    assert_eq!(window.definition().name, "New name");
    assert_eq!(window.definition().default_label, "New label");
    assert_eq!(window.definition().default_parameters, "C=2u");
    assert_eq!(window.definition().shape.name, "Catalog shape");
    assert_eq!(
        window.definition().shape.library_qualifier.as_deref(),
        Some("Catalog")
    );
    assert!(!window.definition().referenced_storage);
    assert_eq!(window.definition().storage_reference, "");
    assert_eq!(window.instance().embed_reference, "");
}

#[test]
fn update_auto_shape_without_working_circuit_is_no_op() {
    let original = definition();
    let mut window = Window::new(original.clone(), MacroInstance::default(), None);

    assert!(!window.update_auto_shape(&FixedMeasurer));
    assert_eq!(window.definition(), &original);
    assert_eq!(window.notification_resource(), None);
}

#[test]
fn update_auto_shape_mutates_definition_and_live_graphic_immediately() {
    let mut window = Window::new(definition(), MacroInstance::default(), Some(circuit()));
    let _ = window.update(Message::NameChanged("Generated".into()));

    assert!(window.update_auto_shape(&FixedMeasurer));

    let Some(active) = window.definition().active_shape.clone() else {
        panic!("the generated shape must be active");
    };
    assert_eq!(active.name, "Generated");
    assert_eq!(window.definition().shape.name, "Generated");
    assert_eq!(window.definition().shape.library_qualifier, None);
    assert_eq!(
        window.definition().live_graphic_shape.as_ref(),
        Some(&active)
    );
    assert_eq!(window.shape_name(), "Generated");
    assert_eq!(window.shape_qualifier(), "");
    assert_eq!(
        window.notification_resource(),
        Some(AUTO_SHAPE_UPDATED_RESOURCE)
    );
    let _ = window.update(Message::Cancel);
    assert_eq!(window.definition().active_shape.as_ref(), Some(&active));
}

#[derive(Debug, Default)]
struct CreateHost {
    embedded: Option<MacroCircuit>,
    loads: Vec<(String, Option<String>)>,
    help_contexts: Vec<u32>,
}

impl MacroPropertiesCreateHost for CreateHost {
    fn load_embedded_circuit(
        &mut self,
        content: &str,
        secondary: Option<&str>,
    ) -> Option<MacroCircuit> {
        self.loads
            .push((content.to_owned(), secondary.map(ToOwned::to_owned)));
        self.embedded.clone()
    }

    fn set_help_context(&mut self, context: u32) {
        self.help_contexts.push(context);
    }
}

fn stored_definition(reference: &str, referenced_storage: bool) -> MacroDefinition {
    MacroDefinition {
        name: "Amplifier".to_owned(),
        default_label: "U".to_owned(),
        default_parameters: "gain=10".to_owned(),
        shape: ShapeReference {
            library_qualifier: None,
            name: "OpAmp".to_owned(),
        },
        referenced_storage,
        storage_reference: reference.to_owned(),
        active_shape: None,
        live_graphic_shape: None,
    }
}

#[test]
fn a_reference_without_the_separator_stays_whole_in_the_content_edit() {
    assert_eq!(
        split_storage_reference(r"C:/Macros/amp.tsm", '|'),
        StorageReferenceParts {
            qualifier: String::new(),
            content: r"C:/Macros/amp.tsm".to_owned(),
        }
    );
}

#[test]
fn a_reference_with_the_separator_hides_the_leading_qualifier() {
    assert_eq!(
        split_storage_reference(r"lib|C:/Macros/amp.tsm", '|'),
        StorageReferenceParts {
            qualifier: "lib".to_owned(),
            content: r"C:/Macros/amp.tsm".to_owned(),
        }
    );
    assert_eq!(
        split_storage_reference("|tail", '|'),
        StorageReferenceParts {
            qualifier: String::new(),
            content: "tail".to_owned(),
        }
    );
}

#[test]
fn create_seeds_the_edits_and_borrows_a_loaded_circuit() {
    let mut host = CreateHost::default();
    let circuit = MacroCircuit {
        terminals: Vec::new(),
    };

    let staging = create_macro_properties_staging(
        &stored_definition("lib|amp.tsm", true),
        "embedded-ref",
        MacroStorageSource::LoadedCircuit(circuit.clone()),
        '|',
        &mut host,
    );

    assert_eq!(staging.name, "Amplifier");
    assert_eq!(staging.shape, "OpAmp");
    assert_eq!(staging.default_label, "U");
    assert_eq!(staging.default_parameters, "gain=10");
    assert_eq!(staging.content, "amp.tsm");
    assert_eq!(staging.storage_qualifier, "lib");
    assert_eq!(staging.working_circuit, Some(circuit));
    assert!(!staging.owns_working_circuit);
    assert!(staging.change_storage_enabled);
    assert!(staging.embed_enabled);
    assert_eq!(host.help_contexts, [HELP_CONTEXT]);
    assert!(host.loads.is_empty());
}

#[test]
fn create_owns_a_circuit_it_builds_from_embedded_content() {
    let mut host = CreateHost {
        embedded: Some(MacroCircuit {
            terminals: Vec::new(),
        }),
        ..CreateHost::default()
    };

    let staging = create_macro_properties_staging(
        &stored_definition("amp.tsm", false),
        "",
        MacroStorageSource::EmbeddedContent {
            content: "payload",
            secondary: Some("extra"),
        },
        '|',
        &mut host,
    );

    assert!(staging.owns_working_circuit);
    assert!(staging.working_circuit.is_some());
    assert!(!staging.change_storage_enabled);
    assert!(!staging.embed_enabled);
    assert_eq!(
        host.loads,
        [("payload".to_owned(), Some("extra".to_owned()))]
    );
}

#[test]
fn create_leaves_every_other_storage_mode_without_a_circuit() {
    let mut host = CreateHost::default();

    let staging = create_macro_properties_staging(
        &stored_definition("amp.tsm", false),
        "",
        MacroStorageSource::Absent,
        '|',
        &mut host,
    );

    assert_eq!(staging.working_circuit, None);
    assert!(!staging.owns_working_circuit);
}

#[test]
fn destroy_releases_only_a_circuit_the_dialog_owns() {
    let mut borrowed = MacroPropertiesStaging {
        working_circuit: Some(MacroCircuit {
            terminals: Vec::new(),
        }),
        owns_working_circuit: false,
        ..MacroPropertiesStaging::default()
    };
    assert!(!destroy_macro_properties_staging(&mut borrowed));
    assert!(borrowed.working_circuit.is_some());

    let mut owned = MacroPropertiesStaging {
        working_circuit: Some(MacroCircuit {
            terminals: Vec::new(),
        }),
        owns_working_circuit: true,
        ..MacroPropertiesStaging::default()
    };
    assert!(destroy_macro_properties_staging(&mut owned));
    assert!(owned.working_circuit.is_none());
    assert!(!destroy_macro_properties_staging(&mut owned));

    let mut empty = MacroPropertiesStaging {
        owns_working_circuit: true,
        ..MacroPropertiesStaging::default()
    };
    assert!(!destroy_macro_properties_staging(&mut empty));
}
