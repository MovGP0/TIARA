use super::*;
use serde_json::{Value, json};
use tiara_core::netlist_editor::NetlistEditorDocument;

const DECK: &str = "Divider\nV1 in 0 DC 0 AC 2 90\nR1 in out 2k\nR2 out 0 1k\n.end";

fn analyze(text: &str, settings: Value) -> Result<Value, Diagnostic> {
    let mut document = NetlistEditorDocument::default();
    assert!(document.show_netlist(text));
    let request: Settings = serde_json::from_value(settings).unwrap();
    let captured = AnalysisRun::capture(
        &document,
        request.command(),
        document.reset_generation,
        document.editor.text.clone(),
    )
    .unwrap();
    let (_, report) = solve(&captured, &request)?;
    Ok(serde_json::to_value(report).unwrap())
}

#[test]
fn each_menu_command_compiles_before_offering_settings() {
    for kind in ["acMultisine", "acVectorDiagram", "acTimeFunction"] {
        let report = analyze(DECK, json!({"kind":kind})).unwrap();
        assert_eq!(report["kind"], kind);
        assert!(report["result"].is_null());
        let error = analyze("Broken\nR1 a 0\n.end", json!({"kind":kind})).unwrap_err();
        assert!(error.bytes.start > 0);
    }
}

#[test]
fn phase_and_time_samples_follow_the_edited_divider_and_ac_angle() {
    for (text, gain) in [(DECK.to_owned(), 1. / 3.), (DECK.replace("2k", "1k"), 0.5)] {
        let report = analyze(&text, json!({"kind":"acVectorDiagram", "frequency":"1k"})).unwrap();
        let vector = &report["result"]["vectors"][1];
        assert_eq!(vector["name"], "V(out)");
        let peak = 2. * gain;
        assert!((vector["imaginary"].as_f64().unwrap() - peak).abs() < 1e-10);
        assert!(vector["real"].as_f64().unwrap().abs() < 1e-10);
        let wave = analyze(
            &text,
            json!({"kind":"acTimeFunction", "frequency":"1k", "cycles":2}),
        )
        .unwrap();
        let rows = wave["result"]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 257);
        assert!(rows[0][2].as_f64().unwrap().abs() < 1e-10);
        assert!((rows[32][2].as_f64().unwrap() + peak).abs() < 1e-10);
        assert!((rows[256][0].as_f64().unwrap() - 0.002).abs() < 1e-14);
        assert_eq!(rows[0][2], rows[256][2]);
    }
}

#[test]
fn multisine_uses_the_captured_source_and_measured_gain() {
    let setup = analyze(DECK, json!({"kind":"acMultisine"})).unwrap();
    assert_eq!(setup["sources"], json!(["V1"]));
    assert_eq!(setup["nodes"], json!(["in", "out"]));
    for (text, gain) in [(DECK.to_owned(), 1. / 3.), (DECK.replace("2k", "1k"), 0.5)] {
        let response = analyze(
            &text,
            json!({"kind":"acMultisine", "source":"V1", "output":"out"}),
        )
        .unwrap();
        let rows = response["result"]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        for (index, row) in (1..=4).zip(rows) {
            let expected = f64::from(index) * 1000.;
            assert!((row[0].as_f64().unwrap() - expected).abs() < 1e-8);
            assert!((row[1].as_f64().unwrap() - gain).abs() < 1e-8);
            assert!(row[2].as_f64().unwrap().abs() < 1e-6);
        }
    }
}

#[test]
fn unsupported_drives_invalid_frequencies_and_incoherent_tones_are_refused() {
    for request in [
        json!({"kind":"acMultisine", "source":"V2", "output":"out"}),
        json!({"kind":"acMultisine", "source":"V1", "output":"missing"}),
        json!({"kind":"acMultisine", "source":"V1", "output":"out", "endFrequency":"3.1k"}),
        json!({"kind":"acVectorDiagram", "frequency":"0"}),
        json!({"kind":"acTimeFunction", "frequency":"1k", "cycles":101}),
    ] {
        assert!(analyze(DECK, request).is_err());
    }
    for unavailable in [
        "Passive\nR1 a 0 1k",
        "Options\nV1 a 0 1\nR1 a 0 1k\n.options reltol=0.01",
    ] {
        assert!(analyze(unavailable, json!({"kind":"acMultisine"})).is_err());
    }
}
