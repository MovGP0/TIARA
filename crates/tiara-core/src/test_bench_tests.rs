use super::*;

mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_only_a_separator_means_the_bench_root() {
        assert_eq!(
            test_case_path(r"C:\bench", "\\", "amp", "\\"),
            r"C:\bench\amp.TSC"
        );
    }

    #[test]
    fn any_other_folder_is_wrapped_in_separators() {
        assert_eq!(
            test_case_path(r"C:\bench", "filters", "amp", "\\"),
            r"C:\bench\filters\amp.TSC"
        );
    }

    #[test]
    fn the_first_matching_case_is_found_and_counted_from_one() {
        let cases = vec![
            TestCase {
                folder: "a".to_owned(),
                circuit: "one".to_owned(),
            },
            TestCase {
                folder: "b".to_owned(),
                circuit: "two".to_owned(),
            },
        ];

        assert_eq!(
            find_test_case(&cases, r"C:\b", "\\", r"C:\b\b\two.TSC"),
            (2, true)
        );
        assert_eq!(
            find_test_case(&cases, r"C:\b", "\\", r"C:\b\a\one.TSC"),
            (1, true)
        );
    }

    #[test]
    fn the_recovered_count_cannot_tell_a_last_match_from_no_match() {
        let cases = vec![
            TestCase {
                folder: "a".to_owned(),
                circuit: "one".to_owned(),
            },
            TestCase {
                folder: "b".to_owned(),
                circuit: "two".to_owned(),
            },
        ];

        let (matched_last, found) = find_test_case(&cases, r"C:\b", "\\", r"C:\b\b\two.TSC");
        let (no_match, missing) = find_test_case(&cases, r"C:\b", "\\", r"C:\b\c\three.TSC");

        // The counts are identical; only the flag this port adds separates
        // them.
        assert_eq!(matched_last, no_match);
        assert!(found);
        assert!(!missing);
    }

    #[test]
    fn an_empty_bench_examines_nothing() {
        assert_eq!(find_test_case(&[], "root", "\\", "any"), (0, false));
    }

    #[test]
    fn the_two_failure_codes_are_the_recovered_ones() {
        assert_eq!(TestStatus::from_code(2), TestStatus::NotFound);
        assert_eq!(TestStatus::from_code(3), TestStatus::CannotLoad);

        for code in [0, 1, 4, 255] {
            assert_eq!(TestStatus::from_code(code), TestStatus::Other);
        }
    }

    #[test]
    fn an_unfiltered_report_marks_its_failures_with_stars() {
        assert_eq!(
            TestStatus::NotFound.message(false),
            Some("*** NOT FOUND file")
        );
        assert_eq!(
            TestStatus::CannotLoad.message(false),
            Some("*** CAN'T LOAD file")
        );
    }

    #[test]
    fn a_filtered_report_drops_the_marker_because_every_line_would_have_it() {
        assert_eq!(TestStatus::NotFound.message(true), Some("Not found file"));
        assert_eq!(
            TestStatus::CannotLoad.message(true),
            Some("Can't load file")
        );
    }

    #[test]
    fn a_status_that_is_not_a_failure_says_nothing_either_way() {
        assert_eq!(TestStatus::Other.message(true), None);
        assert_eq!(TestStatus::Other.message(false), None);
    }

    #[test]
    fn the_result_folder_falls_back_from_the_caller_to_the_bench_to_the_root() {
        assert_eq!(result_folder("root", "bench", "asked"), "asked");
        assert_eq!(result_folder("root", "bench", ""), "bench");
        assert_eq!(result_folder("root", "", ""), "root");
    }

    #[test]
    fn a_report_is_named_for_its_index_so_two_cases_cannot_collide() {
        assert_eq!(
            report_path(r"C:\out", "run", "_", 3),
            r"C:\out\report_run_3.xml"
        );
        assert_ne!(
            report_path(r"C:\out", "run", "_", 3),
            report_path(r"C:\out", "run", "_", 4)
        );
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_field_names)]
    struct Bench {
        root: String,
        bench_result: String,
        filtered: bool,
        cases: Vec<TestCase>,
        folder_there: bool,
        written: Option<TestRecord>,
        saved: Option<String>,
    }

    impl Bench {
        fn ready() -> Self {
            Self {
                root: r"C:\bench".to_owned(),
                bench_result: r"C:\out".to_owned(),
                folder_there: true,
                cases: vec![TestCase {
                    folder: "a".to_owned(),
                    circuit: "one".to_owned(),
                }],
                ..Self::default()
            }
        }
    }

    impl TestBenchHost for Bench {
        fn root_folder(&mut self) -> String {
            self.root.clone()
        }

        fn bench_result_folder(&mut self) -> String {
            self.bench_result.clone()
        }

        fn filters_good_results(&mut self) -> bool {
            self.filtered
        }

        fn test_cases(&mut self) -> Vec<TestCase> {
            self.cases.clone()
        }

        fn separator(&mut self) -> String {
            "\\".to_owned()
        }

        fn write_record(&mut self, record: &TestRecord) {
            self.written = Some(record.clone());
        }

        fn folder_exists(&mut self, _folder: &str) -> bool {
            self.folder_there
        }

        fn save_report(&mut self, path: &str) {
            self.saved = Some(path.to_owned());
        }
    }

    #[test]
    fn a_failure_writes_a_record_and_saves_a_report() {
        let mut host = Bench::ready();

        let path = record_test_result(
            &mut host,
            TestStatus::NotFound,
            r"C:\bench\a\one.TSC",
            "run",
            "",
        );

        assert_eq!(path.as_deref(), Some(r"C:\out\report_run\1.xml"));
        let record = host.written.expect("a record was written");
        assert_eq!(record.index, 1);
        assert_eq!(record.status, "*** NOT FOUND file");
        assert!(!record.success);
    }

    #[test]
    fn a_status_that_is_not_a_failure_leaves_the_document_untouched() {
        let mut host = Bench::ready();

        assert_eq!(
            record_test_result(&mut host, TestStatus::Other, "any", "run", ""),
            None
        );
        assert!(host.written.is_none());
        assert!(host.saved.is_none());
    }

    #[test]
    fn a_missing_result_folder_is_passed_over_rather_than_created() {
        let mut host = Bench {
            folder_there: false,
            ..Bench::ready()
        };

        assert_eq!(
            record_test_result(&mut host, TestStatus::CannotLoad, "any", "run", ""),
            None
        );
        // The record is still written; only the file is not saved.
        assert!(host.written.is_some());
        assert!(host.saved.is_none());
    }

    #[test]
    fn the_caller_can_override_the_folder_the_bench_names() {
        let mut host = Bench::ready();

        let path = record_test_result(
            &mut host,
            TestStatus::NotFound,
            "any",
            "run",
            r"D:\elsewhere",
        );

        assert!(path.expect("a report").starts_with(r"D:\elsewhere"));
    }

    #[test]
    fn every_record_is_written_as_a_failure_with_no_pictures() {
        let mut host = Bench::ready();
        record_test_result(&mut host, TestStatus::CannotLoad, "any", "run", "");

        let record = host.written.expect("a record");
        assert_eq!(record.mode, 0);
        assert!(!record.add_picture);
        assert!(!record.add_reference_picture);
        assert!(!record.success);
    }

    #[test]
    fn the_recorded_index_is_the_one_the_search_returned() {
        let mut host = Bench {
            cases: vec![
                TestCase {
                    folder: "a".to_owned(),
                    circuit: "one".to_owned(),
                },
                TestCase {
                    folder: "b".to_owned(),
                    circuit: "two".to_owned(),
                },
            ],
            ..Bench::ready()
        };

        record_test_result(
            &mut host,
            TestStatus::NotFound,
            r"C:\bench\b\two.TSC",
            "run",
            "",
        );

        assert_eq!(host.written.expect("a record").index, 2);
    }
}

mod comparison_tests {
    use super::*;

    fn real(values: &[f64]) -> ComplexCurve {
        ComplexCurve {
            real: values.to_vec(),
            imaginary: Vec::new(),
        }
    }

    #[test]
    fn the_three_modes_come_from_their_recovered_codes() {
        assert_eq!(ComparisonMode::from_code(3), ComparisonMode::Extremes);
        assert_eq!(ComparisonMode::from_code(4), ComparisonMode::Complex);

        for code in [0, 1, 2, 5, 255] {
            assert_eq!(ComparisonMode::from_code(code), ComparisonMode::Real);
        }
    }

    #[test]
    fn identical_curves_have_no_error_at_all() {
        let values = [1.0, 2.0, 3.0];

        assert!(relative_rms_percent(&values, &values, REAL_MAGNITUDE_FLOOR, 0.0).abs() < 1e-12);
    }

    #[test]
    fn the_error_is_relative_so_scale_does_not_matter() {
        let small = relative_rms_percent(&[1.0], &[1.1], REAL_MAGNITUDE_FLOOR, 0.0);
        let large = relative_rms_percent(&[1000.0], &[1100.0], REAL_MAGNITUDE_FLOOR, 0.0);

        assert!((small - large).abs() < 1e-9, "{small} vs {large}");
    }

    #[test]
    fn a_ten_percent_difference_reads_as_about_ten_percent() {
        let error = relative_rms_percent(&[1.0], &[1.1], REAL_MAGNITUDE_FLOOR, 0.0);

        // Divided by the larger magnitude, so 0.1 / 1.1.
        assert!((error - 9.0909).abs() < 0.001, "{error}");
    }

    #[test]
    fn two_essentially_zero_values_do_not_produce_an_enormous_error() {
        let error = relative_rms_percent(&[0.0], &[0.0], REAL_MAGNITUDE_FLOOR, 0.0);

        assert!(error.is_finite());
        assert!(error.abs() < 1e-9);
    }

    #[test]
    fn the_complex_epsilon_is_far_more_forgiving_than_the_real_floor() {
        let strict = relative_rms_percent(&[0.0], &[1e-12], REAL_MAGNITUDE_FLOOR, 0.0);
        let lenient = relative_rms_percent(&[0.0], &[1e-12], 0.0, COMPLEX_MAGNITUDE_EPSILON);

        assert!(lenient < strict, "{lenient} should be below {strict}");
    }

    #[test]
    fn runs_of_different_lengths_measure_nothing() {
        assert!(relative_rms_percent(&[1.0, 2.0], &[1.0], 1.0, 0.0).abs() < f64::EPSILON);
        assert!(relative_rms_percent(&[], &[], 1.0, 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn curves_whose_extremes_disagree_are_refused_before_their_values() {
        let outcome = compare_curve(
            ComparisonMode::Extremes,
            &real(&[0.0, 1.0]),
            &real(&[0.0, 2.0]),
            100.0,
            false,
        );

        assert_eq!(
            outcome,
            CurveComparison::Failed {
                message: DIFFERENT_EXTREMES_MESSAGE,
                error: None,
            }
        );
    }

    #[test]
    fn matching_extremes_go_on_to_the_values() {
        let outcome = compare_curve(
            ComparisonMode::Extremes,
            &real(&[0.0, 1.0]),
            &real(&[0.0, 1.0]),
            1.0,
            false,
        );

        assert!(matches!(outcome, CurveComparison::Passed { .. }));
    }

    #[test]
    fn sweeps_of_different_lengths_are_refused_with_their_own_message() {
        for mode in [ComparisonMode::Complex, ComparisonMode::Real] {
            let outcome = compare_curve(mode, &real(&[1.0, 2.0]), &real(&[1.0]), 100.0, false);

            assert_eq!(
                outcome,
                CurveComparison::Failed {
                    message: DIFFERENT_POINT_COUNT_MESSAGE,
                    error: None,
                }
            );
        }
    }

    #[test]
    fn a_curve_outside_the_tolerance_fails_and_reports_its_error() {
        let outcome = compare_curve(
            ComparisonMode::Real,
            &real(&[1.0, 1.0]),
            &real(&[2.0, 2.0]),
            1.0,
            false,
        );

        let CurveComparison::Failed { message, error } = outcome else {
            panic!("a large difference should fail")
        };
        assert_eq!(message, COMPARISON_FAILED_MESSAGE);
        assert!(error.expect("an error was measured") > 1.0);
    }

    #[test]
    fn a_complex_comparison_can_report_its_two_parts_apart() {
        let reference = ComplexCurve {
            real: vec![1.0],
            imaginary: vec![1.0],
        };
        let test = ComplexCurve {
            real: vec![1.0],
            imaginary: vec![1.5],
        };

        let outcome = compare_curve(ComparisonMode::Complex, &reference, &test, 100.0, true);

        let CurveComparison::Passed {
            error,
            second_error,
        } = outcome
        else {
            panic!("within tolerance")
        };
        assert!(error.abs() < 1e-6);
        assert!(second_error.expect("both parts reported") > 1.0);
    }

    #[test]
    fn reporting_together_keeps_only_the_worse_of_the_two_parts() {
        let reference = ComplexCurve {
            real: vec![1.0],
            imaginary: vec![1.0],
        };
        let test = ComplexCurve {
            real: vec![1.0],
            imaginary: vec![1.5],
        };

        let apart = compare_curve(ComparisonMode::Complex, &reference, &test, 100.0, true);
        let together = compare_curve(ComparisonMode::Complex, &reference, &test, 100.0, false);

        let CurveComparison::Passed {
            second_error: Some(imaginary),
            ..
        } = apart
        else {
            panic!("both parts reported")
        };
        let CurveComparison::Passed {
            error,
            second_error,
        } = together
        else {
            panic!("within tolerance")
        };

        assert_eq!(second_error, None);
        assert!((error - imaginary).abs() < 1e-9);
    }

    #[test]
    fn one_tolerance_covers_a_complex_result_when_the_parts_are_reported_together() {
        let reference = ComplexCurve {
            real: vec![1.0],
            imaginary: vec![1.0],
        };
        let test = ComplexCurve {
            real: vec![1.0],
            imaginary: vec![10.0],
        };

        // The real part is perfect; the imaginary one is not, and the worse
        // of the two is what the tolerance sees.
        assert!(matches!(
            compare_curve(ComparisonMode::Complex, &reference, &test, 5.0, false),
            CurveComparison::Failed { .. }
        ));
    }

    #[test]
    fn a_missing_reference_is_reported_ahead_of_a_missing_test() {
        assert_eq!(
            missing_curve(false, false, true),
            Some(MissingCurve::Reference)
        );
        assert_eq!(missing_curve(true, false, true), Some(MissingCurve::Test));
    }

    #[test]
    fn two_curves_that_do_not_describe_the_same_thing_are_a_mismatch() {
        assert_eq!(
            missing_curve(true, true, false),
            Some(MissingCurve::Mismatched)
        );
        assert_eq!(missing_curve(true, true, true), None);
    }

    #[test]
    fn each_kind_of_absence_says_something_different_to_the_reader() {
        let messages = [
            MissingCurve::Reference.message(),
            MissingCurve::Test.message(),
            MissingCurve::Mismatched.message(),
        ];

        let mut seen = messages.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 3);
    }
}

mod bench_settings_tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn a_case_is_queried_by_its_position_counted_from_one() {
        assert_eq!(test_case_query(1), "/testbench/testcase[1]");
        assert_eq!(test_case_query(12), "/testbench/testcase[12]");
    }

    #[test]
    fn only_the_filter_defaults_to_on() {
        let defaults = [
            FILTER_GOOD_DEFAULT,
            SAVE_TEST_DEFAULT,
            SAVE_AS_IMAGE_DEFAULT,
            SAVE_AS_TEXT_DEFAULT,
        ];

        assert_eq!(defaults.iter().filter(|on| **on).count(), 1);
        assert!(defaults[0]);
    }

    #[test]
    fn a_boolean_that_is_not_recognisable_keeps_its_default() {
        assert!(parse_bench_bool("nonsense", true));
        assert!(!parse_bench_bool("nonsense", false));
        assert!(parse_bench_bool("", true));
    }

    #[test]
    fn the_recognised_spellings_are_read_either_way_round() {
        for text in ["1", "true", "TRUE", " yes "] {
            assert!(parse_bench_bool(text, false), "{text}");
        }
        for text in ["0", "false", "NO"] {
            assert!(!parse_bench_bool(text, true), "{text}");
        }
    }

    #[derive(Debug, Default)]
    struct Bench {
        attributes: HashMap<String, String>,
    }

    impl Bench {
        fn with(pairs: &[(&str, &str)]) -> Self {
            Self {
                attributes: pairs
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                    .collect(),
            }
        }
    }

    impl BenchSettingsHost for Bench {
        fn attribute(&mut self, _query: &str, name: &str) -> Option<String> {
            self.attributes.get(name).cloned()
        }
    }

    #[test]
    fn a_bench_that_says_nothing_runs_quietly_and_reports_only_failures() {
        let mut host = Bench::default();
        let settings = read_bench_settings(&mut host, 1);

        assert!(settings.filter_good);
        assert!(!settings.save_test);
        assert!(!settings.save_as_image);
        assert!(!settings.save_as_text);
    }

    #[test]
    fn the_result_folder_falls_back_to_the_root() {
        let mut host = Bench::with(&[("rootfolder", r"C:\bench")]);
        let settings = read_bench_settings(&mut host, 1);

        assert_eq!(settings.result_folder, r"C:\bench");
    }

    #[test]
    fn a_named_result_folder_is_kept() {
        let mut host = Bench::with(&[("rootfolder", r"C:\bench"), ("resultfolder", r"C:\out")]);
        let settings = read_bench_settings(&mut host, 1);

        assert_eq!(settings.result_folder, r"C:\out");
        assert_eq!(settings.root_folder, r"C:\bench");
    }

    #[test]
    fn every_saving_option_can_be_asked_for() {
        let mut host = Bench::with(&[
            ("savetest", "1"),
            ("saveasimage", "1"),
            ("saveastext", "1"),
            ("filtergood", "0"),
        ]);
        let settings = read_bench_settings(&mut host, 1);

        assert!(settings.save_test);
        assert!(settings.save_as_image);
        assert!(settings.save_as_text);
        assert!(!settings.filter_good);
    }

    #[test]
    fn an_older_bench_missing_an_attribute_still_reads() {
        let mut host = Bench::with(&[("rootfolder", "r"), ("savetest", "1")]);
        let settings = read_bench_settings(&mut host, 1);

        assert!(settings.save_test);
        assert!(settings.filter_good);
    }

    #[test]
    fn an_extension_is_cut_at_the_last_separator() {
        assert_eq!(strip_extension("report.xml"), "report");
        assert_eq!(strip_extension(r"C:\a.b\report.xml"), r"C:\a.b\report");
    }

    #[test]
    fn a_name_with_no_separator_is_left_whole() {
        assert_eq!(strip_extension("report"), "report");
        assert_eq!(strip_extension(""), "");
    }

    #[test]
    fn a_name_that_begins_with_the_separator_loses_everything() {
        assert_eq!(strip_extension(".hidden"), "");
    }

    #[test]
    fn the_picture_is_a_fixed_size_so_two_machines_agree() {
        assert_eq!(RESULT_IMAGE_WIDTH, 800);
        assert_eq!(RESULT_IMAGE_HEIGHT, 600);
    }

    #[test]
    fn the_canvas_is_built_at_the_depth_the_format_can_hold() {
        // Eight bits, because a GIF cannot carry more.
        assert_eq!(RESULT_IMAGE_PIXEL_FORMAT, 3_u8);
        assert_eq!(RESULT_IMAGE_EXTENSION, ".gif");
    }

    #[test]
    fn the_analysis_kind_chooses_the_plotter() {
        assert_eq!(ResultPlotter::for_kind(6), ResultPlotter::Sixth);
        assert_eq!(ResultPlotter::for_kind(8), ResultPlotter::Eighth);

        for kind in [0, 1, 7, 9, 255] {
            assert_eq!(ResultPlotter::for_kind(kind), ResultPlotter::Other);
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Begin,
        Canvas(i32, i32, u8),
        Plot(ResultPlotter),
        Save(String),
        End,
    }

    #[derive(Debug, Default)]
    struct Renderer {
        steps: Vec<Step>,
    }

    impl ResultImageHost for Renderer {
        fn create_canvas(&mut self, width: i32, height: i32, pixel_format: u8) {
            self.steps.push(Step::Canvas(width, height, pixel_format));
        }

        fn begin_offscreen(&mut self) {
            self.steps.push(Step::Begin);
        }

        fn plot(&mut self, plotter: ResultPlotter) {
            self.steps.push(Step::Plot(plotter));
        }

        fn save(&mut self, path: &str) {
            self.steps.push(Step::Save(path.to_owned()));
        }

        fn end_offscreen(&mut self) {
            self.steps.push(Step::End);
        }
    }

    #[test]
    fn a_picture_is_drawn_off_screen_and_saved_under_its_own_extension() {
        let mut host = Renderer::default();

        assert_eq!(
            render_result_image(&mut host, r"C:\out\case1", 6),
            r"C:\out\case1.gif"
        );
        assert_eq!(
            host.steps,
            [
                Step::Begin,
                Step::Canvas(800, 600, 3),
                Step::Plot(ResultPlotter::Sixth),
                Step::Save(r"C:\out\case1.gif".to_owned()),
                Step::End,
            ]
        );
    }

    #[test]
    fn the_document_is_put_back_however_it_was_drawn() {
        for kind in [6, 8, 0] {
            let mut host = Renderer::default();
            render_result_image(&mut host, "case", kind);

            assert_eq!(host.steps.first(), Some(&Step::Begin));
            assert_eq!(host.steps.last(), Some(&Step::End));
        }
    }
}

mod bench_matching_tests {
    use super::*;

    #[test]
    fn a_curve_name_is_cut_at_its_first_separator() {
        assert_eq!(matchable_name("V(out):AC", ':'), "V(out)");
        assert_eq!(matchable_name("a:b:c", ':'), "a");
    }

    #[test]
    fn the_two_name_operations_cut_at_opposite_ends() {
        // A curve name keeps its left half; a file name keeps its left half
        // too, but measured from the *last* separator rather than the first.
        assert_eq!(matchable_name("a.b.c", '.'), "a");
        assert_eq!(strip_extension("a.b.c"), "a.b");
    }

    #[test]
    fn what_is_left_is_trimmed_so_spacing_does_not_matter() {
        assert_eq!(matchable_name("V(out) : AC", ':'), "V(out)");
        assert!(names_match("V(out) :AC", "V(out):DC", true, ':'));
    }

    #[test]
    fn a_name_with_no_separator_is_kept_whole() {
        assert_eq!(matchable_name("V(out)", ':'), "V(out)");
    }

    #[test]
    fn the_qualifier_never_takes_part_in_matching_either_way() {
        assert!(names_match("V(out):AC", "V(out):TRAN", true, ':'));
        assert!(names_match("V(out):AC", "V(out):TRAN", false, ':'));
    }

    #[test]
    fn the_flag_decides_only_what_is_left_after_the_cut() {
        assert!(names_match("V(OUT):AC", "v(out):AC", false, ':'));
        assert!(!names_match("V(OUT):AC", "v(out):AC", true, ':'));
    }

    #[test]
    fn different_names_do_not_match_however_the_flag_is_set() {
        assert!(!names_match("V(out)", "V(in)", false, ':'));
        assert!(!names_match("V(out)", "V(in)", true, ':'));
    }

    fn curve(name: &str, points: i32, derived: bool, output: i32) -> DocumentCurve {
        DocumentCurve {
            name: name.to_owned(),
            point_count: points,
            derived,
            output_id: output,
        }
    }

    #[test]
    fn a_curve_with_no_points_is_not_a_candidate() {
        let curves = [curve("V(out).1", 0, false, 1)];
        let reference = curve("V(out).2", 10, false, 1);

        assert!(matching_curves(&curves, &reference).is_empty());
    }

    #[test]
    fn a_derived_curve_is_not_a_candidate_either() {
        let curves = [curve("V(out).1", 10, true, 1)];
        let reference = curve("V(out).2", 10, false, 1);

        assert!(matching_curves(&curves, &reference).is_empty());
    }

    #[test]
    fn matching_needs_the_name_and_the_output_to_agree() {
        let curves = [
            curve("V(out).1", 10, false, 1),
            curve("V(out).1", 10, false, 2),
            curve("V(in).1", 10, false, 1),
        ];
        let reference = curve("V(out).9", 10, false, 1);

        assert_eq!(matching_curves(&curves, &reference), [0]);
    }

    #[test]
    fn the_output_identifier_keeps_unrelated_analyses_apart() {
        // Two curves with the very same name, from different analyses.
        let curves = [
            curve("V(out).1", 10, false, 7),
            curve("V(out).1", 10, false, 8),
        ];

        assert_eq!(
            matching_curves(&curves, &curve("V(out).1", 10, false, 8)),
            [1]
        );
    }

    #[test]
    fn several_matches_are_returned_in_document_order() {
        let curves = [
            curve("V(out).a", 10, false, 1),
            curve("V(in).a", 10, false, 1),
            curve("V(out).b", 10, false, 1),
        ];

        assert_eq!(
            matching_curves(&curves, &curve("V(out).z", 10, false, 1)),
            [0, 2]
        );
    }

    #[test]
    fn a_document_with_no_curves_matches_nothing() {
        assert!(matching_curves(&[], &curve("V(out)", 10, false, 1)).is_empty());
    }

    #[test]
    fn the_export_source_comes_from_the_analysis_kind() {
        assert_eq!(TextExportSource::for_kind(6), TextExportSource::Sixth);
        assert_eq!(TextExportSource::for_kind(8), TextExportSource::Eighth);

        for kind in [0, 1, 7, 9, 255] {
            assert_eq!(TextExportSource::for_kind(kind), TextExportSource::Other);
        }
    }

    #[test]
    fn two_of_the_three_sources_share_a_count_and_differ_only_in_the_kind() {
        assert!(TextExportSource::Eighth.shares_count_with_eighth());
        assert!(TextExportSource::Other.shares_count_with_eighth());
        assert!(!TextExportSource::Sixth.shares_count_with_eighth());
    }

    #[derive(Debug, Default)]
    struct Exporter {
        asked: Option<TextExportSource>,
        written: Option<(String, i32, u32)>,
    }

    impl TextExportHost for Exporter {
        fn result_shape(&mut self, source: TextExportSource) -> (i32, u32) {
            self.asked = Some(source);
            (128, 4)
        }

        fn write(&mut self, name: &str, count: i32, kind: u32) {
            self.written = Some((name.to_owned(), count, kind));
        }
    }

    #[test]
    fn the_shape_is_read_from_the_source_the_kind_names() {
        let mut host = Exporter::default();
        write_result_text(&mut host, "case1", 6);

        assert_eq!(host.asked, Some(TextExportSource::Sixth));
        assert_eq!(host.written, Some(("case1".to_owned(), 128, 4)));
    }

    #[test]
    fn the_writer_is_told_the_shape_rather_than_the_analysis() {
        let mut sixth = Exporter::default();
        write_result_text(&mut sixth, "case", 6);

        let mut other = Exporter::default();
        write_result_text(&mut other, "case", 1);

        // Different sources, identical calls to the writer.
        assert_ne!(sixth.asked, other.asked);
        assert_eq!(sixth.written, other.written);
    }
}

mod bench_naming_tests {
    use super::*;

    #[test]
    fn the_three_analyses_come_from_their_recovered_kinds() {
        assert_eq!(BenchAnalysis::from_kind(6), BenchAnalysis::Transient);
        assert_eq!(
            BenchAnalysis::from_kind(8),
            BenchAnalysis::AlternatingCurrent
        );

        for kind in [0, 1, 7, 9, 255] {
            assert_eq!(BenchAnalysis::from_kind(kind), BenchAnalysis::DirectCurrent);
        }
    }

    #[test]
    fn a_reference_and_its_test_differ_in_exactly_one_word() {
        let reference = result_file_suffix(BenchAnalysis::Transient, ResultRole::Reference, false);
        let test = result_file_suffix(BenchAnalysis::Transient, ResultRole::Test, false);

        assert_eq!(reference, ".refresult.tr");
        assert_eq!(test, ".testresult.tr");
        assert_eq!(reference.replace(".refresult", ".testresult"), test);
    }

    #[test]
    fn the_corner_marker_leads_the_rest_of_the_suffix() {
        assert_eq!(
            result_file_suffix(
                BenchAnalysis::AlternatingCurrent,
                ResultRole::Reference,
                true
            ),
            ".corner.refresult.ac"
        );
    }

    #[test]
    fn every_combination_of_the_three_parts_is_distinct() {
        let mut seen = Vec::new();
        for analysis in [
            BenchAnalysis::Transient,
            BenchAnalysis::AlternatingCurrent,
            BenchAnalysis::DirectCurrent,
        ] {
            for role in [ResultRole::Reference, ResultRole::Test] {
                for corner in [false, true] {
                    seen.push(result_file_suffix(analysis, role, corner));
                }
            }
        }

        let total = seen.len();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), total);
        assert_eq!(total, 12);
    }

    #[test]
    fn a_corner_report_cannot_be_mistaken_for_a_corner_result() {
        let report = corner_report_suffix(BenchAnalysis::DirectCurrent);
        let result = result_file_suffix(BenchAnalysis::DirectCurrent, ResultRole::Test, true);

        assert_eq!(report, ".corner.dc.xml");
        assert_ne!(report, result);
        assert!(report.starts_with(CORNER_MARKER));
        assert!(result.starts_with(CORNER_MARKER));
    }

    #[test]
    fn the_settings_block_is_three_runs_of_three_rather_than_three_groups() {
        for analysis in [
            BenchAnalysis::Transient,
            BenchAnalysis::AlternatingCurrent,
            BenchAnalysis::DirectCurrent,
        ] {
            assert_eq!(
                analysis.corner_slot() - analysis.enabled_slot(),
                CORNER_SLOT_OFFSET
            );
        }
    }

    #[test]
    fn a_corner_run_needs_the_analysis_on_as_well_as_the_corner_flag() {
        let mut flags = vec![false; 12];
        flags[BenchAnalysis::Transient.corner_slot()] = true;

        // The corner flag alone is not enough.
        assert!(!runs_corner_test(&flags, BenchAnalysis::Transient));

        flags[BenchAnalysis::Transient.enabled_slot()] = true;
        assert!(runs_corner_test(&flags, BenchAnalysis::Transient));
    }

    #[test]
    fn switching_an_analysis_off_silences_its_corner_run_without_touching_the_flag() {
        let mut flags = vec![false; 12];
        flags[BenchAnalysis::AlternatingCurrent.enabled_slot()] = true;
        flags[BenchAnalysis::AlternatingCurrent.corner_slot()] = true;
        assert!(runs_corner_test(&flags, BenchAnalysis::AlternatingCurrent));

        flags[BenchAnalysis::AlternatingCurrent.enabled_slot()] = false;
        assert!(!runs_corner_test(&flags, BenchAnalysis::AlternatingCurrent));
        // The corner flag is still set.
        assert!(flags[BenchAnalysis::AlternatingCurrent.corner_slot()]);
    }

    #[test]
    fn a_settings_block_too_short_to_answer_says_no() {
        assert!(!runs_corner_test(&[], BenchAnalysis::Transient));
        assert!(!runs_corner_test(&[true], BenchAnalysis::Transient));
    }

    #[test]
    fn the_two_exports_differ_only_in_their_mode_and_extension() {
        assert_eq!(ResultExport::Picture.mode(), 1);
        assert_eq!(ResultExport::Text.mode(), 2);
        assert_eq!(ResultExport::Picture.extension(), ".gif");
        assert_eq!(ResultExport::Text.extension(), ".txt");
    }

    #[test]
    fn a_local_path_becomes_a_link_rather_than_a_path_with_a_prefix() {
        assert_eq!(
            file_url(r"C:\out\report_1.xml", '\\', '/'),
            "file://C:/out/report_1.xml"
        );
    }

    #[test]
    fn a_path_with_nothing_to_swap_still_gets_its_scheme() {
        assert_eq!(file_url("report.xml", '\\', '/'), "file://report.xml");
    }
}

mod bench_outcome_tests {
    use super::*;

    #[test]
    fn the_recovered_codes_map_to_their_outcomes() {
        assert_eq!(BenchOutcome::from_code(0), Some(BenchOutcome::Ran));
        assert_eq!(BenchOutcome::from_code(1), Some(BenchOutcome::Matched));
        assert_eq!(BenchOutcome::from_code(4), Some(BenchOutcome::TimedOut));
        assert_eq!(BenchOutcome::from_code(5), Some(BenchOutcome::Cancelled));
        assert_eq!(
            BenchOutcome::from_code(6),
            Some(BenchOutcome::SimulationError)
        );
        for code in [7, 8, 9] {
            assert_eq!(
                BenchOutcome::from_code(code),
                Some(BenchOutcome::ComparisonError)
            );
        }
    }

    #[test]
    fn the_two_writers_divide_the_codes_between_them() {
        // 2 and 3 belong to the earlier reporter.
        assert_eq!(BenchOutcome::from_code(2), None);
        assert_eq!(BenchOutcome::from_code(3), None);
        assert_eq!(TestStatus::from_code(2), TestStatus::NotFound);
        assert_eq!(TestStatus::from_code(3), TestStatus::CannotLoad);
    }

    #[test]
    fn a_code_neither_writer_claims_yields_nothing() {
        for code in [10, 11, 255] {
            assert_eq!(BenchOutcome::from_code(code), None);
        }
    }

    #[test]
    fn only_the_two_successes_are_not_failures() {
        assert!(!BenchOutcome::Ran.is_failure());
        assert!(!BenchOutcome::Matched.is_failure());

        for outcome in [
            BenchOutcome::TimedOut,
            BenchOutcome::Cancelled,
            BenchOutcome::SimulationError,
            BenchOutcome::ComparisonError,
        ] {
            assert!(outcome.is_failure(), "{outcome:?}");
        }
    }

    #[test]
    fn every_failure_has_a_starred_spelling_and_a_plain_one() {
        for outcome in [
            BenchOutcome::TimedOut,
            BenchOutcome::Cancelled,
            BenchOutcome::SimulationError,
            BenchOutcome::ComparisonError,
        ] {
            let starred = outcome.message_template(false);
            let plain = outcome.message_template(true);

            assert!(starred.starts_with("*** "), "{outcome:?}: {starred}");
            assert!(!plain.starts_with('*'), "{outcome:?}: {plain}");
            assert_ne!(starred, plain);
        }
    }

    #[test]
    fn neither_success_has_a_starred_form_at_all() {
        // Which settles what the stars are for.
        for outcome in [BenchOutcome::Ran, BenchOutcome::Matched] {
            assert_eq!(
                outcome.message_template(false),
                outcome.message_template(true)
            );
            assert!(!outcome.message_template(false).contains('*'));
        }
    }

    #[test]
    fn the_two_cancellations_differ_in_whether_they_can_say_how_far_it_got() {
        assert!(BenchOutcome::TimedOut.message_template(true).contains("%d"));
        assert!(
            !BenchOutcome::Cancelled
                .message_template(true)
                .contains("%d")
        );
    }

    #[test]
    fn the_two_error_kinds_read_differently_to_a_human() {
        assert!(
            BenchOutcome::SimulationError
                .message_template(true)
                .contains("in circuit")
        );
        assert!(
            BenchOutcome::ComparisonError
                .message_template(true)
                .contains("for circuit")
        );
    }

    #[test]
    fn a_circuits_kind_is_written_into_its_name() {
        assert_eq!(circuit_label("amp", false), "amp (analog)");
        assert_eq!(circuit_label("cpu", true), "cpu (mixed)");
    }

    #[test]
    fn the_corner_marker_goes_on_the_mode_not_the_circuit() {
        let ordinary = mode_label(TRANSIENT_MODE_NAME, false);
        let corner = mode_label(TRANSIENT_MODE_NAME, true);

        assert_eq!(ordinary, "Transient");
        assert_eq!(corner, "Transient - corner test");

        // One circuit's two runs share a circuit name.
        assert_eq!(circuit_label("amp", false), circuit_label("amp", false));
        assert_ne!(ordinary, corner);
    }

    #[test]
    fn every_measurement_is_paired_with_the_references_own() {
        for (measured, reference) in paired_fields() {
            assert!(RECORD_FIELDS.contains(&measured), "{measured}");
            assert!(RECORD_FIELDS.contains(&reference), "{reference}");
            assert_eq!(reference, format!("ref{measured}"));
        }
    }

    #[test]
    fn the_record_fields_are_all_distinct() {
        let mut seen = RECORD_FIELDS.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), RECORD_FIELDS.len());
    }

    #[test]
    fn the_fields_every_record_carries_come_first() {
        assert_eq!(
            &RECORD_FIELDS[..4],
            ["index", "mode", "status", "circuit"].as_slice()
        );
    }
}

mod bench_naming_economy_tests {
    use super::*;

    #[test]
    fn one_analysis_needs_no_qualifier_because_nothing_needs_telling_apart() {
        assert_eq!(result_name(3, "ac", ".", &[true, false, false]), "3");
        assert_eq!(result_name(3, "ac", ".", &[false, false, false]), "3");
    }

    #[test]
    fn two_or_more_analyses_qualify_every_name() {
        assert_eq!(result_name(3, "ac", ".", &[true, true, false]), "3.ac");
        assert_eq!(result_name(3, "dc", ".", &[true, true, true]), "3.dc");
    }

    #[test]
    fn switching_a_second_analysis_on_lengthens_the_first_ones_names_too() {
        let alone = result_name(1, "tr", ".", &[true, false, false]);
        let together = result_name(1, "tr", ".", &[true, true, false]);

        assert_ne!(alone, together);
        assert!(together.starts_with(&alone));
    }

    #[test]
    fn the_count_is_of_the_enables_not_of_what_produced_anything() {
        // Three enabled, so every name is qualified whether or not each
        // analysis actually yielded a result.
        assert_eq!(result_name(7, "ac", ".", &[true, true, true]), "7.ac");
    }

    #[test]
    fn only_the_three_analysis_slots_are_counted() {
        // Later slots of the settings block must not affect the name.
        let flags = [true, false, false, true, true, true, true, true, true];
        assert_eq!(result_name(2, "tr", ".", &flags), "2");
    }

    #[test]
    fn a_settings_block_too_short_to_answer_counts_what_it_has() {
        assert_eq!(result_name(1, "tr", ".", &[]), "1");
        assert_eq!(result_name(1, "tr", ".", &[true, true]), "1.tr");
    }

    #[test]
    fn the_first_flag_wins_outright_rather_than_the_two_combining() {
        assert_eq!(analysis_runner(true, false), AnalysisRunner::First);
        assert_eq!(analysis_runner(true, true), AnalysisRunner::First);
    }

    #[test]
    fn the_second_is_reached_only_when_the_first_is_clear() {
        assert_eq!(analysis_runner(false, true), AnalysisRunner::Second);
        assert_eq!(analysis_runner(false, false), AnalysisRunner::Default);
    }
}

mod collation_tests {
    use super::*;

    #[test]
    fn the_search_finds_exactly_what_the_writer_wrote() {
        let pattern = report_search_pattern(r"C:\out", "run");
        assert_eq!(pattern, r"C:\out\report_run_*.xml");

        let written = report_path(r"C:\out", "run", "_", 3);
        assert_eq!(written, r"C:\out\report_run_3.xml");
        assert!(written.starts_with(r"C:\out\report_run_"));
        assert_eq!(
            std::path::Path::new(&written)
                .extension()
                .and_then(std::ffi::OsStr::to_str),
            Some("xml")
        );
    }

    #[test]
    fn an_unreadable_record_counts_as_a_pass_rather_than_an_alarm() {
        // A record whose success attribute is missing takes this value, so a
        // malformed report cannot raise a false alarm.
        let missing_attribute = SUCCESS_DEFAULT;
        assert!(missing_attribute);
    }

    #[test]
    fn a_summary_line_names_the_circuit_relative_to_the_bench() {
        assert_eq!(
            summary_line(r"filters\amp.TSC", "Comparison error", " : "),
            r"filters\amp.TSC : Comparison error"
        );
    }

    #[derive(Debug, Default)]
    struct Folder {
        exists: bool,
        reports: Vec<(String, Vec<CollatedRecord>)>,
    }

    impl Folder {
        fn with(records: Vec<CollatedRecord>) -> Self {
            Self {
                exists: true,
                reports: vec![("report_run_1.xml".to_owned(), records)],
            }
        }
    }

    impl ReportCollationHost for Folder {
        fn folder_exists(&mut self, _folder: &str) -> bool {
            self.exists
        }

        fn find_reports(&mut self, _pattern: &str) -> Vec<String> {
            self.reports.iter().map(|(name, _)| name.clone()).collect()
        }

        fn records(&mut self, path: &str) -> Vec<CollatedRecord> {
            self.reports
                .iter()
                .find(|(name, _)| name == path)
                .map(|(_, records)| records.clone())
                .unwrap_or_default()
        }

        fn relative_circuit(&mut self, circuit: &str) -> String {
            circuit.trim_start_matches(r"C:\bench\").to_owned()
        }
    }

    fn record(circuit: &str, status: &str, success: bool) -> CollatedRecord {
        CollatedRecord {
            circuit: circuit.to_owned(),
            status: status.to_owned(),
            success,
        }
    }

    #[test]
    fn a_missing_folder_summarises_nothing() {
        let mut host = Folder::default();

        assert!(collate_reports(&mut host, "nowhere", "run", " : ", false).is_empty());
    }

    #[test]
    fn every_record_reaches_the_summary_when_failures_are_not_filtered() {
        let mut host = Folder::with(vec![
            record(r"C:\bench\a.TSC", "Success", true),
            record(r"C:\bench\b.TSC", "Comparison error", false),
        ]);

        let lines = collate_reports(&mut host, "out", "run", " : ", false);

        assert_eq!(lines, ["a.TSC : Success", "b.TSC : Comparison error"]);
    }

    #[test]
    fn filtering_keeps_only_the_failures() {
        let mut host = Folder::with(vec![
            record(r"C:\bench\a.TSC", "Success", true),
            record(r"C:\bench\b.TSC", "Comparison error", false),
        ]);

        let lines = collate_reports(&mut host, "out", "run", " : ", true);

        assert_eq!(lines, ["b.TSC : Comparison error"]);
    }

    #[test]
    fn several_reports_are_gathered_in_the_order_the_folder_yields_them() {
        let mut host = Folder {
            exists: true,
            reports: vec![
                (
                    "report_run_1.xml".to_owned(),
                    vec![record("one", "a", false)],
                ),
                (
                    "report_run_2.xml".to_owned(),
                    vec![record("two", "b", false)],
                ),
            ],
        };

        assert_eq!(
            collate_reports(&mut host, "out", "run", "|", true),
            ["one|a", "two|b"]
        );
    }

    #[test]
    fn an_interrupted_run_still_summarises_the_cases_that_finished() {
        let mut host = Folder::with(vec![record("one", "Success", true)]);

        assert_eq!(
            collate_reports(&mut host, "out", "run", "|", false).len(),
            1
        );
    }

    #[test]
    fn a_report_holding_nothing_contributes_nothing() {
        let mut host = Folder::with(Vec::new());

        assert!(collate_reports(&mut host, "out", "run", "|", false).is_empty());
    }
}

mod curve_choice_tests {
    use super::*;

    fn curve(name: &str) -> CandidateCurve {
        CandidateCurve {
            name: name.to_owned(),
            eligible: true,
        }
    }

    #[test]
    fn only_a_qualified_name_is_measured_at_all() {
        assert_eq!(measurable_tail("V(out)", '(', ')'), Some("out".to_owned()));
        assert_eq!(measurable_tail("plain", '(', ')'), None);
    }

    #[test]
    fn what_is_measured_is_what_follows_the_marker() {
        // Two curves of one node differ only after the marker.
        assert_eq!(
            measurable_tail("Voltage(node1)", '(', ')'),
            Some("node1".to_owned())
        );
        assert_eq!(
            measurable_tail("Current(node1)", '(', ')'),
            Some("node1".to_owned())
        );
    }

    #[test]
    fn a_tail_with_nothing_to_trim_is_taken_whole() {
        assert_eq!(measurable_tail("V(out", '(', ')'), Some("out".to_owned()));
    }

    #[test]
    fn the_configured_name_wins_outright() {
        let curves = [curve("V(a)"), curve("V(b)"), curve("V(c)")];

        assert_eq!(
            choose_main_curve(&curves, Some("V(b)"), "V(a)", ':', '(', ')'),
            CurveChoice::Configured(1)
        );
    }

    #[test]
    fn the_conventional_name_is_next() {
        let curves = [curve("V(a)"), curve("V(b)")];

        assert_eq!(
            choose_main_curve(&curves, Some("V(z)"), "V(b)", ':', '(', ')'),
            CurveChoice::Conventional(1)
        );
    }

    #[test]
    fn the_configured_name_is_matched_exactly_and_the_conventional_one_loosely() {
        let curves = [curve("V(OUT)")];

        // The configured name must match case; the conventional one need not.
        assert_eq!(
            choose_main_curve(&curves, Some("v(out)"), "v(out)", ':', '(', ')'),
            CurveChoice::Conventional(0)
        );
        assert_eq!(
            choose_main_curve(&curves, Some("V(OUT)"), "nothing", ':', '(', ')'),
            CurveChoice::Configured(0)
        );
    }

    #[test]
    fn the_shortest_qualified_name_is_the_third_rule() {
        let curves = [
            curve("Voltage(a_long_node)"),
            curve("Voltage(n1)"),
            curve("Voltage(medium)"),
        ];

        assert_eq!(
            choose_main_curve(&curves, None, "nothing", ':', '(', ')'),
            CurveChoice::Shortest(1)
        );
    }

    #[test]
    fn an_unqualified_name_cannot_win_the_shortest_rule_however_short() {
        let curves = [curve("x"), curve("Voltage(node)")];

        assert_eq!(
            choose_main_curve(&curves, None, "nothing", ':', '(', ')'),
            CurveChoice::Shortest(1)
        );
    }

    #[test]
    fn a_tie_on_length_keeps_the_earlier_curve() {
        let curves = [curve("V(aa)"), curve("V(bb)")];

        assert_eq!(
            choose_main_curve(&curves, None, "nothing", ':', '(', ')'),
            CurveChoice::Shortest(0)
        );
    }

    #[test]
    fn nothing_matching_still_yields_the_first_curve() {
        let curves = [curve("plain"), curve("also plain")];

        let choice = choose_main_curve(&curves, None, "nothing", ':', '(', ')');
        assert_eq!(choice, CurveChoice::First);
        assert_eq!(choice.index(), 0);
    }

    #[test]
    fn an_empty_document_still_answers() {
        assert_eq!(
            choose_main_curve(&[], Some("V(out)"), "V(out)", ':', '(', ')'),
            CurveChoice::First
        );
    }

    #[test]
    fn an_ineligible_curve_is_passed_over_by_every_rule() {
        let curves = [
            CandidateCurve {
                name: "V(out)".to_owned(),
                eligible: false,
            },
            curve("V(in)"),
        ];

        assert_eq!(
            choose_main_curve(&curves, Some("V(out)"), "V(out)", ':', '(', ')'),
            CurveChoice::Shortest(1)
        );
    }

    #[test]
    fn the_first_match_of_each_rule_is_the_one_kept() {
        let curves = [curve("V(a)"), curve("V(a)"), curve("V(a)")];

        assert_eq!(
            choose_main_curve(&curves, Some("V(a)"), "V(a)", ':', '(', ')'),
            CurveChoice::Configured(0)
        );
    }
}

mod run_mode_tests {
    use super::*;

    #[test]
    fn the_modes_come_from_their_recovered_values() {
        assert_eq!(BenchRunMode::from_value(0), BenchRunMode::AgainstMemory);
        assert_eq!(BenchRunMode::from_value(1), BenchRunMode::AgainstFile);

        for value in [2, 3, 255] {
            assert_eq!(BenchRunMode::from_value(value), BenchRunMode::Neither);
        }
    }

    #[test]
    fn only_one_mode_reads_the_runs_own_result_back() {
        assert!(BenchRunMode::AgainstFile.reads_test_file());
        assert!(!BenchRunMode::AgainstMemory.reads_test_file());
        assert!(!BenchRunMode::Neither.reads_test_file());
    }

    #[test]
    fn a_run_with_both_files_present_is_missing_nothing() {
        assert_eq!(
            missing_result_file(BenchRunMode::AgainstFile, true, true),
            None
        );
        assert_eq!(
            missing_result_file(BenchRunMode::AgainstMemory, true, false),
            None
        );
    }

    #[test]
    fn a_paired_run_distinguishes_all_three_absences() {
        assert_eq!(
            missing_result_file(BenchRunMode::AgainstFile, false, false),
            Some(MissingResultFile::Both)
        );
        assert_eq!(
            missing_result_file(BenchRunMode::AgainstFile, false, true),
            Some(MissingResultFile::Reference)
        );
        assert_eq!(
            missing_result_file(BenchRunMode::AgainstFile, true, false),
            Some(MissingResultFile::Test)
        );
    }

    #[test]
    fn a_mode_that_never_opens_the_test_file_cannot_miss_it() {
        // Both absent, but only the reference was ever looked for.
        assert_eq!(
            missing_result_file(BenchRunMode::AgainstMemory, false, false),
            Some(MissingResultFile::Reference)
        );
    }

    #[test]
    fn each_absence_says_something_different() {
        let messages = [
            MissingResultFile::Both.message(),
            MissingResultFile::Reference.message(),
            MissingResultFile::Test.message(),
        ];

        let mut seen = messages.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 3);
    }

    #[test]
    fn all_three_are_recorded_under_one_status_because_they_are_one_failure() {
        for missing in [
            MissingResultFile::Both,
            MissingResultFile::Reference,
            MissingResultFile::Test,
        ] {
            assert_eq!(missing.status_code(), MISSING_RESULT_STATUS_CODE);
        }

        // And that code is one of the comparison errors.
        assert_eq!(
            BenchOutcome::from_code(MISSING_RESULT_STATUS_CODE),
            Some(BenchOutcome::ComparisonError)
        );
    }

    #[test]
    fn the_file_level_answer_mirrors_the_curve_level_one() {
        // Same three-way shape, one level down.
        assert_eq!(
            missing_curve(false, true, true).map(MissingCurve::message),
            Some(REFERENCE_MISSING_MESSAGE)
        );
        assert_eq!(
            missing_result_file(BenchRunMode::AgainstFile, false, true)
                .map(MissingResultFile::message),
            Some(REFERENCE_RESULT_MISSING_MESSAGE)
        );
    }
}

mod report_finish_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Header(String),
        Footer(bool, String, String),
        BugList(usize),
        OpenWith(String, String),
        OpenAssociated(String),
    }

    #[derive(Debug, Default)]
    struct Run {
        passed: bool,
        failures: Vec<BugListEntry>,
        missing: Vec<String>,
        steps: Vec<Step>,
    }

    impl Run {
        fn ready() -> Self {
            Self {
                failures: vec![BugListEntry {
                    circuit: "amp.TSC".to_owned(),
                    message: "Comparison failed".to_owned(),
                }],
                ..Self::default()
            }
        }
    }

    impl ReportFinishHost for Run {
        fn start_time(&mut self) -> String {
            "09:00".to_owned()
        }

        fn end_time(&mut self) -> String {
            "09:05".to_owned()
        }

        fn duration(&mut self) -> String {
            "5 minute(s) 0 second(s)".to_owned()
        }

        fn all_passed(&mut self) -> bool {
            self.passed
        }

        fn write_header(&mut self, start_time: &str) {
            self.steps.push(Step::Header(start_time.to_owned()));
        }

        fn write_footer(&mut self, success: bool, end_time: &str, duration: &str) {
            self.steps.push(Step::Footer(
                success,
                end_time.to_owned(),
                duration.to_owned(),
            ));
        }

        fn failures(&mut self) -> Vec<BugListEntry> {
            self.failures.clone()
        }

        fn write_bug_list(&mut self, entries: &[BugListEntry]) {
            self.steps.push(Step::BugList(entries.len()));
        }

        fn file_exists(&mut self, path: &str) -> bool {
            !self.missing.iter().any(|name| path.ends_with(name))
        }

        fn open_with(&mut self, program: &str, path: &str) {
            self.steps
                .push(Step::OpenWith(program.to_owned(), path.to_owned()));
        }

        fn open_by_association(&mut self, path: &str) {
            self.steps.push(Step::OpenAssociated(path.to_owned()));
        }
    }

    #[test]
    fn the_header_and_footer_are_always_written() {
        let mut host = Run::ready();
        finish_report(&mut host, "run", true, false);

        assert!(host.steps.contains(&Step::Header("09:00".to_owned())));
        assert!(host.steps.contains(&Step::Footer(
            false,
            "09:05".to_owned(),
            "5 minute(s) 0 second(s)".to_owned()
        )));
    }

    #[test]
    fn a_filtered_report_writes_no_bug_list_because_it_would_repeat_itself() {
        let mut host = Run::ready();
        finish_report(&mut host, "run", true, false);

        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, Step::BugList(_)))
        );
    }

    #[test]
    fn an_unfiltered_report_carries_one() {
        let mut host = Run::ready();
        finish_report(&mut host, "run", false, false);

        assert!(host.steps.contains(&Step::BugList(1)));
    }

    #[test]
    fn a_run_with_no_failures_still_writes_an_empty_bug_list() {
        let mut host = Run {
            failures: Vec::new(),
            passed: true,
            ..Run::ready()
        };
        finish_report(&mut host, "run", false, false);

        assert!(host.steps.contains(&Step::BugList(0)));
    }

    #[test]
    fn each_report_is_opened_by_its_own_opener() {
        let mut host = Run::ready();

        assert_eq!(
            finish_report(&mut host, "run", true, true),
            ReportOpened::Both {
                log: "run.log".to_owned(),
                html: "run.html".to_owned(),
            }
        );
        assert!(host.steps.contains(&Step::OpenWith(
            "notepad.exe".to_owned(),
            "run.log".to_owned()
        )));
        assert!(
            host.steps
                .contains(&Step::OpenAssociated("run.html".to_owned()))
        );
    }

    #[test]
    fn both_are_opened_or_neither() {
        for missing in [".log", ".html"] {
            let mut host = Run {
                missing: vec![missing.to_owned()],
                ..Run::ready()
            };

            assert_eq!(
                finish_report(&mut host, "run", true, true),
                ReportOpened::Neither
            );
            assert!(
                !host
                    .steps
                    .iter()
                    .any(|step| matches!(step, Step::OpenWith(..) | Step::OpenAssociated(_)))
            );
        }
    }

    #[test]
    fn a_run_that_was_not_asked_to_open_anything_still_writes_its_report() {
        let mut host = Run::ready();

        assert_eq!(
            finish_report(&mut host, "run", false, false),
            ReportOpened::Neither
        );
        assert!(host.steps.contains(&Step::BugList(1)));
    }

    #[test]
    fn nothing_is_created_only_opened() {
        let mut host = Run {
            missing: vec![".log".to_owned(), ".html".to_owned()],
            ..Run::ready()
        };
        finish_report(&mut host, "run", true, true);

        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, Step::OpenWith(..)))
        );
    }
}

mod run_header_tests {
    use super::*;

    #[test]
    fn an_unset_thread_limit_reads_as_a_word_rather_than_a_number() {
        assert_eq!(core_setting(0), "Dynamic");
        assert_eq!(core_setting(-1), "Dynamic");
    }

    #[test]
    fn a_set_limit_reads_as_itself() {
        assert_eq!(core_setting(1), "1");
        assert_eq!(core_setting(16), "16");
    }

    #[test]
    fn an_unset_limit_is_not_the_same_as_one_thread() {
        assert_ne!(core_setting(0), core_setting(1));
    }

    #[test]
    fn the_test_mode_is_read_without_regard_to_case() {
        for written in ["measurement", "Measurement", "MEASUREMENT"] {
            assert!(is_measurement_mode(written), "{written}");
        }
        assert!(!is_measurement_mode("comparison"));
        assert!(!is_measurement_mode(""));
    }

    #[test]
    fn a_bench_can_be_stricter_than_the_machine() {
        assert_eq!(case_timeout(Some(60), Some(3_600)), 60);
    }

    #[test]
    fn the_machine_answers_when_the_bench_does_not() {
        assert_eq!(case_timeout(None, Some(120)), 120);
    }

    #[test]
    fn an_hour_stands_when_neither_says_anything() {
        assert_eq!(case_timeout(None, None), 3_600);
        assert_eq!(MAX_SIMULATION_TIME_DEFAULT, 3_600);
    }

    #[test]
    fn the_faster_engine_is_on_by_default() {
        // A run made without configuring anything matches most references.
        assert_eq!(MATRIX_COMPILATION_DEFAULT, 1);
    }

    #[test]
    fn nearly_half_the_header_is_about_the_machine_not_the_bench() {
        for attribute in MACHINE_ATTRIBUTES {
            assert!(
                RUN_HEADER_ATTRIBUTES.contains(&attribute),
                "{attribute} should be in the header"
            );
        }
        assert!(MACHINE_ATTRIBUTES.len() * 2 <= RUN_HEADER_ATTRIBUTES.len() + 2);
    }

    #[test]
    fn the_header_attributes_are_all_distinct() {
        let mut seen = RUN_HEADER_ATTRIBUTES.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), RUN_HEADER_ATTRIBUTES.len());
    }

    #[test]
    fn the_start_time_is_recorded_twice_in_two_forms() {
        assert!(RUN_HEADER_ATTRIBUTES.contains(&"starttime"));
        assert!(RUN_HEADER_ATTRIBUTES.contains(&"delphistarttime"));
    }

    #[test]
    fn the_report_declares_its_encoding() {
        assert!(REPORT_XML_DECLARATION.contains("UTF-8"));
        assert!(REPORT_XML_DECLARATION.contains("1.0"));
    }
}

mod bench_driver_tests {
    use super::*;

    #[test]
    fn only_a_parallel_run_shows_a_progress_list() {
        assert!(BenchExecution::Parallel.shows_progress());
        assert!(!BenchExecution::Serial.shows_progress());
        assert_eq!(BenchExecution::from_flag(true), BenchExecution::Parallel);
        assert_eq!(BenchExecution::from_flag(false), BenchExecution::Serial);
    }

    #[test]
    fn the_folder_is_checked_before_the_circuit() {
        assert_eq!(
            case_rejection(false, false),
            Some(CaseRejection::FolderMissing)
        );
        assert_eq!(
            case_rejection(true, false),
            Some(CaseRejection::CircuitMissing)
        );
        assert_eq!(case_rejection(true, true), None);
    }

    #[test]
    fn both_rejections_are_recorded_as_the_same_failure() {
        assert_eq!(
            CaseRejection::FolderMissing.status(),
            CaseRejection::CircuitMissing.status()
        );
        assert_eq!(CaseRejection::FolderMissing.status(), TestStatus::NotFound);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Reject(usize, CaseRejection),
        ProgressList,
        RunHere(usize),
        StartWorker(usize),
        Wait,
        Finish,
    }

    #[derive(Debug, Default)]
    struct Bench {
        cases: Vec<TestCase>,
        missing_folders: Vec<usize>,
        missing_circuits: Vec<usize>,
        cancel_after: Option<usize>,
        limit: usize,
        running: usize,
        checks: usize,
        steps: Vec<Step>,
    }

    impl Bench {
        fn with(count: usize) -> Self {
            Self {
                cases: (0..count)
                    .map(|index| TestCase {
                        folder: format!("f{index}"),
                        circuit: format!("c{index}"),
                    })
                    .collect(),
                ..Self::default()
            }
        }

        fn index_of(&self, case: &TestCase) -> usize {
            self.cases.iter().position(|held| held == case).unwrap_or(0)
        }
    }

    impl BenchDriverHost for Bench {
        fn cases(&mut self) -> Vec<TestCase> {
            self.cases.clone()
        }

        fn folder_exists(&mut self, case: &TestCase) -> bool {
            !self.missing_folders.contains(&self.index_of(case))
        }

        fn circuit_exists(&mut self, case: &TestCase) -> bool {
            !self.missing_circuits.contains(&self.index_of(case))
        }

        fn reject(&mut self, index: usize, rejection: CaseRejection) {
            self.steps.push(Step::Reject(index, rejection));
        }

        fn cancelled(&mut self) -> bool {
            self.checks += 1;
            self.cancel_after.is_some_and(|after| self.checks > after)
        }

        fn run_here(&mut self, index: usize) {
            self.steps.push(Step::RunHere(index));
        }

        fn start_worker(&mut self, index: usize) -> bool {
            self.running += 1;
            self.steps.push(Step::StartWorker(index));
            true
        }

        fn worker_limit(&mut self) -> usize {
            self.limit
        }

        fn workers_running(&mut self) -> usize {
            self.running
        }

        fn wait_for_a_worker(&mut self) {
            self.running = self.running.saturating_sub(1);
            self.steps.push(Step::Wait);
        }

        fn open_progress_list(&mut self) {
            self.steps.push(Step::ProgressList);
        }

        fn finish(&mut self) {
            self.steps.push(Step::Finish);
        }
    }

    #[test]
    fn every_case_is_checked_before_any_is_run() {
        let mut host = Bench {
            missing_circuits: vec![1],
            ..Bench::with(3)
        };

        run_bench(&mut host, BenchExecution::Serial);

        let rejected = host
            .steps
            .iter()
            .position(|step| matches!(step, Step::Reject(..)))
            .expect("one case is rejected");
        let first_run = host
            .steps
            .iter()
            .position(|step| matches!(step, Step::RunHere(_)))
            .expect("cases run");

        assert!(rejected < first_run);
    }

    #[test]
    fn a_rejected_case_is_not_run() {
        let mut host = Bench {
            missing_folders: vec![0],
            ..Bench::with(2)
        };

        assert_eq!(run_bench(&mut host, BenchExecution::Serial), 1);
        assert!(host.steps.contains(&Step::RunHere(1)));
        assert!(!host.steps.contains(&Step::RunHere(0)));
    }

    #[test]
    fn a_serial_run_opens_no_progress_list() {
        let mut host = Bench::with(1);
        run_bench(&mut host, BenchExecution::Serial);

        assert!(!host.steps.contains(&Step::ProgressList));
    }

    #[test]
    fn a_parallel_run_opens_one_before_starting_anything() {
        let mut host = Bench {
            limit: 4,
            ..Bench::with(2)
        };
        run_bench(&mut host, BenchExecution::Parallel);

        let list = host
            .steps
            .iter()
            .position(|step| *step == Step::ProgressList)
            .expect("a progress list opens");
        let first = host
            .steps
            .iter()
            .position(|step| matches!(step, Step::StartWorker(_)))
            .expect("workers start");
        assert!(list < first);
    }

    #[test]
    fn a_serial_run_checks_for_cancellation_between_every_case() {
        let mut host = Bench {
            cancel_after: Some(2),
            ..Bench::with(5)
        };

        let run = run_bench(&mut host, BenchExecution::Serial);

        assert!(run < 5, "the run should stop early, ran {run}");
        assert!(run >= 2);
    }

    #[test]
    fn the_report_is_finished_even_when_the_run_is_cancelled() {
        let mut host = Bench {
            cancel_after: Some(0),
            ..Bench::with(3)
        };

        run_bench(&mut host, BenchExecution::Serial);

        assert_eq!(host.steps.last(), Some(&Step::Finish));
    }

    #[test]
    fn a_parallel_run_waits_rather_than_exceeding_its_limit() {
        let mut host = Bench {
            limit: 2,
            ..Bench::with(4)
        };

        run_bench(&mut host, BenchExecution::Parallel);

        assert!(host.steps.contains(&Step::Wait));
        assert_eq!(
            host.steps
                .iter()
                .filter(|step| matches!(step, Step::StartWorker(_)))
                .count(),
            4
        );
    }

    #[test]
    fn a_limit_of_none_starts_everything_without_waiting() {
        let mut host = Bench {
            limit: 0,
            ..Bench::with(3)
        };

        run_bench(&mut host, BenchExecution::Parallel);

        assert!(!host.steps.contains(&Step::Wait));
    }

    #[test]
    fn a_bench_whose_cases_all_fail_validation_runs_nothing_but_still_reports() {
        let mut host = Bench {
            missing_folders: vec![0, 1],
            ..Bench::with(2)
        };

        assert_eq!(run_bench(&mut host, BenchExecution::Serial), 0);
        assert_eq!(
            host.steps,
            [
                Step::Reject(0, CaseRejection::FolderMissing),
                Step::Reject(1, CaseRejection::FolderMissing),
                Step::Finish,
            ]
        );
    }

    #[test]
    fn an_empty_bench_still_finishes_its_report() {
        let mut host = Bench::default();

        assert_eq!(run_bench(&mut host, BenchExecution::Parallel), 0);
        assert_eq!(host.steps.last(), Some(&Step::Finish));
    }
}
