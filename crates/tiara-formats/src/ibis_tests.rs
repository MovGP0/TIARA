use super::*;

mod tests {
    use super::*;

    #[test]
    fn a_two_word_keyword_accepts_either_separator() {
        for keyword in ["MODEL SELECTOR", "MODEL_SELECTOR"] {
            assert!(keyword_matches_pair(
                keyword,
                "MODEL",
                "SELECTOR",
                KEYWORD_SEPARATORS
            ));
        }

        for keyword in ["MODELSELECTOR", "MODEL-SELECTOR", "MODEL SELECT", "MODEL"] {
            assert!(!keyword_matches_pair(
                keyword,
                "MODEL",
                "SELECTOR",
                KEYWORD_SEPARATORS
            ));
        }
    }

    #[test]
    fn a_two_word_keyword_does_not_match_a_longer_one() {
        assert!(!keyword_matches_pair(
            "MODEL SELECTOR EXTRA",
            "MODEL",
            "SELECTOR",
            KEYWORD_SEPARATORS
        ));
    }

    #[test]
    fn the_four_tables_keep_their_recovered_indices() {
        assert_eq!(IvTable::PowerClamp.index(), 0);
        assert_eq!(IvTable::GroundClamp.index(), 1);
        assert_eq!(IvTable::Pullup.index(), 2);
        assert_eq!(IvTable::Pulldown.index(), 3);

        for table in IvTable::ALL {
            assert_eq!(IvTable::from_index(table.index()), Some(table));
        }
        assert_eq!(IvTable::from_index(4), None);
    }

    #[test]
    fn the_clamp_keywords_take_either_separator_and_the_drivers_are_one_word() {
        assert_eq!(
            iv_table_for_keyword("POWER CLAMP"),
            Some(IvTable::PowerClamp)
        );
        assert_eq!(
            iv_table_for_keyword("POWER_Clamp"),
            Some(IvTable::PowerClamp)
        );
        assert_eq!(
            iv_table_for_keyword("GND Clamp"),
            Some(IvTable::GroundClamp)
        );
        assert_eq!(iv_table_for_keyword("Pullup"), Some(IvTable::Pullup));
        assert_eq!(iv_table_for_keyword("PULLDOWN"), Some(IvTable::Pulldown));
    }

    #[test]
    fn the_table_keywords_ignore_the_files_own_casing() {
        assert_eq!(iv_table_for_keyword("pullup"), Some(IvTable::Pullup));
        assert_eq!(
            iv_table_for_keyword("power clamp"),
            Some(IvTable::PowerClamp)
        );
    }

    #[test]
    fn anything_else_is_not_a_table() {
        for keyword in ["MODEL", "RAMP", "PULL", "CLAMP", ""] {
            assert_eq!(iv_table_for_keyword(keyword), None);
        }
    }

    #[test]
    fn the_section_keywords_are_recognised() {
        assert_eq!(Keyword::classify("COMPONENT"), Some(Keyword::Component));
        assert_eq!(
            Keyword::classify("MANUFACTURER"),
            Some(Keyword::Manufacturer)
        );
        assert_eq!(Keyword::classify("PACKAGE"), Some(Keyword::Package));
        assert_eq!(Keyword::classify("PIN"), Some(Keyword::Pin));
        assert_eq!(Keyword::classify("MODEL"), Some(Keyword::Model));
        assert_eq!(Keyword::classify("RAMP"), Some(Keyword::Ramp));
        assert_eq!(
            Keyword::classify("COMMENT CHAR"),
            Some(Keyword::CommentChar)
        );
        assert_eq!(
            Keyword::classify("VOLTAGE_RANGE"),
            Some(Keyword::VoltageRange)
        );
        assert_eq!(
            Keyword::classify("MODEL SELECTOR"),
            Some(Keyword::ModelSelector)
        );
        assert_eq!(
            Keyword::classify("GND CLAMP"),
            Some(Keyword::Table(IvTable::GroundClamp))
        );
        assert_eq!(Keyword::classify("NOT A KEYWORD"), None);
    }

    #[test]
    fn the_one_word_model_keyword_is_not_the_two_word_one() {
        assert_eq!(Keyword::classify("MODEL"), Some(Keyword::Model));
        assert_eq!(
            Keyword::classify("MODEL_SELECTOR"),
            Some(Keyword::ModelSelector)
        );
    }

    #[test]
    fn the_sections_that_describe_a_component_are_the_ones_that_need_one() {
        for keyword in [
            Keyword::Manufacturer,
            Keyword::Package,
            Keyword::Pin,
            Keyword::Model,
            Keyword::ModelSelector,
            Keyword::VoltageRange,
        ] {
            assert!(keyword.needs_component());
        }

        // The keyword that declares one cannot require one, and the keyword
        // that changes how the file is read describes nothing in it.
        assert!(!Keyword::Component.needs_component());
        assert!(!Keyword::CommentChar.needs_component());
        assert!(!Keyword::Ramp.needs_component());
        assert!(!Keyword::Table(IvTable::Pullup).needs_component());
    }

    #[test]
    fn the_comment_character_is_whatever_precedes_the_suffix() {
        assert_eq!(comment_char("|_char", COMMENT_CHAR_SUFFIX), Some('|'));
        assert_eq!(comment_char("#_char", COMMENT_CHAR_SUFFIX), Some('#'));
    }

    #[test]
    fn an_argument_without_the_suffix_is_taken_whole() {
        assert_eq!(comment_char("|", COMMENT_CHAR_SUFFIX), Some('|'));
        assert_eq!(comment_char("", COMMENT_CHAR_SUFFIX), None);
        assert_eq!(comment_char("_char", COMMENT_CHAR_SUFFIX), None);
    }

    #[test]
    fn the_ramp_sub_keywords_name_their_edges() {
        assert_eq!(RampEdge::from_keyword("dV/dt_r"), Some(RampEdge::Rising));
        assert_eq!(RampEdge::from_keyword("dV/dt_f"), Some(RampEdge::Falling));
        assert_eq!(RampEdge::from_keyword("dV/dt"), None);
    }

    #[test]
    fn a_component_can_be_found_by_the_name_it_was_added_under() {
        let mut library = Library::default();
        library.add_component("74LVC244");
        library.add_component("74LVC245");

        assert_eq!(
            library.find_component("74LVC245").map(|c| c.name.as_str()),
            Some("74LVC245")
        );
        assert!(library.find_component("74LVC240").is_none());
    }

    #[test]
    fn finding_a_component_is_case_sensitive() {
        let mut library = Library::default();
        library.add_component("74LVC244");

        assert!(library.find_component("74lvc244").is_none());
    }

    #[test]
    fn a_duplicate_component_is_kept_and_the_first_is_found() {
        let mut library = Library::default();
        let first = library.add_component("PART");
        let second = library.add_component("PART");

        assert_ne!(first, second);
        assert_eq!(library.components.len(), 2);
        assert_eq!(
            library.find_component("PART").map(std::ptr::from_ref),
            Some(std::ptr::from_ref(&library.components[0]))
        );
    }

    #[test]
    fn an_empty_library_finds_nothing() {
        assert!(Library::default().find_component("PART").is_none());
    }

    #[test]
    fn a_model_keeps_each_table_apart() {
        let mut model = Model::new("BUF");
        model.push_point(
            IvTable::Pullup,
            IvPoint {
                voltage: 1.8,
                current: TypMinMax::new(0.02, 0.015, 0.025),
            },
        );

        assert_eq!(model.table(IvTable::Pullup).len(), 1);
        assert!(model.table(IvTable::Pulldown).is_empty());
        assert!(model.table(IvTable::PowerClamp).is_empty());
        assert!(model.table(IvTable::GroundClamp).is_empty());
    }

    #[test]
    fn the_two_ramps_are_kept_apart() {
        let mut model = Model::new("BUF");
        model.push_ramp(RampEdge::Rising, RampPoint::default());

        assert_eq!(model.rising_ramp.len(), 1);
        assert!(model.falling_ramp.is_empty());
    }

    #[test]
    fn the_recovered_failures_report_the_recovered_text() {
        assert_eq!(
            parse_error(IbisError::FileNotFound("part.ibs".to_owned())).to_string(),
            "File not found: part.ibs"
        );
        assert_eq!(
            parse_error(IbisError::MissingComponent).to_string(),
            "Missing component"
        );
        assert_eq!(parse_error(IbisError::UnknownTable).to_string(), "GetClamp");
    }
}

mod reader_tests {
    use super::*;

    /// A tokenizer over an in-memory file, standing in for the application's
    /// shared text parser that the recovered reader borrows.
    #[derive(Debug, Default)]
    struct Text {
        lines: Vec<String>,
        tokens: Vec<String>,
        cursor: usize,
        missing: bool,
        ignored: Vec<String>,
    }

    impl Text {
        fn new(body: &str) -> Self {
            Self {
                lines: body.lines().map(str::to_owned).collect(),
                ..Self::default()
            }
        }

        fn next(&mut self) -> String {
            let token = self.tokens.get(self.cursor).cloned().unwrap_or_default();
            self.cursor += 1;
            token
        }

        fn next_number(&mut self) -> f64 {
            self.next().parse().unwrap_or_default()
        }
    }

    impl IbisSource for Text {
        fn exists(&mut self, _path: &str) -> bool {
            !self.missing
        }

        fn open(&mut self, _path: &str) -> usize {
            self.lines.len()
        }

        fn begin_line(&mut self, index: usize) {
            self.tokens = self.lines[index]
                .split_whitespace()
                .map(str::to_owned)
                .collect();
            self.cursor = 0;
        }

        fn first_char(&mut self) -> Option<char> {
            self.tokens.first().and_then(|token| token.chars().next())
        }

        fn read_keyword(&mut self) -> String {
            let mut keyword = String::new();
            loop {
                let token = self.next();
                if token.is_empty() {
                    break;
                }
                let closed = token.ends_with(']');
                let trimmed = token.trim_start_matches('[').trim_end_matches(']');
                if !keyword.is_empty() {
                    keyword.push(' ');
                }
                keyword.push_str(trimmed);
                if closed {
                    break;
                }
            }
            keyword
        }

        fn read_word(&mut self) -> String {
            self.next()
        }

        fn read_text(&mut self) -> String {
            self.next()
        }

        fn read_number(&mut self) -> f64 {
            self.next_number()
        }

        fn read_triple(&mut self) -> TypMinMax {
            TypMinMax::new(self.next_number(), self.next_number(), self.next_number())
        }

        fn read_ramp_point(&mut self) -> RampPoint {
            RampPoint {
                voltage: self.read_triple(),
                time: self.read_triple(),
            }
        }

        fn at_end_of_line(&mut self) -> bool {
            self.cursor >= self.tokens.len()
        }

        fn ignores_keyword(&mut self, keyword: &str) -> bool {
            self.ignored.iter().any(|ignored| ignored == keyword)
        }
    }

    const PART: &str = "\
[Component] 74LVC244
[Manufacturer] Example
[Package]
R_pkg 0.1 0.08 0.12
L_pkg 3e-9 2e-9 4e-9
[Pin]
1 A1 IN_MODEL
2 A2 OUT_MODEL 0.1 0.08 0.12
[Model] OUT_MODEL
Model_type Output
Polarity Non-Inverting
C_comp 5e-12 4e-12 6e-12
[Voltage Range] 3.3 3.0 3.6
[Pullup]
-1.0 -0.02 -0.018 -0.022
0.0 0.0 0.0 0.0
[GND Clamp]
-1.0 -0.05 -0.04 -0.06
[Ramp]
dV/dt_r 1.65 1.5 1.8 1e-9 0.8e-9 1.2e-9
dV/dt_f 1.65 1.5 1.8 1e-9 0.8e-9 1.2e-9
";

    #[test]
    fn a_missing_file_reports_its_path_and_builds_nothing() {
        let mut source = Text {
            missing: true,
            ..Text::new("")
        };

        assert_eq!(
            read_library(&mut source, "nowhere.ibs"),
            Err(IbisError::FileNotFound("nowhere.ibs".to_owned()))
        );
    }

    #[test]
    fn a_whole_part_reads_into_one_component_and_one_model() {
        let mut source = Text::new(PART);
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        assert_eq!(library.components.len(), 1);
        assert_eq!(library.models.len(), 1);
        assert_eq!(library.components[0].name, "74LVC244");
    }

    #[test]
    fn the_package_parasitics_land_under_the_component() {
        let mut source = Text::new(PART);
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        let package = library.components[0]
            .package
            .as_ref()
            .expect("the package was declared");
        assert_eq!(package.parasitics.len(), 2);
        assert_eq!(package.parasitics[0].name, "R_pkg");
        assert_eq!(
            package.parasitics[0].value,
            PackageValues {
                typical: 0.1,
                minimum: Some(0.08),
                maximum: Some(0.12)
            }
        );
    }

    #[test]
    fn the_short_and_long_pin_forms_both_read() {
        let mut source = Text::new(PART);
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        let pins = &library.components[0].pins;
        assert_eq!(pins.len(), 2);
        assert_eq!(pins[0].name, "1");
        assert_eq!(pins[0].signal, "A1");
        assert_eq!(pins[0].model, "IN_MODEL");
        assert_eq!(pins[0].parasitics, PinParasitics::default());
        assert_eq!(
            pins[1].parasitics,
            PinParasitics {
                resistance: Some(0.1),
                inductance: Some(0.08),
                capacitance: Some(0.12)
            }
        );
    }

    #[test]
    fn the_model_properties_read_into_the_current_model() {
        let mut source = Text::new(PART);
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        let model = &library.models[0];
        assert_eq!(model.name, "OUT_MODEL");
        assert_eq!(model.model_type, "Output");
        assert_eq!(model.polarity, "Non-Inverting");
        assert_eq!(
            model.die_capacitance,
            Some(TypMinMax::new(5e-12, 4e-12, 6e-12))
        );
        assert_eq!(model.voltage_range, Some(TypMinMax::new(3.3, 3.0, 3.6)));
    }

    #[test]
    fn each_table_keeps_the_points_that_followed_its_own_keyword() {
        let mut source = Text::new(PART);
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        let model = &library.models[0];
        assert_eq!(model.table(IvTable::Pullup).len(), 2);
        assert_eq!(model.table(IvTable::GroundClamp).len(), 1);
        assert!(model.table(IvTable::Pulldown).is_empty());
        assert!(model.table(IvTable::PowerClamp).is_empty());

        assert!((model.table(IvTable::Pullup)[0].voltage + 1.0).abs() <= f64::EPSILON);
        assert_eq!(
            model.table(IvTable::Pullup)[0].current,
            TypMinMax::new(-0.02, -0.018, -0.022)
        );
    }

    #[test]
    fn the_two_ramp_edges_read_separately() {
        let mut source = Text::new(PART);
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        let model = &library.models[0];
        assert_eq!(model.rising_ramp.len(), 1);
        assert_eq!(model.falling_ramp.len(), 1);
        assert_eq!(model.rising_ramp[0].voltage, TypMinMax::new(1.65, 1.5, 1.8));
    }

    #[test]
    fn a_component_section_before_any_component_abandons_the_file() {
        let mut source = Text::new("[Model] ORPHAN\n");

        assert_eq!(
            read_library(&mut source, "part.ibs"),
            Err(IbisError::MissingComponent)
        );
    }

    #[test]
    fn a_comment_char_line_needs_no_component() {
        let mut source = Text::new("[Comment Char] #_char\n[Component] PART\n");
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        assert_eq!(library.components.len(), 1);
    }

    #[test]
    fn the_file_can_change_the_character_that_hides_a_line() {
        let mut source = Text::new(
            "[Comment Char] #_char\n\
             # [Component] HIDDEN\n\
             | [Component] NOT_HIDDEN_ANY_MORE\n",
        );
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        // The default character stops hiding anything once the file has
        // renamed it, so the second line is read as an ordinary one.
        assert_eq!(library.components.len(), 0);
    }

    #[test]
    fn the_default_comment_character_hides_a_line_before_any_is_set() {
        let mut source = Text::new("| [Component] HIDDEN\n[Component] REAL\n");
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        assert_eq!(library.components.len(), 1);
        assert_eq!(library.components[0].name, "REAL");
    }

    #[test]
    fn an_ignored_keyword_takes_its_whole_section_with_it() {
        let mut source = Text {
            ignored: vec!["PIN".to_owned()],
            ..Text::new("[Component] PART\n[Pin]\n1 A1 IN_MODEL\n")
        };
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        assert!(library.components[0].pins.is_empty());
    }

    #[test]
    fn an_unrecognised_keyword_ends_the_previous_section_rather_than_extending_it() {
        let mut source = Text::new(
            "[Component] PART\n\
             [Pin]\n\
             1 A1 IN_MODEL\n\
             [Something Else]\n\
             2 A2 OUT_MODEL\n",
        );
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        assert_eq!(library.components[0].pins.len(), 1);
    }

    #[test]
    fn a_second_component_takes_over_from_the_first() {
        let mut source = Text::new(
            "[Component] FIRST\n\
             [Pin]\n\
             1 A1 M\n\
             [Component] SECOND\n\
             [Pin]\n\
             2 A2 M\n",
        );
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        assert_eq!(library.components.len(), 2);
        assert_eq!(library.components[0].pins.len(), 1);
        assert_eq!(library.components[1].pins.len(), 1);
        assert_eq!(library.components[1].pins[0].name, "2");
    }

    #[test]
    fn a_model_selector_collects_its_choices() {
        let mut source = Text::new(
            "[Component] PART\n\
             [Model Selector] DRIVE\n\
             FAST fast-edge\n\
             SLOW slow-edge\n",
        );
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        assert_eq!(library.selectors.len(), 1);
        assert_eq!(library.selectors[0].name, "DRIVE");
        assert_eq!(
            library.selectors[0].choices,
            [
                ("FAST".to_owned(), "fast-edge".to_owned()),
                ("SLOW".to_owned(), "slow-edge".to_owned()),
            ]
        );
    }

    #[test]
    fn an_empty_file_reads_into_an_empty_library() {
        let mut source = Text::new("");

        assert_eq!(
            read_library(&mut source, "part.ibs"),
            Ok(Library::default())
        );
    }

    #[test]
    fn a_continuation_line_before_any_keyword_is_dropped() {
        let mut source = Text::new("1 A1 IN_MODEL\n[Component] PART\n");
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        assert_eq!(library.components.len(), 1);
        assert!(library.components[0].pins.is_empty());
    }

    #[test]
    fn an_unknown_model_property_is_passed_over() {
        let mut source = Text::new(
            "[Component] PART\n\
             [Model] M\n\
             Vmeas 1.5\n\
             Model_type Output\n",
        );
        let library = read_library(&mut source, "part.ibs").expect("the file reads");

        assert_eq!(library.models[0].model_type, "Output");
    }
}

#[test]
fn repository_device_libraries_map_and_reopen_with_their_original_metadata() -> std::io::Result<()>
{
    use tiara_format_ports::{Export, Import};
    let mut counts = [0; 3];
    for name in ["sn74ls240.ibs", "ads1259.ibs", "c6748_zce.ibs"] {
        let path = std::path::Path::new(env!("TIARA_EXAMPLES"))
            .join("IBIS")
            .join(name);
        let source = std::fs::read(path)?;
        let file = tiara_format_ibis::decode(&source)?;
        let mut library = Ibis.import(&source)?;
        counts[0] += library.components.len();
        counts[1] += library.models.len();
        counts[2] += library.selectors.len();
        let writer = IbisExport { source: &file };
        let mut bytes = Vec::new();
        writer.export(&library, &mut bytes)?;
        assert!(bytes == source, "{name}");
        if name == "sn74ls240.ibs" {
            let pin = &library.components[0].pins[0];
            assert_eq!(pin.signal, "1G_NOT");
            let rlc = pin.parasitics;
            assert!(rlc.resistance.is_some_and(|r| (r - 0.042).abs() < 1e-14));
            assert!(rlc.inductance.is_some_and(|l| (l - 6.336e-9).abs() < 1e-20));
            assert!(
                rlc.capacitance
                    .is_some_and(|c| (c - 0.865e-12).abs() < 1e-23)
            );
            assert_eq!(library.models[0].input_low, "0.8");
            assert!(!library.models[2].falling_ramp.is_empty());
        }
        let model = library
            .models
            .iter_mut()
            .find(|m| !m.rising_ramp.is_empty())
            .ok_or_else(|| std::io::Error::other("no ramp"))?;
        model.rising_ramp[0].time.minimum = 7.25e-9;
        bytes.clear();
        writer.export(&library, &mut bytes)?;
        assert_eq!(Ibis.import(&bytes)?, library);
        let before = std::str::from_utf8(&source).map_err(std::io::Error::other)?;
        let after = std::str::from_utf8(&bytes).map_err(std::io::Error::other)?;
        assert_eq!(before.lines().count(), after.lines().count());
        assert_eq!(
            before
                .lines()
                .zip(after.lines())
                .filter(|(a, b)| a != b)
                .count(),
            1
        );
    }
    assert_eq!(counts, [5, 32, 10]);
    Ok(())
}

#[test]
fn mapping_refuses_unsupported_structural_edits_and_missing_owners() -> std::io::Result<()> {
    use tiara_format_ports::{Export, Import, ImportMapper};
    let source=b"[IBIS Ver] 4.0\n[Component] Demo\n[Pin] signal_name model_name L_pin R_pin C_pin\n1 out M 1nH 20m 3pF\n[Model] M\nModel_type Output\n[End]\n";
    let file = tiara_format_ibis::decode(source)?;
    let mut model = Ibis.to_model(&file)?;
    let writer = IbisExport { source: &file };
    let mut out = Vec::new();
    model.components[0].pins[0].parasitics = PinParasitics {
        resistance: Some(0.1),
        inductance: Some(2e-9),
        capacitance: Some(1e-12),
    };
    writer.export(&model, &mut out)?;
    assert_eq!(Ibis.import(&out)?, model);
    out.clear();
    model.models.clear();
    assert!(writer.export(&model, &mut out).is_err());
    assert!(out.is_empty());
    assert!(
        Ibis.import(b"[IBIS Ver] 4.0\n[Component] Demo\n[Package]\nL_pkg NA 1n 2n\n[End]\n")
            .is_err()
    );
    assert!(
        Ibis.import(b"[IBIS Ver] 4.0\n[Pin] signal_name model_name\n1 out M\n[End]\n")
            .is_err()
    );
    Ok(())
}

#[test]
fn partial_pin_and_package_values_preserve_independent_na_fields() -> std::io::Result<()> {
    use tiara_format_ports::{Export, Import, ImportMapper};
    let source = b"[IBIS Ver] 4.0\n[Component] Demo\n[Package]\nL_pkg 5n NA 8n\n[Pin] signal_name model_name L_pin R_pin C_pin\n1 out M NA 20m 3pF | keep\n2 in N NA NA NA\n[End]\n";
    let file = tiara_format_ibis::decode(source)?;
    let mut model = Ibis.to_model(&file)?;
    let writer = IbisExport { source: &file };
    let mut out = Vec::new();
    writer.export(&model, &mut out)?;
    assert_eq!(out, source);
    let component = &mut model.components[0];
    assert_eq!(component.pins[1].parasitics, PinParasitics::default());
    let pin = &mut component.pins[0].parasitics;
    assert_eq!(pin.inductance, None);
    assert_eq!(pin.resistance, Some(0.02));
    assert_eq!(pin.capacitance, Some(3e-12));
    pin.resistance = None;
    pin.inductance = Some(2e-9);
    let package = component
        .package
        .as_mut()
        .ok_or_else(|| std::io::Error::other("missing package"))?;
    let value = &mut package.parasitics[0].value;
    assert_eq!(value.minimum, None);
    value.maximum = Some(9e-9);
    out.clear();
    writer.export(&model, &mut out)?;
    assert_eq!(Ibis.import(&out)?, model);
    assert!(String::from_utf8_lossy(&out).contains("| keep"));
    Ok(())
}

#[test]
fn explicit_receiver_rails_and_thresholds_keep_unknown_rows_when_edited() -> std::io::Result<()> {
    use tiara_format_ports::{Export, Import, ImportMapper};
    let text = b"[IBIS Ver] 4.0\n[Model] M\nModel_type Input\nVinl = 0.6V\n[Model Spec]\nVinl 0.7V NA 0.9V\nVinh 1.5 1.1 NA\nVendor 11\n[GND_clamp_reference] 0.2 NA 0.3\n[Power Clamp Reference] 3.3V 3V 3.6V | rail\n[End]\n";
    let file = tiara_format_ibis::decode(text)?;
    let mut model = Ibis.to_model(&file)?;
    let writer = IbisExport { source: &file };
    let mut out = Vec::new();
    writer.export(&model, &mut out)?;
    assert_eq!(out, text);
    out.clear();
    assert_eq!(model.models[0].input_low, "0.6V");
    let r = &mut model.models[0].receiver;
    assert_eq!(r.ground_reference.and_then(|v| v.maximum), Some(0.3));
    assert_eq!(r.input_low.map(|v| v.typical), Some(0.7));
    assert_eq!(r.input_low.and_then(|v| v.minimum), None);
    assert_eq!(r.input_high.and_then(|v| v.minimum), Some(1.1));
    r.power_reference
        .as_mut()
        .ok_or_else(|| std::io::Error::other("missing rail"))?
        .minimum = Some(2.9);
    writer.export(&model, &mut out)?;
    assert_eq!(Ibis.import(&out)?, model);
    let edited = String::from_utf8_lossy(&out);
    assert!(edited.contains("Vendor 11\n[GND_clamp_reference] 0.2 NA 0.3\n"));
    assert!(edited.contains("| rail\n[End]"));
    assert!(
        Ibis.import(b"[IBIS Ver] 4.0\n[Model] M\n[Power Clamp Reference] NA 1 2\n[End]\n")
            .is_err()
    );
    Ok(())
}
