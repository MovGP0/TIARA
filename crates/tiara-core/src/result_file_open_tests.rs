use super::*;

#[derive(Debug, Default)]
struct Window {
    mode: i32,
    corners: bool,
    root: String,
    folder: String,
    case: String,
    opened: Vec<(String, u8)>,
}

fn window(mode: i32) -> Window {
    Window {
        mode,
        root: r"D:\results".to_owned(),
        folder: "filters".to_owned(),
        case: "lowpass".to_owned(),
        ..Window::default()
    }
}

impl ResultFileHost for Window {
    fn analysis_mode(&mut self) -> i32 {
        self.mode
    }

    fn corner_test(&mut self) -> bool {
        self.corners
    }

    fn result_root(&mut self) -> String {
        self.root.clone()
    }

    fn case_folder(&mut self) -> String {
        self.folder.clone()
    }

    fn case_name(&mut self) -> String {
        self.case.clone()
    }

    fn open(&mut self, path: &str, kind: u8) {
        self.opened.push((path.to_owned(), kind));
    }
}

#[test]
fn a_case_in_a_folder_sits_under_both() {
    assert_eq!(
        result_file_path(r"D:\r", "filters", "lowpass", r"\", ".refresult.tr"),
        r"D:\r\filters\lowpass.refresult.tr"
    );
}

#[test]
fn a_case_whose_folder_is_the_separator_sits_directly_under_the_root() {
    assert_eq!(
        result_file_path(r"D:\r", r"\", "lowpass", r"\", ".refresult.tr"),
        r"D:\r\lowpass.refresult.tr"
    );
}

#[test]
fn each_analysis_names_its_own_file() {
    let expected = [(0, ".tr"), (1, ".dc"), (2, ".ac")];
    for (mode, tail) in expected {
        let mut host = window(mode);
        open_result_file(&mut host, r"\", false);

        assert!(host.opened[0].0.ends_with(tail), "{mode}");
    }
}

#[test]
fn each_analysis_is_opened_with_its_own_kind_number() {
    let expected = [(0, 6), (1, 1), (2, 8)];
    for (mode, kind) in expected {
        let mut host = window(mode);
        open_result_file(&mut host, r"\", false);

        assert_eq!(host.opened[0].1, kind, "{mode}");
    }
}

#[test]
fn the_reference_and_the_run_differ_in_exactly_one_word() {
    let mut reference = window(0);
    open_result_file(&mut reference, r"\", false);
    let mut test = window(0);
    open_result_file(&mut test, r"\", true);

    assert_eq!(
        reference.opened[0].0.replace(".refresult", ".testresult"),
        test.opened[0].0
    );
}

#[test]
fn a_corner_run_marks_its_file_and_nothing_else_changes() {
    let mut plain = window(2);
    open_result_file(&mut plain, r"\", false);
    let mut corner = Window {
        corners: true,
        ..window(2)
    };
    open_result_file(&mut corner, r"\", false);

    assert_eq!(
        plain.opened[0].0.replace(".refresult", ".corner.refresult"),
        corner.opened[0].0
    );
    assert_eq!(plain.opened[0].1, corner.opened[0].1);
}

#[test]
fn an_analysis_the_window_does_not_know_opens_nothing() {
    let mut host = window(7);

    assert!(!open_result_file(&mut host, r"\", false));
    assert!(host.opened.is_empty());
}

#[test]
fn the_whole_name_follows_from_what_is_on_screen() {
    let mut host = window(0);
    open_result_file(&mut host, r"\", true);

    assert_eq!(
        host.opened[0].0,
        r"D:\results\filters\lowpass.testresult.tr"
    );
}

#[test]
fn the_kinds_agree_with_the_ones_recovered_from_the_bench_settings() {
    assert_eq!(BenchAnalysis::from_kind(6), BenchAnalysis::Transient);
    assert_eq!(BenchAnalysis::Transient.kind_code(), 6);
    assert_eq!(
        BenchAnalysis::from_kind(8),
        BenchAnalysis::AlternatingCurrent
    );
    assert_eq!(BenchAnalysis::AlternatingCurrent.kind_code(), 8);
    assert_eq!(BenchAnalysis::DirectCurrent.kind_code(), 1);
}
