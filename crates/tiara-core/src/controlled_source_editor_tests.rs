use super::*;

#[test]
fn expression_compiler_handles_empty_symbols_builtins_and_positions() {
    let context = ExpressionContext {
        symbols: BTreeSet::from(["V1".to_owned()]),
        functions: BTreeSet::from(["SIN".to_owned()]),
    };
    assert_eq!(compile_controlled_source_expression("", &context), Ok(None));
    let compiled = compile_controlled_source_expression("SIN(V1) + TIME", &context)
        .expect("valid expression")
        .expect("nonempty expression");
    assert_eq!(compiled.normalized_text, "SIN(V1)+TIME");
    assert_eq!(compiled.references, ["SIN", "V1"]);
    assert_eq!(
        compile_controlled_source_expression("V2", &context)
            .expect_err("unknown name")
            .position,
        0
    );
}

#[test]
fn polynomial_labels_follow_total_degree_order() {
    let variables = vec!["A".to_owned(), "B".to_owned()];
    let labels = (1..=6)
        .map(|term| polynomial_term_label(term, &variables))
        .collect::<Vec<_>>();
    assert_eq!(labels, ["Constant", "A", "B", "A^2", "A*B", "B^2"]);
}

#[test]
fn polynomial_and_table_stages_keep_reusable_trailing_values() {
    let mut polynomial = PolynomialStage::new(vec![2.0], vec!["A".to_owned()]);
    polynomial.remove_last_coefficient();
    polynomial.add_coefficient();
    assert_eq!(polynomial.coefficients(), [2.0]);

    let mut table = TableStage::new(vec![1.0, 4.0]);
    table.remove_last_pair();
    table.add_pair();
    assert_eq!(table.values(), [1.0, 1.0]);
    table.clear();
    assert!(table.values().is_empty());
}

#[test]
fn table_load_keeps_input_when_output_conversion_fails() {
    let mut table = TableStage::new(vec![9.0, 9.0]);
    let error = load_table_text(&mut table, "1k,2m\n3,bad").expect_err("second output must fail");
    assert_eq!(error.line, 2);
    assert_eq!(error.field, 2);
    assert_eq!(table.values(), [1000.0, 0.002, 3.0]);
    assert_eq!(save_table_text(&table), "1.000000e3,2.000000e-3\n");
}

#[test]
fn shape_filter_and_rebuild_use_topology_pin_contract() {
    let topology = IoTopology {
        voltage_count: 1,
        current_count: 1,
        output_kind: OutputKind::Current,
        differential_output: true,
        differential_voltage_input: false,
    };
    let shape = MacroShape {
        display_name: "Source".to_owned(),
        library: "BuiltIn".to_owned(),
        pins: vec![
            "N1".to_owned(),
            "V1".to_owned(),
            "V1-".to_owned(),
            "O(I)".to_owned(),
            "O-(I)".to_owned(),
        ],
    };
    assert!(shape_is_compatible(&shape, topology));
    let mut component = SourceComponent::default();
    rebuild_special_component_symbol(&mut component, topology, "Source", Some(&shape))
        .expect("selected shape");
    assert_eq!(component.symbol.terminal_count, 5);
    assert_eq!(component.symbol.library, "BuiltIn");
}

#[test]
fn controller_candidates_follow_recovered_type_families() {
    let primary = ControllerCandidate {
        expression_name: "V(P)".to_owned(),
        controller_name: "P".to_owned(),
        type_code: 0x05,
    };
    let secondary = ControllerCandidate {
        expression_name: "I(S)".to_owned(),
        controller_name: "S".to_owned(),
        type_code: 0x0E,
    };
    let unsupported = ControllerCandidate {
        expression_name: "X".to_owned(),
        controller_name: "X".to_owned(),
        type_code: 0xFF,
    };
    let mut expressions = Vec::new();
    let mut controllers = Vec::new();

    for candidate in [&primary, &secondary, &unsupported] {
        append_controller_candidate(
            &mut expressions,
            &mut controllers,
            candidate,
            ControllerFamily::Primary,
        );
    }

    assert_eq!(expressions, ["V(P)", "I(S)"]);
    assert_eq!(controllers, ["P"]);
    assert!(is_controller_type(0x22));
    assert!(!is_controller_type(0xFF));
}
