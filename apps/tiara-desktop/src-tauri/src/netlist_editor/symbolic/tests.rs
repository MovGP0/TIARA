use super::{AnalysisRun, Diagnostic, Report, Settings, solve};
use serde_json::json;
use tiara_core::netlist_editor::NetlistEditorDocument;

const DECK: &str = "Filter\nV1 In 0 DC 6 AC 3 90\nR1 In Out 1k\nR2 OUT 0 2k\nC1 Out 0 1u\n.END";

fn capture(text: &str, settings: &Settings) -> AnalysisRun {
    let mut doc = NetlistEditorDocument::default();
    doc.load("unsaved.cir".into(), text.into());
    AnalysisRun::capture(&doc, settings.command(), doc.reset_generation, text.into()).unwrap()
}

fn analyze(text: &str, args: serde_json::Value) -> Result<Report, Diagnostic> {
    let settings = serde_json::from_value(args).unwrap();
    let run = capture(text, &settings);
    solve(&run, &settings).map(|(_, data)| data)
}

#[test]
fn all_symbolic_commands_bind_to_the_exact_deck_and_return_their_kind() {
    for kind in [
        "dcSymbolicResult",
        "dcSemiSymbolicResult",
        "acSymbolicResult",
        "acSemiSymbolicResult",
        "acTransfer",
        "acSemiSymbolicTransfer",
        "polesAndZeros",
        "semiSymbolicTransient",
    ] {
        let report = analyze(DECK, json!({"kind":kind})).unwrap();
        assert_eq!(report.nodes, ["In", "Out"]);
        assert_eq!(report.node, "Out");
        assert_eq!(serde_json::to_value(&report).unwrap()["kind"], kind);
        assert!(report.expression.contains("Out"));
        let symbolic = matches!(kind, "dcSymbolicResult" | "acSymbolicResult" | "acTransfer");
        assert_eq!(report.expression.contains("R1"), symbolic);
        if kind.starts_with("dc") {
            assert!(report.expression.contains("V1"));
            assert!(report.text.contains("4 V"));
            assert!(!report.expression.contains("C1"));
        } else if kind.ends_with("Result") {
            assert!(report.expression.contains("V1"));
            assert!((report.drives[0].magnitude - 3.).abs() < 1e-10);
            assert!((report.drives[0].degrees - 90.).abs() < 1e-10);
        } else if kind == "semiSymbolicTransient" {
            assert!(report.expression.contains("exp("));
            assert!(report.text.contains("zero initial energy"));
        } else {
            assert_eq!(report.source.as_deref(), Some("V1"));
            assert!(report.expression.starts_with("V(Out) / V1 = "));
            assert!(report.drives.is_empty());
        }
    }
}

#[test]
fn high_pass_pole_and_origin_zero_follow_the_edited_resistance() {
    for ohms in [1000., 2000.] {
        let text = format!("High pass\nV1 In 0 2\nC1 In Out 1u\nR1 Out 0 {ohms}\n.END");
        let roots = analyze(&text, json!({"kind":"polesAndZeros"}))
            .unwrap()
            .roots
            .unwrap();
        assert_eq!(roots.zeros.len(), 1);
        assert_eq!(roots.poles.len(), 1);
        assert!(roots.zeros[0][0].hypot(roots.zeros[0][1]) < 1e-10);
        assert!((roots.poles[0][0] + 1. / (ohms * 1e-6)).abs() < 1e-8);
        assert!(roots.poles[0][1].abs() < 1e-10);
    }
}

#[test]
fn transfer_choices_are_case_insensitive_but_not_silently_substituted() {
    let text = "Pair\nV1 In 0 1\nR1 In Out 2k\nI2 0 Out 1m\n.END";
    let result = analyze(
        text,
        json!({"kind":"acTransfer","node":"OUT","source":"i2"}),
    )
    .unwrap();
    assert!(result.expression.starts_with("V(Out) / I2 = "));
    assert!(result.expression.contains("R1"));
    assert!(!result.expression.contains("V1"));
    for settings in [
        json!({"kind":"acTransfer","node":"0"}),
        json!({"kind":"acTransfer","source":"I9"}),
        json!({"kind":"dcSymbolicResult","source":"V1"}),
    ] {
        assert!(analyze(text, settings).is_err());
    }
}

#[test]
fn unsupported_cards_and_command_mismatches_cannot_return_a_partial_answer() {
    let args = json!({"kind":"acTransfer"});
    let settings = serde_json::from_value(args.clone()).unwrap();
    let run = capture(DECK, &settings);
    let other = serde_json::from_value(json!({"kind":"acSymbolicResult"})).unwrap();
    assert!(solve(&run, &other).is_err());
    for (line, token) in [("G1 Out 0 In 0 1", "G1"), ("R3 Out 0 badvalue", "badvalue")] {
        let text = DECK.replace(".END", &format!("{line}\n.END"));
        let problem = analyze(&text, args.clone()).unwrap_err();
        assert_eq!(&text[problem.bytes], token);
    }
    let wave = DECK.replace("DC 6 AC 3 90", "PULSE(0 1 1u 1n 1n 1u 2u)");
    assert!(analyze(&wave, json!({"kind":"semiSymbolicTransient"})).is_err());
}
