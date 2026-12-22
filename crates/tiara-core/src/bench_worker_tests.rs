use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Run,
    Reports,
    Release,
    ThroughThread,
    Direct,
    Progress(ProgressUpdate),
}

#[derive(Debug, Default)]
struct Worker {
    produced: bool,
    closing: bool,
    steps: Vec<Step>,
}

impl BenchWorkerHost for Worker {
    fn run_analysis(&mut self, _assignment: &WorkerAssignment) -> bool {
        self.steps.push(Step::Run);
        self.produced
    }

    fn write_corner_reports(&mut self, _assignment: &WorkerAssignment) {
        self.steps.push(Step::Reports);
    }

    fn release_result(&mut self) {
        self.steps.push(Step::Release);
    }

    fn owner_closing(&mut self) -> bool {
        self.closing
    }

    fn through_interface_thread(&mut self) {
        self.steps.push(Step::ThroughThread);
    }

    fn directly(&mut self) {
        self.steps.push(Step::Direct);
    }

    fn show_progress(&mut self, update: &ProgressUpdate) {
        self.steps.push(Step::Progress(update.clone()));
    }
}

#[test]
fn a_run_that_produces_something_writes_its_reports_and_releases() {
    let mut host = Worker {
        produced: true,
        ..Worker::default()
    };

    assert!(run_test_case(&mut host, &WorkerAssignment::default()));
    assert_eq!(host.steps, [Step::Run, Step::Reports, Step::Release]);
}

#[test]
fn a_run_that_produces_nothing_writes_no_reports() {
    let mut host = Worker::default();

    assert!(!run_test_case(&mut host, &WorkerAssignment::default()));
    assert_eq!(host.steps, [Step::Run]);
}

#[test]
fn an_ordinary_completion_goes_through_the_interface_thread() {
    let mut host = Worker::default();

    assert_eq!(
        report_completion(&mut host),
        CompletionRoute::ThroughInterfaceThread
    );
    assert_eq!(host.steps, [Step::ThroughThread]);
}

#[test]
fn a_closing_owner_is_told_directly_because_it_is_waiting_for_this_worker() {
    let mut host = Worker {
        closing: true,
        ..Worker::default()
    };

    assert_eq!(report_completion(&mut host), CompletionRoute::Directly);
    assert_eq!(host.steps, [Step::Direct]);
}

#[test]
fn the_route_is_decided_by_one_thing_only() {
    assert_eq!(
        completion_route(false),
        CompletionRoute::ThroughInterfaceThread
    );
    assert_eq!(completion_route(true), CompletionRoute::Directly);
}

#[test]
fn progress_always_goes_through_the_interface_thread() {
    // Even while the owner is closing, which completion would not.
    let mut host = Worker {
        closing: true,
        ..Worker::default()
    };

    post_progress(&mut host, ProgressField::First, "step 1", true, false);

    assert_eq!(
        host.steps,
        [Step::Progress(ProgressUpdate {
            field: ProgressField::First,
            text: "step 1".to_owned(),
            leading_flag: true,
            trailing_flag: false,
        })]
    );
}

#[test]
fn the_two_fields_are_updated_independently() {
    let mut host = Worker::default();

    post_progress(&mut host, ProgressField::First, "a", false, false);
    post_progress(&mut host, ProgressField::Second, "b", false, false);

    let fields: Vec<_> = host
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::Progress(update) => Some(update.field),
            _ => None,
        })
        .collect();
    assert_eq!(fields, [ProgressField::First, ProgressField::Second]);
}

#[test]
fn both_fields_carry_the_same_pair_of_flags() {
    let mut host = Worker::default();

    for field in [ProgressField::First, ProgressField::Second] {
        post_progress(&mut host, field, "x", true, true);
    }

    for step in &host.steps {
        let Step::Progress(update) = step else {
            continue;
        };
        assert!(update.leading_flag);
        assert!(update.trailing_flag);
    }
}
