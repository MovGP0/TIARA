use super::{SimulationParameterSnapshot, commit_parameter_update};
use crate::{
    analysis_parameter_file::settings::SETTINGS,
    netlist_editor::{EditorCompileKind, NetlistEditorDocument, compile_request},
    netlist_viewer::{NetlistDocument, SelectionMode},
};

fn defaults() -> SimulationParameterSnapshot {
    let mut block = SimulationParameterSnapshot::default();
    for (field, setting) in block.values.iter_mut().zip(SETTINGS) {
        *field = setting.default;
    }
    block
}

fn apply(doc: &mut NetlistDocument, slot: usize, value: f64) -> Result<Option<String>, String> {
    let baseline = defaults();
    let mut accepted = baseline.clone();
    accepted.values[slot] = value;
    Ok(
        commit_parameter_update(doc, &baseline, &baseline, Some(accepted))?
            .unwrap()
            .first_changed_directive
            .map(|w| w.text),
    )
}

#[test]
fn scalar_slots_replace_only_one_live_value_and_undo_restores_the_original_selection() {
    for (slot, key, value, expected) in [
        (0, "TNOM", -20., "-20"),
        (1, "ABSTOL", 2e-10, "2e-10"),
        (3, "VNTOL", 2e-6, "2e-6"),
        (4, "RELTOL", 0.005, "0.005"),
        (6, "PIVREL", 0.002, "0.002"),
        (7, "PIVTOL", 2e-14, "2e-14"),
        (10, "ITL1", 99., "99"),
        (11, "ITL2", 33., "33"),
        (15, "ITL4", 12., "12"),
        (21, "CHGTOL", 1e-13, "1e-13"),
        (5, "GMIN", 1e-15, "1e-15"),
        (19, "TRTOL", 9., "9"),
    ] {
        let text = format!(
            "\u{feff}.OPTIONS {key}=0\r\n* .OPTIONS {key}=8\r\n.OpTions list OTHER_{key}=1 ; {key}=2\r\n* Ω\n+ {} = 3.000000, {key}=4 $ keep\r.OPTIONS {key}=5\nRλ In 0 1k\n.end",
            key.to_ascii_lowercase()
        );
        let mark = text.find("Rλ").unwrap();
        let mut doc = NetlistDocument::default();
        doc.load(text.clone());
        doc.mark_saved();
        doc.set_selection(mark..mark + 3, SelectionMode::Column);
        let before = doc.source_revision();
        let written = apply(&mut doc, slot, value).unwrap().unwrap();
        assert_eq!(doc.text, text.replacen("3.000000", expected, 1));
        assert!(written.starts_with(".OpTions list"));
        assert_eq!(&doc.text[doc.selection.clone()], "Rλ");
        assert_eq!(doc.selection_mode, SelectionMode::Column);
        assert!(doc.modified && doc.source_revision() > before);
        assert!(doc.undo());
        assert_eq!(doc.text, text);
        assert_eq!(doc.selection, mark..mark + 3);
        assert!(!doc.modified && !doc.undo());
    }
}

#[test]
fn all_parameter_insertions_keep_an_adjacent_unicode_comment_and_recompile() {
    for (slot, value, assignment) in [
        (0, -20., "TNOM=-20"),
        (1, 2e-10, "ABSTOL=2e-10"),
        (3, 2e-6, "VNTOL=2e-6"),
        (4, 0.005, "RELTOL=0.005"),
        (6, 0.002, "PIVREL=0.002"),
        (7, 2e-14, "PIVTOL=2e-14"),
        (10, 99., "ITL1=99"),
        (11, 33., "ITL2=33"),
        (15, 12., "ITL4=12"),
        (21, 1e-13, "CHGTOL=1e-13"),
        (22, 2e-9, "0 2e-9"),
        (5, 1e-15, "GMIN=1e-15"),
        (19, 9., "TRTOL=9"),
    ] {
        let card = if slot == 22 {
            ".TrAn 1n 1u"
        } else {
            ".OpTions TEMP=35"
        };
        let comment = "; Ω 😀 original comment";
        let suffix = if slot == 22 { "\r\n+ SKIPBP" } else { "" };
        let text = format!("Title Ω\r\nV1 in 0 5\nR1 in 0 1k\r{card}{comment}{suffix}\r\n.end");
        let mut owner = NetlistEditorDocument::default();
        assert!(owner.show_netlist(&text));
        let start = text.find(comment).unwrap();
        let selected = start..start + comment.len();
        owner
            .editor
            .set_selection(selected.clone(), SelectionMode::Column);
        let before = compile_request(&owner, EditorCompileKind::Compile);
        before.compile(&owner).unwrap();
        assert!(apply(&mut owner.editor, slot, value).unwrap().is_some());
        assert!(!before.is_current(&owner));
        assert_eq!(
            owner.editor.text,
            text.replace(comment, &format!(" {assignment}{comment}"))
        );
        assert_eq!(&owner.editor.text[owner.editor.selection.clone()], comment);
        assert_eq!(owner.editor.selection_mode, SelectionMode::Column);
        let compiled = compile_request(&owner, EditorCompileKind::Compile)
            .compile(&owner)
            .unwrap();
        if slot == 22 {
            let tran = compiled.analyses.requests.transient.unwrap();
            assert!(tran.startup_requested);
            assert_eq!(tran.step_ceiling, Some(value));
        } else {
            assert_eq!(
                compiled.analyses.temperatures.ambient().to_bits(),
                35_f64.to_bits()
            );
        }
        assert!(owner.editor.undo());
        assert_eq!(owner.editor.text, text);
        assert_eq!(owner.editor.selection, selected);
        assert_eq!(owner.editor.selection_mode, SelectionMode::Column);
        assert!(!owner.editor.modified && !owner.editor.can_undo());
    }
}

#[test]
fn insertion_at_the_end_of_a_selection_does_not_extend_it_or_move_a_caret() {
    let text = "Circuit\n.options TEMP=27; keep\n.end";
    let at = text.find(';').unwrap();
    for selection in [at..at, text.find("TEMP").unwrap()..at] {
        let mut document = NetlistDocument::default();
        document.load(text.to_owned());
        document.set_selection(selection.clone(), SelectionMode::Normal);
        apply(&mut document, 5, 1e-15).unwrap();
        assert_eq!(document.text, text.replace("; keep", " GMIN=1e-15; keep"));
        assert_eq!(document.selection, selection);
    }
}

#[test]
fn missing_option_is_inserted_on_first_card_and_missing_card_is_left_alone() {
    for (input, output) in [
        (".options ; foo", ".options GMIN=1e-15 ; foo"),
        (
            ".options list $ gmin=1\n+ method=gear ; hi",
            ".options list $ gmin=1\n+ method=gear GMIN=1e-15 ; hi",
        ),
        (
            ".options reltol=1m\n.options gmin=1",
            ".options reltol=1m GMIN=1e-15\n.options gmin=1",
        ),
        (
            ".control\n.OPTIONS gmin=4\n.endc\n.OPTIONS",
            ".control\n.OPTIONS gmin=4\n.endc\n.OPTIONS GMIN=1e-15",
        ),
        (
            ".subckt X a b\n.options\n.ends",
            ".subckt X a b\n.options\n.ends",
        ),
        (
            ".lib section\n.options\n.endl",
            ".lib section\n.options\n.endl",
        ),
        ("* .options gmin=1", "* .options gmin=1"),
        (".options gmin=1f", ".options gmin=1f"),
        ("", ""),
    ] {
        let mut doc = NetlistDocument::default();
        doc.load(format!("Title\n{input}\n.end\n.options"));
        let changed = apply(&mut doc, 5, 1e-15).unwrap();
        assert_eq!(doc.text, format!("Title\n{output}\n.end\n.options"));
        assert_eq!(changed.is_some(), input != output);
        assert_eq!(doc.undo(), input != output);
    }
}

#[test]
fn transient_maximum_is_fourth_and_resets_without_damaging_other_fields() {
    for (input, output) in [
        (".tran 0 1m", ".tran 0 1m 0 2e-9"),
        (".tran 1n 1m UIC", ".tran 1n 1m 0 2e-9 UIC"),
        (
            ".TRAN 1n 1m 5n; comment\n+ SKIPBP",
            ".TRAN 1n 1m 5n 2e-9; comment\n+ SKIPBP",
        ),
        (".TRAN 1n 1m 5n 8u SKIPBP", ".TRAN 1n 1m 5n 2e-9 SKIPBP"),
        (
            ".TRAN 1n 1m ; start\n+ 4n\n+ 5n $ time",
            ".TRAN 1n 1m ; start\n+ 4n\n+ 2e-9 $ time",
        ),
    ] {
        let mut doc = NetlistDocument::default();
        doc.load(format!("Title\n{input}\n.tran 1n 1m\n.end"));
        assert!(apply(&mut doc, 22, 2e-9).unwrap().is_some());
        assert_eq!(doc.text, format!("Title\n{output}\n.tran 1n 1m\n.end"));
        assert!(doc.undo());
        assert_eq!(doc.text, format!("Title\n{input}\n.tran 1n 1m\n.end"));
    }
    for (input, output) in [
        (".tran 1n 1m 4u 20n UIC", ".tran 1n 1m 4u  UIC"),
        (
            ".tran 1n 1m 0\r\n + 9n ; max\r\n+ UIC",
            ".tran 1n 1m 0\r\n  ; max\r\n+ UIC",
        ),
        (".tran 1n 1m 0\n+ 9n UIC", ".tran 1n 1m 0\n+  UIC"),
    ] {
        let mut doc = NetlistDocument::default();
        doc.load(format!("Title\n{input}\n.end"));
        let mut previous = defaults();
        previous.values[22] = 20e-9;
        commit_parameter_update(&mut doc, &previous, &defaults(), Some(defaults())).unwrap();
        assert_eq!(doc.text, format!("Title\n{output}\n.end"));
    }
}

#[test]
fn snapshot_is_accepted_in_full_but_only_the_first_change_reaches_source() {
    let mut doc = NetlistDocument::default();
    doc.load("Title\n.options gmin=1p\n.tran 1n 1m\n.end".into());
    let mut candidate = defaults();
    candidate.values[5] = 2e-12;
    candidate.values[22] = 1e-9;
    candidate.values[49] = 777.;
    candidate.text = "Keep Ω".into();
    let commit =
        commit_parameter_update(&mut doc, &defaults(), &defaults(), Some(candidate.clone()))
            .unwrap()
            .unwrap();
    assert_eq!(commit.snapshot, candidate);
    assert_eq!(
        commit.first_changed_directive.unwrap().text,
        ".tran 1n 1m 0 1e-9"
    );
    assert!(doc.text.contains("gmin=1p"));
}

#[test]
fn cancel_read_only_and_invalid_drafts_leave_history_untouched() {
    for (slot, source) in [
        (0, ".options TNOM"),
        (0, ".options TNOM={x}"),
        (0, ".options TNOM=x"),
        (0, ".options TNOM=1,"),
        (22, ".tran 1u 0"),
        (22, ".tran 1n 1m 0 2n EXTRA"),
    ] {
        let mut doc = NetlistDocument::default();
        doc.load(format!("T\n{source}\n.end"));
        let prior = doc.clone();
        assert!(apply(&mut doc, slot, 1.).is_err(), "{source}");
        assert_eq!(doc, prior);
    }
    let mut doc = NetlistDocument::default();
    doc.load("T\n.OPTIONS\n.end".into());
    assert!(apply(&mut doc, 1, f64::NAN).is_err());
    doc.read_only = true;
    let prior = doc.clone();
    assert!(
        commit_parameter_update(&mut doc, &defaults(), &defaults(), None)
            .unwrap()
            .is_none()
    );
    assert!(apply(&mut doc, 0, 10.).is_err());
    assert_eq!(doc, prior);
}

#[test]
fn equivalent_scaled_values_keep_the_original_spelling_and_history() {
    for (card, slot) in [(".tran 1u 1m 0 100n UIC", 22), (".options RELTOL=100n", 4)] {
        let mut doc = NetlistDocument::default();
        doc.load(format!("Test\n{card}\n.end"));
        let before = doc.clone();
        assert_eq!(apply(&mut doc, slot, 1e-7).unwrap(), None);
        assert_eq!(doc, before);
    }
}
