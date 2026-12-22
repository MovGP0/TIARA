use super::*;
use tiara_core::controlled_source_editor::SymbolExpressionCompiler;
fn component(type_code: u16) -> SharedComponent {
    Rc::new(RefCell::new(SourceComponent {
        type_code,
        ..SourceComponent::default()
    }))
}
fn context() -> ExpressionContext {
    ExpressionContext {
        symbols: BTreeSet::from(["N1".to_owned()]),
        functions: BTreeSet::new(),
    }
}

#[test]
fn iced_source_definition_messages_route_through_update() {
    let mut window = Window::new(component(0), IoTopology::default());

    let _ = window.update(Message::ModeSelected(SourceMode::Polynomial));
    let _ = window.update(Message::GainChanged("2.5".to_owned()));
    let _ = window.update(Message::LinearControllerSelected("N1".to_owned()));
    let _ = window.update(Message::PolynomialControllerToggled(0, true));
    let _ = window.update(Message::AddPolynomial);
    let _ = window.update(Message::RemovePolynomial);
    let _ = window.update(Message::ClearPolynomial);

    assert_eq!(window.mode, SourceMode::Polynomial);
    assert_eq!(window.gain_text, "2.5");
    assert_eq!(window.linear_controller.as_deref(), Some("N1"));
    assert!(window.polynomial.coefficients().is_empty());
}

#[test]
fn iced_expression_and_table_messages_route_through_update() {
    let mut window = Window::new(component(0), IoTopology::default());

    let _ = window.update(Message::ValueExpressionChanged("1+".to_owned()));
    let _ = window.update(Message::ValueVariableSelected("V(N1)".to_owned()));
    let _ = window.update(Message::TableExpressionChanged("2+".to_owned()));
    let _ = window.update(Message::TableVariableSelected("I(V1)".to_owned()));
    let _ = window.update(Message::AddTablePair);
    let _ = window.update(Message::RemoveTablePair);
    let _ = window.update(Message::ClearTable);

    assert_eq!(window.value_expression, "1+V(N1)");
    assert_eq!(window.table_expression, "2+I(V1)");
    assert!(window.table.values().is_empty());
}

#[test]
fn iced_table_file_messages_cover_success_error_cancel_and_invalid_grid() {
    let mut window = Window::new(component(0), IoTopology::default());

    let _ = window.update(Message::LoadTablePressed);
    let _ = window.update(Message::TableLoaded(Ok(None)));
    let _ = window.update(Message::TableLoaded(Ok(Some("1,2\n3,4".to_owned()))));
    assert_eq!(window.table.values(), [1.0, 2.0, 3.0, 4.0]);

    let _ = window.update(Message::TableLoaded(Ok(Some("invalid".to_owned()))));
    assert!(window.last_error.is_some());
    let _ = window.update(Message::TableLoaded(Err("load failed".to_owned())));
    assert_eq!(window.last_error.as_deref(), Some("load failed"));

    window.table_grid_status = GridCommitStatus::Invalid;
    let _ = window.update(Message::SaveTablePressed);
    window.table_grid_status = GridCommitStatus::Valid;
    let _ = window.update(Message::SaveTablePressed);
    let _ = window.update(Message::TableSaved(Ok(Some(PathBuf::from("table.csv")))));
    let _ = window.update(Message::TableSaved(Err("save failed".to_owned())));
    assert_eq!(window.last_error.as_deref(), Some("save failed"));
}

#[test]
fn iced_topology_and_command_messages_route_through_update() {
    let mut window = Window::new(component(0), IoTopology::default());
    let shape = MacroShape {
        display_name: "Shape".to_owned(),
        ..MacroShape::default()
    };

    let _ = window.update(Message::VoltageCountChanged("2".to_owned()));
    let _ = window.update(Message::CurrentCountChanged("1".to_owned()));
    let _ = window.update(Message::OutputSelected(OutputKind::Current));
    let _ = window.update(Message::DifferentialOutputChanged(true));
    let _ = window.update(Message::DifferentialInputChanged(true));
    let _ = window.update(Message::ShapeSelected(shape));
    let _ = window.update(Message::AcceptPressed);
    let _ = window.update(Message::CancelPressed);

    assert_eq!(window.topology.voltage_count, 2);
    assert_eq!(window.topology.current_count, 1);
    assert_eq!(window.topology.output_kind, OutputKind::Current);
    assert!(window.topology.differential_output);
    assert!(window.topology.differential_voltage_input);
    assert_eq!(window.shape_name, "Shape");
}

#[test]
fn every_source_mode_builds_its_content_and_commit_errors_are_displayable() {
    let mut window = Window::new(component(0), IoTopology::default());

    for mode in [
        SourceMode::Linear,
        SourceMode::Polynomial,
        SourceMode::Value,
        SourceMode::Table,
    ] {
        window.mode = mode;
        let _ = window.view();
    }

    window.mode = SourceMode::Linear;
    window.gain_text = "not a number".to_owned();
    let error = window
        .commit(&SymbolExpressionCompiler, &context())
        .expect_err("invalid gain");
    assert_eq!(error.to_string(), "gain is not a number");
}

#[test]
fn topology_refresh_uses_differential_names() {
    let mut w = Window::new(component(0), IoTopology::default());
    w.select_differential_input(true);
    assert_eq!(w.expression_variables(), ["V(N12)"]);
    assert_eq!(w.controller_choices(), ["N12"]);
}
#[test]
fn controller_selection_relabels_and_zero_selection_clears() {
    let mut w = Window::new(component(0), IoTopology::default());
    w.set_polynomial_controller(0, true);
    w.polynomial.add_coefficient();
    w.polynomial.add_coefficient();
    assert_eq!(w.polynomial.labels(), ["Constant", "N1"]);
    w.set_polynomial_controller(0, false);
    assert!(w.polynomial.coefficients().is_empty());
}
#[test]
fn expression_check_is_noncommitting() {
    let c = component(0);
    let mut w = Window::new(Rc::clone(&c), IoTopology::default());
    w.value_expression = "N1\n+TIME".to_owned();
    assert!(
        w.check_value_expression(&SymbolExpressionCompiler, &context())
            .expect("valid")
            .is_some()
    );
    assert_eq!(c.borrow().definition, ControlledSourceDefinition::default());
}
#[test]
fn table_failure_keeps_expression_partial_commit() {
    let c = component(0);
    let mut w = Window::new(Rc::clone(&c), IoTopology::default());
    w.mode = SourceMode::Table;
    w.table_expression = "N1".to_owned();
    w.table.add_pair();
    w.table_grid_status = GridCommitStatus::Invalid;
    assert_eq!(
        w.commit(&SymbolExpressionCompiler, &context())
            .expect("compile"),
        CommitOutcome::ValidationVeto
    );
    assert_eq!(c.borrow().definition.mode, SourceMode::Linear);
    assert_eq!(c.borrow().definition.expression.text, "N1");
    assert!(c.borrow().definition.table.values.is_empty());
}
#[test]
fn special_io_runs_after_validation_veto() {
    let c = component(0xA1);
    let mut w = Window::new(Rc::clone(&c), IoTopology::default());
    w.mode = SourceMode::Polynomial;
    w.poly_grid_status = GridCommitStatus::Invalid;
    assert_eq!(
        w.commit(&SymbolExpressionCompiler, &context())
            .expect("symbol"),
        CommitOutcome::ValidationVeto
    );
    assert_eq!(c.borrow().symbol.terminal_count, 2);
}
#[test]
fn load_and_shape_filter_use_core_rules() {
    let mut w = Window::new(component(0), IoTopology::default());
    w.load_table_source("1,2\n3,4").expect("table");
    assert_eq!(w.table().values(), [1.0, 2.0, 3.0, 4.0]);
    let shapes = vec![
        MacroShape {
            display_name: "Good".to_owned(),
            library: "L".to_owned(),
            pins: vec!["N1".to_owned(), "O(V)".to_owned()],
        },
        MacroShape::default(),
    ];
    assert_eq!(w.compatible_shapes(&shapes).len(), 1);
}

#[test]
fn controller_catalog_filters_choices_and_keeps_expression_names() {
    let mut w = Window::new(component(0), IoTopology::default());
    w.set_controller_candidates(vec![
        ControllerCandidate {
            expression_name: "V(P)".to_owned(),
            controller_name: "P".to_owned(),
            type_code: 0x05,
        },
        ControllerCandidate {
            expression_name: "I(S)".to_owned(),
            controller_name: "S".to_owned(),
            type_code: 0x0E,
        },
    ]);
    assert_eq!(w.expression_variables(), ["V(N1)", "V(P)", "I(S)"]);
    assert_eq!(w.controller_choices(), ["N1", "P"]);
}

#[test]
fn variable_selection_inserts_at_the_remembered_offsets() {
    let mut w = Window::new(component(0), IoTopology::default());
    w.value_expression = "1+2".to_owned();
    w.remember_value_insertion_offset(2);
    w.insert_value_variable("N1");
    assert_eq!(w.value_expression, "1+N12");

    w.table_expression = "α+2".to_owned();
    w.remember_table_insertion_offset(1);
    w.insert_table_variable("N1");
    assert_eq!(w.table_expression, "N1α+2");
}

#[test]
fn idle_availability_follows_active_mode_state() {
    let mut w = Window::new(component(0), IoTopology::default());
    assert!(!w.control_availability().accept.is_enabled());
    w.linear_controller = Some("N1".to_owned());
    assert!(w.control_availability().accept.is_enabled());

    w.mode = SourceMode::Table;
    w.table_expression = "N1".to_owned();
    assert!(!w.control_availability().accept.is_enabled());
    w.table.add_pair();
    let availability = w.control_availability();
    assert!(availability.accept.is_enabled());
    assert!(availability.remove_table.is_enabled());
    assert!(availability.save_table.is_enabled());
}
