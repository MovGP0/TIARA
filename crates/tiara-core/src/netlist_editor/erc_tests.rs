use super::*;
use crate::netlist_editor::{NetlistEditorDocument, compile_request};

fn request(source: &str) -> EditorCompileRequest {
    let mut doc = NetlistEditorDocument::default();
    doc.show_netlist(source);
    compile_request(&doc, EditorCompileKind::ElectricalRulesCheck)
}

#[test]
fn connections_follow_only_device_terminals() {
    for source in [
        "Divider\nV1 IN 0 DC 10\nR1 in OUT 1k\nR2 out 0 1k\n.op\n.end",
        "Transconductance\nG1 out 0 ctrl ctrl 0.1\nR1 out 0 1k\n.end",
        "Single reference\nR1 a 0 1k\nR2 a b 2k\nR3 b a 3k\n.end",
    ] {
        let report = request(source)
            .check_rules(ElectricalRulesSettings::built_in_defaults().rules)
            .unwrap();
        assert!(report.findings.is_empty(), "{report:?}");
        assert!(report.summary.ends_with("0 errors, 0 warnings"));
    }
}

#[test]
fn singleton_targets_are_original_tokens_including_continuations() {
    let source = "Test \u{1f600}\r\nV1 a 0 5\r\nR1 a\r\n+ b 1k\nR2 c 0 1k\n.end";
    let run = request(source);
    let report = run.check_rules(ErcOptions::default()).unwrap();
    assert_eq!(report.findings.len(), 4);
    for (row, pin, node) in [(0, "R1.2", "b"), (2, "R2.1", "c")] {
        assert_eq!(
            report.findings[row].message,
            format!("Floating node: {node}")
        );
        let issue = &report.findings[row + 1];
        assert!(issue.message.ends_with(pin));
        assert_eq!(issue.targets, report.findings[row].targets);
        assert_eq!(&source[issue.targets[0].clone()], node);
    }
    let quiet = ErcOptions {
        warn_unconnected_pins: false,
        ..ErcOptions::default()
    };
    assert_eq!(run.check_rules(quiet).unwrap().findings.len(), 2);
}

#[test]
fn pair_rule_selects_both_terminal_spellings_and_can_be_disabled() {
    let source = "Pair\nV1 Mixed 0 1\nR1 mixed 0 1k\n.end";
    let run = request(source);
    let mut rules = ErcOptions::default();
    rules.matrix.set_symmetric(4, 4, ErcRule::Error);
    let report = run.check_rules(rules.clone()).unwrap();
    assert_eq!(report.findings.len(), 1);
    let issue = &report.findings[0];
    assert_eq!(issue.severity, "error");
    assert_eq!(&source[issue.targets[0].clone()], "Mixed");
    assert_eq!(&source[issue.targets[1].clone()], "mixed");
    rules.apply_rules = false;
    assert!(run.check_rules(rules).unwrap().findings.is_empty());
}

#[test]
fn missing_reference_is_located_but_compile_failure_supersedes_erc() {
    let source = "No ground\nV1 a b 5\nR1 a b 1k\n.end";
    let report = request(source).check_rules(ErcOptions::default()).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].message, "Missing reference node 0.");
    assert_eq!(&source[report.findings[0].targets[0].clone()], "a");
    let source = "Duplicate\nR1 a 0 10\nr1 x 0 1k\n.end";
    let mut run = request(source);
    let err = run.check_rules(ErcOptions::default()).unwrap_err();
    assert_eq!(&source[err.bytes], "r1");
    run.kind = EditorCompileKind::Compile;
    assert!(
        run.check_rules(ErcOptions::default())
            .unwrap_err()
            .message
            .contains("ERC")
    );
}

#[test]
fn high_fanout_is_checked_without_unbounded_pair_output() {
    let mut source = String::from("Rail\n");
    for i in 0..100 {
        use std::fmt::Write as _;
        writeln!(source, "R{i} a 0 1k").unwrap();
    }
    source.push_str(".end");
    let run = request(&source);
    let mut rules = ErcOptions::default();
    assert!(run.check_rules(rules.clone()).unwrap().findings.is_empty());
    rules.matrix.set_symmetric(4, 4, ErcRule::Warning);
    assert!(run.check_rules(rules).unwrap_err().message.contains("4096"));
}
