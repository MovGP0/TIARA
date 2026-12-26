use super::*;

fn row(command: &str, value: &str) -> CommandRow {
    CommandRow {
        command: command.into(),
        value: value.into(),
    }
}

#[test]
fn editor_rows_and_netlist_cards_share_numeric_syntax_and_locate_bad_tokens() {
    use tiara_format_spice::source::scan;

    for (token, seconds) in [
        ("+1.25E+2uS", 0.000_125_f64),
        ("2MEG", 2_000_000.0),
        (".2m", 0.0002),
        ("2M", 0.002),
        ("1N2s", 0.000_000_012),
        ("2.5e-2K", 25.0),
        ("1mil", 0.000_025_4),
    ] {
        let value = format!("\t 0\t{token}   sKiPbP ; ignore 1e+");
        let rows = [row(".TrAn", &value)];
        let deck = format!("Test\r\n.tRaN {value}\r\n.end");
        let card = strict::parse(&scan(&deck).unwrap()).unwrap();
        let editor = parse_directives(&rows).unwrap().transient.unwrap();
        assert_eq!(editor, card.requests.transient.unwrap());
        assert_eq!(editor.final_time.to_bits(), seconds.to_bits(), "{token}");
        assert!(editor.startup_requested);
    }

    for token in ["1e+", "1eV", "1.2.3", "1k2m", "1e5k2", "1e308T", "2µs"] {
        let rows = [CommandRow::default(), row(".TrAn", &format!("0 {token}"))];
        let deck = format!("Test\r\n.tran 0\r\n+ {token}\r\n.end");
        let diagnostic = strict::parse(&scan(&deck).unwrap()).unwrap_err();
        let message = parse_directives(&rows).unwrap_err();
        assert_eq!(&deck[diagnostic.bytes], token);
        assert_eq!(message, format!("Row 2: {}", diagnostic.message));
        assert!(message.contains(token));
    }
}

#[test]
fn loading_an_empty_command_list_retains_one_editable_row() {
    assert_eq!(rows_from_commands(&[]), [CommandRow::default()]);
}

#[test]
fn row_loading_splits_only_the_first_literal_space_without_normalization() {
    assert_eq!(
        rows_from_commands(&[
            ".TRAN  1n 1u".into(),
            ".TEMP\t25".into(),
            " .ac dec 10 1 1k".into(),
            String::new()
        ]),
        [
            row(".TRAN", " 1n 1u"),
            row(".TEMP\t25", ""),
            row("", ".ac dec 10 1 1k"),
            CommandRow::default(),
        ]
    );
}

#[test]
fn complete_commands_keep_order_case_and_spacing_and_omit_incomplete_rows() {
    let rows = [
        row(".TRAN", " 1n 1u"),
        row(".TEMP", ""),
        row("", "25"),
        row(".custom", "value"),
        row(".op", ""),
    ];
    assert_eq!(complete_commands(&rows), [".TRAN  1n 1u", ".custom value"]);
    assert_eq!(rows[1].command, ".TEMP");
    assert_eq!(rows[3].value, "value");
}

#[test]
fn complete_row_contract_distinguishes_empty_cells_from_whitespace() {
    assert_eq!(
        complete_commands(&[row(".tran", " "), row("", ""), row(" ", "value")]),
        [".tran  ", "  value"]
    );
}

#[test]
fn selector_offers_unused_analysis_commands_and_the_current_original_spelling() {
    let rows = [row(".AC", "dec 10 1 1k"), row(".dc", "V1 0 5 1")];
    assert_eq!(
        available_analysis_commands(&rows, 0),
        [".noise", ".tran", ".AC"]
    );
    assert_eq!(
        available_analysis_commands(&rows, 1),
        [".noise", ".tran", ".dc"]
    );
    assert_eq!(available_analysis_commands(&rows, 99), [".noise", ".tran"]);
}

#[test]
fn selector_preserves_custom_commands_and_filters_used_names_even_in_incomplete_rows() {
    let rows = [row(".CUSTOM", "x"), row(".TrAn", ""), CommandRow::default()];
    assert_eq!(
        available_analysis_commands(&rows, 0),
        [".ac", ".dc", ".noise", ".CUSTOM"]
    );
    assert_eq!(
        available_analysis_commands(&rows, 2),
        [".ac", ".dc", ".noise"]
    );
}

fn reject_everything(_: &[String]) -> Result<(), String> {
    Err("The supplied parser refused the commands".into())
}

#[test]
fn incomplete_and_empty_rows_do_not_call_the_supplied_parser() {
    let parser = ParserAdapter::new(reject_everything);
    assert_eq!(parser.validate_rows(&[]), Ok(()));
    assert_eq!(
        parser.validate_rows(&[row(".tran", ""), row("", "25")]),
        Ok(())
    );
    assert_eq!(
        parser.validate_rows(&[row(".tran", "1n 1u")]),
        Err("The supplied parser refused the commands".into())
    );
}

fn one_complete_command(commands: &[String]) -> Result<(), String> {
    if commands == [".TRAN 1n 1u"] {
        Ok(())
    } else {
        Err("Unexpected parser input".into())
    }
}

#[test]
fn parser_input_contains_only_complete_rows_and_errors_are_forwarded() {
    let rows = [row(".TRAN", "1n 1u"), row(".TEMP", ""), row("", "ignored")];
    assert_eq!(
        ParserAdapter::new(one_complete_command).validate_rows(&rows),
        Ok(())
    );
    assert_eq!(rows[0], row(".TRAN", "1n 1u"));
    assert_eq!(
        ParserAdapter::new(one_complete_command).validate_rows(&[row(".dc", "V1 0 5 1")]),
        Err("Unexpected parser input".into())
    );
}

#[test]
fn default_name_check_does_not_claim_to_validate_spice_values_or_supported_commands() {
    assert_eq!(
        ParserAdapter::default().validate_rows(&[row(".unknown", "not a valid value")]),
        Ok(())
    );
    assert_eq!(
        validate_command_names(&[".tran invalid parameters".into(), "resistor 1 2 1k".into()]),
        Err("Invalid SPICE command: resistor 1 2 1k".into())
    );
    assert_eq!(
        validate_command_names(&[". 25".into()]),
        Err("Invalid SPICE command: . 25".into())
    );
}

#[test]
fn command_rows_round_trip_without_changing_names_or_values() {
    let rows = vec![row(".TrAn", " 1n 1u"), row(".noise", "V(out,ref) V1")];
    let restored: Vec<CommandRow> =
        serde_json::from_str(&serde_json::to_string(&rows).unwrap()).unwrap();
    assert_eq!(restored, rows);
}

#[test]
fn ac_directives_decode_modes_counts_and_frequency_units() -> Result<(), String> {
    use crate::spice_netlist::Sweep;

    let decade = ac::parse("dEc 24 2.5kHz 3MEGHz ; independent example")?;
    assert_eq!(decade.sweep, Sweep::Decade);
    assert_eq!(decade.points, 24);
    assert!((decade.start_hz - 2500.0).abs() < f64::EPSILON);
    assert!((decade.end_hz - 3_000_000.0).abs() < f64::EPSILON);

    let linear = ac::parse("LIN 7 12e1 24e1")?;
    assert_eq!(linear.sweep, Sweep::Linear);
    assert_eq!(linear.points, 7);
    assert_eq!(ac::parse("LIN 2147483647 1 4")?.points, 2_147_483_647);

    for (input, message) in [
        ("OCT 7 1 4", "OCT sweep"),
        ("LOG 7 1 4", "sweep type"),
        ("LIN 0 1 4", "point count"),
        ("LIN 2.5 1 4", "point count"),
        ("LIN 2147483648 1 4", "point count"),
        ("LIN 7 0 4", "0 < start frequency"),
        ("LIN 7 4 4", "0 < start frequency"),
        ("LIN 7 4 2", "0 < start frequency"),
        ("LIN 7 1 2e+", "end frequency"),
    ] {
        assert!(ac::parse(input).unwrap_err().contains(message), "{input}");
    }
    Ok(())
}

#[test]
fn dc_directives_decode_signed_values_and_preserve_both_source_names() -> Result<(), String> {
    let nested = dc::parse("LiN Vbias_A -250mV 750mV 125mV Lin I:Trim 2uA 500nA 500nA")?;
    assert_eq!(nested.main.target, dc::Target::Named("Vbias_A".into()));
    assert_eq!(
        nested.main.sampling,
        dc::Sampling::Linear {
            start: -0.25,
            end: 0.75,
            increment: 0.125,
        }
    );
    let secondary = nested.nested.ok_or("missing nested sweep")?;
    assert_eq!(secondary.target, dc::Target::Named("I:Trim".into()));
    let dc::Sampling::Linear {
        start,
        end,
        increment,
    } = secondary.sampling
    else {
        return Err("expected a linear nested sweep".into());
    };
    assert!((start - 2e-6).abs() < f64::EPSILON);
    assert!((end - 5e-7).abs() < f64::EPSILON);
    assert!((increment - 5e-7).abs() < f64::EPSILON);
    assert!(
        dc::parse("Vbias 2 0 -500m ; explicit descending step")?
            .nested
            .is_none()
    );

    for (input, message) in [
        ("LIN", "requires a source name"),
        ("LIN 0 1 1", "source name"),
        ("Vbias 1 1 500m", "start and end must differ"),
        ("Vbias 0 1 0", "increment must be nonzero"),
        ("Vbias 0 1 -500m", "sweep direction"),
        (
            "Vbias 0 1 .5 Itrim 1 3",
            "nested sweep is missing its increment",
        ),
        (
            "Vbias 0 1 .5 Itrim 1 3 1 Vextra 0 1 1",
            "after the nested sweep",
        ),
        ("OCT Vbias 1 10 5", "syntax for"),
    ] {
        assert!(dc::parse(input).unwrap_err().contains(message), "{input}");
    }
    Ok(())
}

#[test]
fn dc_decade_sweeps_take_integer_counts_and_positive_ordered_bounds() -> Result<(), String> {
    let decade = dc::parse("DEC VS1 0.1 10 5")?.main;
    assert_eq!(decade.target, dc::Target::Named("VS1".into()));
    assert_eq!(
        decade.sampling,
        dc::Sampling::Decade {
            start: 0.1,
            end: 10.0,
            points: 5
        }
    );
    let decorated = dc::parse("LIN Vbias 0 2 .5 DeC Itrim 1u 100u 7")?;
    let nested = decorated.nested.ok_or("missing nested sweep")?;
    assert_eq!(nested.target, dc::Target::Named("Itrim".into()));
    let dc::Sampling::Decade { start, end, points } = nested.sampling else {
        return Err("expected a logarithmic nested sweep".into());
    };
    assert!((start - 1e-6).abs() < f64::EPSILON);
    assert!((end - 100e-6).abs() < f64::EPSILON);
    assert_eq!(points, 7);

    for (input, message) in [
        ("DEC VS1 0.1 10 5.5", "main sweep point count"),
        ("DEC VS1 0.1 10 0", "main sweep point count"),
        ("DEC VS1 0.1 10", "missing its point count"),
        ("DEC VS1 0 10 5", "0 < start value < end value for DEC"),
        ("DEC VS1 10 0.1 5", "0 < start value < end value for DEC"),
        (
            "LIN Vbias 0 2 .5 DEC Itrim 1u 1u 7",
            "nested sweep requires 0 <",
        ),
    ] {
        assert!(dc::parse(input).unwrap_err().contains(message), "{input}");
    }
    Ok(())
}

#[test]
fn embedded_spice_scale_joins_the_native_digits_before_scaling() -> Result<(), String> {
    let native = dc::parse("DEC VS1 1k2 12001 5")?.main;
    assert_eq!(
        native.sampling,
        dc::Sampling::Decade {
            start: 12000.0,
            end: 12001.0,
            points: 5
        }
    );
    assert!(
        dc::parse("DEC VS1 1k2 12000 5")
            .unwrap_err()
            .contains("0 < start value < end value for DEC")
    );
    assert!((parse_number("-1K2V")? + 12000.0).abs() < f64::EPSILON);
    assert!((parse_number("1.2k3")? - 1230.0).abs() < 1e-12);
    for token in ["k12", "1k+2", "1k2k3", "1k2e+"] {
        assert!(parse_number(token).is_err(), "{token}");
    }
    Ok(())
}

#[test]
fn dc_primary_lists_preserve_values_and_require_consistent_direction() -> Result<(), String> {
    for (input, expected) in [
        ("VS1 LIST 0 1 4", vec![0.0, 1.0, 4.0]),
        ("VS1 LIST -250mV -250mV 750mV", vec![-0.25, -0.25, 0.75]),
        ("VS1 list 2 0 -4 ; descending", vec![2.0, 0.0, -4.0]),
        ("VS1 LIST 2", vec![2.0]),
    ] {
        let arguments = dc::parse(input)?;
        assert_eq!(arguments.main.target, dc::Target::Named("VS1".into()));
        assert_eq!(arguments.main.sampling, dc::Sampling::List(expected));
        assert!(arguments.nested.is_none());
    }

    for (input, message) in [
        ("LIST VS1 0 1 4", "requires LIST after the sweep target"),
        ("VS1 LIST", "requires at least one LIST value"),
        ("VS1 LIST 0 4 1", "list changes direction at value 3"),
        ("VS1 LIST 4 1 1", "list changes direction at value 3"),
        ("VS1 LIST 0 1 Iout 0 4 1", "list value 3"),
    ] {
        assert!(dc::parse(input).unwrap_err().contains(message), "{input}");
    }
    Ok(())
}

#[test]
fn dc_temperature_is_a_distinct_target_in_both_positions() -> Result<(), String> {
    let linear = dc::parse("LIN Temp -10 30 5")?.main;
    assert_eq!(linear.target, dc::Target::Temperature);
    assert_eq!(
        linear.sampling,
        dc::Sampling::Linear {
            start: -10.0,
            end: 30.0,
            increment: 5.0
        }
    );
    let parsed = dc::parse("VS1 0 4 1 TEMP LIST 10 20 30")?;
    assert_eq!(parsed.main.target, dc::Target::Named("VS1".into()));
    let nested = parsed.nested.ok_or("missing temperature sweep")?;
    assert_eq!(nested.target, dc::Target::Temperature);
    assert_eq!(nested.sampling, dc::Sampling::List(vec![10.0, 20.0, 30.0]));
    let unordered = dc::parse("VS1 0 4 1 TEMP LIST 30 10 20")?
        .nested
        .ok_or("missing nested list")?;
    assert_eq!(
        unordered.sampling,
        dc::Sampling::List(vec![30.0, 10.0, 20.0])
    );

    for (input, message) in [
        ("TEMP", "main sweep is missing its start value"),
        ("TEMP R1 10 30 5", "main sweep start value"),
        (
            "VS1 0 4 1 TEMP LIST",
            "nested sweep requires at least one LIST value",
        ),
        ("VS1 0 4 1 TEMP LIST 10 20e+", "nested sweep list value 2"),
    ] {
        assert!(dc::parse(input).unwrap_err().contains(message), "{input}");
    }
    Ok(())
}

#[test]
fn dc_parameter_targets_retain_names_and_model_type() -> Result<(), String> {
    let nested = dc::parse("VS1 0 4 1 PARAM Gain LIST 1 4 2")?
        .nested
        .ok_or("missing global parameter sweep")?;
    assert_eq!(nested.target, dc::Target::GlobalParameter("Gain".into()));
    assert_eq!(nested.sampling, dc::Sampling::List(vec![1.0, 4.0, 2.0]));

    let primary = dc::parse("RES LoadModel(R) 1 4 1")?.main;
    assert_eq!(
        primary.target,
        dc::Target::ModelParameter {
            model_type: "RES".into(),
            model: "LoadModel".into(),
            parameter: "R".into(),
        }
    );
    assert_eq!(
        primary.sampling,
        dc::Sampling::Linear {
            start: 1.0,
            end: 4.0,
            increment: 1.0
        }
    );

    let nested = dc::parse("VS1 0 4 1 DeC npn AmpModel ( Bf ) 1 10 5")?
        .nested
        .ok_or("missing model parameter sweep")?;
    assert_eq!(
        nested.target,
        dc::Target::ModelParameter {
            model_type: "npn".into(),
            model: "AmpModel".into(),
            parameter: "Bf".into(),
        }
    );
    assert_eq!(
        nested.sampling,
        dc::Sampling::Decade {
            start: 1.0,
            end: 10.0,
            points: 5
        }
    );

    for (input, message) in [
        ("PARAM", "missing its global parameter name"),
        ("PARAM (Gain) 1 4 1", "global parameter name"),
        ("RES (R) 1 4 1", "model name"),
        (
            "RES LoadModel R 1 4 1",
            "requires '(' before the model parameter",
        ),
        ("RES LoadModel() 1 4 1", "model parameter name"),
        (
            "RES LoadModel(R 1 4 1",
            "requires ')' after the model parameter",
        ),
        (
            "VS1 0 4 1 NPN AmpModel(BF,IS) 1 4 1",
            "nested sweep model parameter name",
        ),
    ] {
        assert!(dc::parse(input).unwrap_err().contains(message), "{input}");
    }
    Ok(())
}

#[test]
fn noise_directives_preserve_the_output_and_reference_order() -> Result<(), String> {
    let single = noise::parse("V(Output) Iexcite")?;
    assert_eq!(single.node, "Output");
    assert_eq!(single.reference, None);
    assert_eq!(single.source, "Iexcite");

    let differential = noise::parse("v ( Return , Output ) Vdrive_1 ; two nodes")?;
    assert_eq!(differential.node, "Return");
    assert_eq!(differential.reference.as_deref(), Some("Output"));
    assert_eq!(differential.source, "Vdrive_1");
    assert_eq!(
        noise::parse("V(Output,0) Vin")?.reference.as_deref(),
        Some("0")
    );

    for (input, message) in [
        ("I(Output) Vdrive", "must use V("),
        ("V(Output Vdrive", "missing ')'"),
        ("V(,Output) Vdrive", "output node"),
        ("V(Output,) Vdrive", "reference node"),
        ("V(Output,0,REF) Vdrive", "reference node"),
        ("V(Output)", "requires an excitation source"),
        ("V(Output) 0", "excitation source"),
        ("V(Output) Vdrive DEC 10 10 10k", "unexpected argument"),
    ] {
        assert!(
            noise::parse(input).unwrap_err().contains(message),
            "{input}"
        );
    }
    Ok(())
}

#[test]
fn ambiguous_exponents_and_scales_never_reach_a_typed_directive() {
    for token in [
        "1e3k2", "1kk", "1MEGk", "2E-3M4", "1k2k", "1p5meg", "1MIL2uV", "1eV", "1Eu", "1k2E",
        "1m2k3", "1k2e+", "1k2e3n",
    ] {
        assert!(parse_number(token).is_err(), "{token}");
        assert!(dc::parse(&format!("V1 LIST {token}")).is_err(), "{token}");
        assert!(transient::parse(&format!("0 {token}")).is_err(), "{token}");
        assert!(ac::parse(&format!("LIN 3 1n {token}")).is_err(), "{token}");
    }
    for (token, want) in [
        ("1K2V", 12. * 1e3),
        ("1.2k3", 1.23 * 1e3),
        ("1e3mV", 1e3 * 1e-3),
        ("-2.5e-2KOhm", -2.5e-2 * 1e3),
        ("1Meg2Hz", 12. * 1e6),
        ("2.0E-3uF", 2e-3 * 1e-6),
    ] {
        assert!(
            (parse_number(token).unwrap() - want).abs() <= want.abs() * 1e-14,
            "{token}"
        );
    }
}

#[test]
fn bare_r_is_a_resistor_unless_it_introduces_a_model_selector() -> Result<(), String> {
    for input in ["R 1k 3k 1k", "LIN r 2 1 -1", "DEC R 1 10 5", "r LIST 10 20"] {
        let sweep = dc::parse(input)?.main;
        assert!(matches!(sweep.target, dc::Target::Named(n) if n.eq_ignore_ascii_case("R")));
    }
    assert_eq!(
        dc::parse("RES 1k 3k 1k")?.main.target,
        dc::Target::Named("RES".into())
    );
    assert_eq!(
        dc::parse("res LIST 1k 2k")?.main.target,
        dc::Target::Named("res".into())
    );
    let nested = dc::parse("V1 0 1 1 R LIST 1k 2k")?
        .nested
        .ok_or("missing nested R")?;
    assert_eq!(nested.target, dc::Target::Named("R".into()));
    for input in [
        "R sheet(RSH) 10 30 10",
        "r LIST ( RSH ) 10 30 10",
        "RES sheet(RSH) 10 30 10",
    ] {
        let sweep = dc::parse(input)?.main;
        assert!(
            matches!(sweep.target, dc::Target::ModelParameter { parameter, .. } if parameter == "RSH")
        );
    }
    assert!(
        dc::parse("R sheet RSH 1 3 1")
            .unwrap_err()
            .contains("requires '('")
    );
    assert!(dc::parse("R LIST").unwrap_err().contains("LIST value"));
    Ok(())
}

#[test]
fn scaled_decimals_agree_across_directives_expressions_and_plain_values() {
    for input in ["100n", "100nF", "1e2n", "0.1u", "100000p", "1E-7", "1e-10k"] {
        assert_eq!(
            parse_number(input).unwrap().to_bits(),
            1e-7_f64.to_bits(),
            "{input}"
        );
        assert_eq!(
            crate::expression::evaluate(input).unwrap().to_bits(),
            1e-7_f64.to_bits(),
            "{input}"
        );
    }
    assert_eq!(parse_number("10n0").unwrap().to_bits(), 1e-7_f64.to_bits());
    assert_eq!(
        parse_number("1e310m").unwrap().to_bits(),
        1e307_f64.to_bits()
    );
    assert_eq!(
        parse_number("1e-325T").unwrap().to_bits(),
        1e-313_f64.to_bits()
    );
    assert_eq!(
        parse_number("1mil").unwrap().to_bits(),
        25.4e-6_f64.to_bits()
    );
    assert!(parse_number("1e306k").is_err());
}
