use super::*;

#[test]
fn only_a_negative_code_is_a_failure() {
    assert_eq!(ole_check(S_OK), Ok(0));
    assert_eq!(ole_check(1), Ok(1));
    assert_eq!(ole_check(i32::MAX), Ok(i32::MAX));

    assert_eq!(
        ole_check(-2_147_024_891),
        Err(ComError {
            code: -2_147_024_891
        })
    );
    assert_eq!(ole_check(-1), Err(ComError { code: -1 }));
}

#[test]
fn a_success_with_something_to_say_is_passed_through_rather_than_flattened() {
    // S_FALSE is a success; a check that compared against zero would
    // wrongly treat it as a failure.
    assert_eq!(ole_check(1), Ok(1));
    assert!(succeeded(1));
    assert!(succeeded(S_OK));
    assert!(!succeeded(-1));
}

#[test]
fn the_failure_names_the_code_it_carried() {
    assert_eq!(
        ComError {
            code: -2_147_024_891
        }
        .to_string(),
        "COM call failed with result 0x80070005"
    );
}

#[test]
fn the_two_slots_are_the_interfaces_first_two_own_methods() {
    assert_eq!(AutomationSlot::GoBack.offset(), 0x38);
    assert_eq!(AutomationSlot::GoForward.offset(), 0x40);
    assert_eq!(AutomationSlot::Navigate.offset(), 0x58);
    assert_eq!(AutomationSlot::GoBack.method_index(), 0);
    assert_eq!(AutomationSlot::GoForward.method_index(), 1);
    assert_eq!(AutomationSlot::Navigate.method_index(), 4);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Create,
    Call(AutomationSlot),
    Release,
}

#[derive(Debug, Default)]
struct Tool {
    exists: bool,
    code: HResult,
    creation_fails: bool,
    steps: Vec<Step>,
}

impl AutomationHost for Tool {
    fn created(&mut self) -> bool {
        self.exists
    }

    fn create(&mut self) {
        self.steps.push(Step::Create);
        self.exists = !self.creation_fails;
    }

    fn call(&mut self, slot: AutomationSlot) -> HResult {
        self.steps.push(Step::Call(slot));
        self.code
    }

    fn release(&mut self) {
        self.steps.push(Step::Release);
    }
}

#[test]
fn the_interface_is_created_the_first_time_it_is_wanted() {
    let mut host = Tool::default();

    assert_eq!(run_command(&mut host, AutomationSlot::GoBack), Ok(0));
    assert_eq!(
        host.steps,
        [
            Step::Create,
            Step::Call(AutomationSlot::GoBack),
            Step::Release,
        ]
    );
}

#[test]
fn a_second_command_reuses_the_interface() {
    let mut host = Tool::default();
    run_command(&mut host, AutomationSlot::GoBack).expect("it runs");
    host.steps.clear();

    run_command(&mut host, AutomationSlot::GoForward).expect("it runs");

    assert_eq!(
        host.steps,
        [Step::Call(AutomationSlot::GoForward), Step::Release]
    );
}

#[test]
fn a_creation_that_produces_nothing_is_retried_rather_than_remembered() {
    let mut host = Tool {
        creation_fails: true,
        ..Tool::default()
    };

    run_command(&mut host, AutomationSlot::GoBack).expect("it runs");
    run_command(&mut host, AutomationSlot::GoBack).expect("it runs");

    assert_eq!(
        host.steps
            .iter()
            .filter(|step| **step == Step::Create)
            .count(),
        2
    );
}

#[test]
fn the_reference_is_released_even_when_the_call_fails() {
    let mut host = Tool {
        code: -1,
        ..Tool::default()
    };

    assert_eq!(
        run_command(&mut host, AutomationSlot::GoBack),
        Err(ComError { code: -1 })
    );
    assert_eq!(host.steps.last(), Some(&Step::Release));
}

#[test]
fn the_release_happens_before_the_result_is_judged() {
    let mut host = Tool {
        code: -1,
        ..Tool::default()
    };

    let _ = run_command(&mut host, AutomationSlot::GoBack);

    let release = host
        .steps
        .iter()
        .position(|step| *step == Step::Release)
        .expect("it releases");
    let call = host
        .steps
        .iter()
        .position(|step| matches!(step, Step::Call(_)))
        .expect("it calls");
    assert!(release > call);
}

impl NavigatingHost for Tool {
    fn navigate_to(&mut self, _address: &str) -> HResult {
        self.steps.push(Step::Call(AutomationSlot::Navigate));
        self.code
    }
}

#[test]
fn navigating_acquires_calls_and_releases_like_the_other_commands() {
    let mut host = Tool::default();

    assert_eq!(navigate(&mut host, "http://example.com/"), Ok(0));
    assert_eq!(
        host.steps,
        [
            Step::Create,
            Step::Call(AutomationSlot::Navigate),
            Step::Release,
        ]
    );
}

#[test]
fn a_failed_navigation_still_releases() {
    let mut host = Tool {
        code: -1,
        ..Tool::default()
    };

    assert_eq!(
        navigate(&mut host, "http://example.com/"),
        Err(ComError { code: -1 })
    );
    assert_eq!(host.steps.last(), Some(&Step::Release));
}

#[test]
fn only_the_navigating_slot_takes_arguments() {
    assert_eq!(AutomationSlot::GoBack.argument_count(), 0);
    assert_eq!(AutomationSlot::GoForward.argument_count(), 0);
    assert_eq!(AutomationSlot::Navigate.argument_count(), 5);
}
