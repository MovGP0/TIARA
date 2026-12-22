use super::*;

#[derive(Debug, Default)]
struct Starter {
    busy: Vec<(u32, Option<(u32, u32)>)>,
    created: Option<(String, String)>,
    flag: Option<bool>,
    started: usize,
    order: Vec<&'static str>,
}

impl TestBenchStartHost for Starter {
    fn begin_busy(&mut self, token: u32, arguments: (u32, u32)) {
        self.busy.push((token, Some(arguments)));
        self.order.push("begin");
    }

    fn end_busy(&mut self, token: u32) {
        self.busy.push((token, None));
        self.order.push("end");
    }

    fn now_stamp(&self) -> String {
        "20260918120000".to_owned()
    }

    fn create_run(&mut self, stamp: &str, file_name: &str) {
        self.created = Some((stamp.to_owned(), file_name.to_owned()));
        self.order.push("create");
    }

    fn set_run_flag(&mut self, flag: bool) {
        self.flag = Some(flag);
        self.order.push("flag");
    }

    fn start_run(&mut self) {
        self.started += 1;
        self.order.push("start");
    }
}

#[derive(Debug, Default)]
struct Runner {
    said: Vec<String>,
    loaded: Vec<String>,
    started: Vec<(String, bool)>,
    order: Vec<&'static str>,
}

impl TestBenchRunHost for Runner {
    fn initialise(&mut self) {
        self.order.push("initialise");
    }

    fn log(&mut self, message: &str) {
        self.said.push(message.to_owned());
        self.order.push("log");
    }

    fn load(&mut self, file_name: &str) {
        self.loaded.push(file_name.to_owned());
        self.order.push("load");
    }

    fn after_load(&mut self) {
        self.order.push("after_load");
    }

    fn show(&mut self) {
        self.order.push("show");
    }

    fn start(&mut self, file_name: &str, flag: bool) {
        self.started.push((file_name.to_owned(), flag));
        self.order.push("start");
    }
}

#[test]
fn the_run_is_stamped_with_the_time_it_was_made() {
    let mut host = Starter::default();
    start_test_bench(&mut host, "bench.tsc", true);

    assert_eq!(
        host.created,
        Some(("20260918120000".to_owned(), "bench.tsc".to_owned()))
    );
}

#[test]
fn the_stamp_format_sorts_as_text_in_the_order_runs_happened() {
    // Year first and nothing between, so a plain string comparison works.
    assert!(RUN_STAMP_FORMAT.starts_with("yyyy"));
    assert!(!RUN_STAMP_FORMAT.contains('-'));
    assert!(!RUN_STAMP_FORMAT.contains(':'));
}

#[test]
fn the_flag_is_set_after_the_run_is_made_and_before_it_starts() {
    let mut host = Starter::default();
    start_test_bench(&mut host, "bench.tsc", false);

    assert_eq!(host.order, ["begin", "create", "flag", "start", "end"]);
    assert_eq!(host.flag, Some(false));
}

#[test]
fn the_busy_indicator_covers_the_making_rather_than_the_running() {
    let mut host = Starter::default();
    start_test_bench(&mut host, "bench.tsc", true);

    assert_eq!(host.order.first(), Some(&"begin"));
    assert_eq!(host.order.last(), Some(&"end"));
    assert_eq!(host.started, 1);
}

#[test]
fn the_same_token_raises_and_lowers_it() {
    let mut host = Starter::default();
    start_test_bench(&mut host, "bench.tsc", true);

    assert_eq!(host.busy[0].0, host.busy[1].0);
    assert_eq!(host.busy[0].1, Some(BUSY_ARGUMENTS));
    assert_eq!(host.busy[1].1, None);
}

#[test]
fn a_run_goes_through_every_step_in_order() {
    let mut host = Runner::default();
    run_test_bench(&mut host, "bench.tsc", true);

    assert_eq!(
        host.order,
        [
            "initialise",
            "log",
            "log",
            "load",
            "log",
            "after_load",
            "show",
            "log",
            "start",
            "log"
        ]
    );
}

#[test]
fn every_recovered_message_is_said_exactly_once() {
    let mut host = Runner::default();
    run_test_bench(&mut host, "bench.tsc", true);

    for message in [INIT_DONE, LOAD_DONE, BEFORE_START, AFTER_START] {
        assert_eq!(
            host.said.iter().filter(|said| *said == message).count(),
            1,
            "{message}"
        );
    }
}

#[test]
fn the_file_name_is_said_before_it_is_read() {
    let mut host = Runner::default();
    run_test_bench(&mut host, "bench.tsc", true);

    assert_eq!(host.said[1], "RunTestbench: file name: bench.tsc");
    assert_eq!(host.loaded, ["bench.tsc"]);
}

#[test]
fn the_start_is_bracketed_so_a_log_can_stop_inside_it() {
    let mut host = Runner::default();
    run_test_bench(&mut host, "bench.tsc", true);
    let before = host
        .said
        .iter()
        .position(|said| said == BEFORE_START)
        .expect("said before starting");
    let after = host
        .said
        .iter()
        .position(|said| said == AFTER_START)
        .expect("said after starting");

    assert_eq!(after, before + 1);
}

#[test]
fn the_flag_is_carried_through_to_the_start_unchanged() {
    for flag in [true, false] {
        let mut host = Runner::default();
        run_test_bench(&mut host, "bench.tsc", flag);

        assert_eq!(host.started, [("bench.tsc".to_owned(), flag)]);
    }
}

#[test]
fn nothing_is_checked_along_the_way() {
    // An empty name is read and started like any other.
    let mut host = Runner::default();
    run_test_bench(&mut host, "", true);

    assert_eq!(host.loaded, [""]);
    assert_eq!(host.started.len(), 1);
}
