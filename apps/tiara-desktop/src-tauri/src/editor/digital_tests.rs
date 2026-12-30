use super::*;
use crate::{AnalysisRequest, Edit, PulseDraft, PulseRow};
use tiara_circuit::component_registry::{Entry, Group, Registry, Source};
use tiara_circuit::ddb_device::Facing;
use tiara_circuit::pulse_level::PulseLevel::{self, DontCare, High, HighImpedance, Low};
use tiara_circuit::schematic_document::{Pin, Point, WireKind};

#[path = "digital_gate_tests.rs"]
mod gates;

fn entry(id: &str, caption: &str, handler: &str, code: i32) -> Entry {
    Entry {
        id: id.into(),
        code,
        handler: handler.into(),
        source: Source::Library("Owned.dll".into()),
        icon: 0,
        icon_path: format!("gates/{caption}"),
    }
}

fn library(entries: Vec<Entry>) -> ComponentLibrary {
    ComponentLibrary::holding_registry(Registry::holding(vec![Group {
        id: "hidden".into(),
        shown: false,
        icon_path: None,
        entries,
    }]))
}

fn pins() -> Vec<Pin> {
    [
        ("A", Point::new(0, 0), Facing::Left),
        ("B", Point::new(0, 4), Facing::Left),
        ("Y", Point::new(8, 2), Facing::Right),
    ]
    .into_iter()
    .map(|(name, at, facing)| {
        let mut pin = Pin::new(name, at);
        pin.facing = facing;
        pin
    })
    .collect()
}

fn connect(editor: &mut Editor, from: Point, to: Point) {
    editor.sheet.draw_wire(from, to, WireKind::Wire);
}

fn nand(editor: &mut Editor) {
    editor.sheet.place_pinned("Nand", Point::default(), pins());
    connect(editor, Point::new(0, 0), Point::new(-2, 0));
    connect(editor, Point::new(0, 4), Point::new(-2, 4));
    connect(editor, Point::new(8, 2), Point::new(10, 2));
}

pub(in crate::editor) fn grounded_nand() -> (
    Editor,
    ComponentLibrary,
    tiara_circuit::schematic_document::Id,
) {
    let library = library(vec![entry("nand", "nand", "TNAnd2Gate", 1006)]);
    let mut editor = Editor::default();
    nand(&mut editor);
    let part = editor.sheet.document().parts()[0].id;
    for y in [0, 4] {
        editor.sheet.place_pinned(
            "GND",
            Point::new(-2, y),
            vec![Pin::new("1", Point::default())],
        );
    }
    (editor, library, part)
}

#[test]
fn instrument_timing_reads_a_gate_pin_until_the_requested_trace_limit() -> Result<(), String> {
    use crate::{InstrumentChannel, InstrumentMode, InstrumentPort, Terminal};
    use tiara_simulation::instrument::{ChannelId, Sample};

    let (mut editor, library, part) = grounded_nand();
    let job = editor.prepare_instruments(
        InstrumentMode::Digital {
            end_seconds: 1e-6,
            ideal: true,
        },
        &library,
    )?;
    let session = editor.finish_instruments(job.execute())?;
    let channel = InstrumentChannel {
        number: 0,
        port: InstrumentPort::Logic(Terminal::Pin {
            part,
            name: "Y".into(),
        }),
    };
    let instrument = editor.add_instrument(session, &[channel])?;
    let reply = editor
        .prepare_instrument_tick(session, 1_000_000)?
        .execute();
    let frame = editor.finish_instrument_tick(session, reply)?;
    assert_eq!(
        frame.sample(ChannelId {
            instrument,
            channel: 0
        }),
        Some(Sample::Digital(High))
    );
    let late = editor
        .prepare_instrument_tick(session, 1_000_001)?
        .execute();
    assert!(editor.finish_instrument_tick(session, late).is_err());
    Ok(())
}

fn snapshot(editor: &Editor) -> serde_json::Value {
    serde_json::json!({ "document": editor.snapshot(), "analysis": editor.analysis_status() })
}

mod fixture {
    include!(concat!(env!("TIARA_TEST_FIXTURES"), "/digital/symbols.rs"));
}

pub(in crate::editor) fn fixture_editor() -> Editor {
    Editor {
        symbols: fixture::symbols(),
        ..Editor::default()
    }
}

fn pulse_editor() -> Result<(Editor, u32), String> {
    let mut editor = fixture_editor();
    editor.open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc"))?;
    let id = editor
        .sheet
        .part_called("PSG0")
        .ok_or("Missing pulse source")?
        .number();
    editor.edit(Edit::Select { id: Some(id) })?;
    Ok((editor, id))
}

fn pulses() -> PulseDraft {
    let rows = [("0", false), ("300u", true), ("0.5m", false)]
        .into_iter()
        .map(|(time, high)| PulseRow {
            time: time.into(),
            level: high.into(),
        })
        .collect();
    PulseDraft {
        rows,
        repeat_from: 0,
    }
}

#[test]
fn digital_pulse_file_distinguishes_level_names_from_invalid_tokens() -> Result<(), String> {
    let (mut editor, id) = pulse_editor()?;
    let session = editor.component_properties(id)?.session;
    let input = super::super::output_path_tests::TestFile::new("psg");
    for (name, level, code) in [
        ("Low", PulseLevel::Low, 0),
        ("High", PulseLevel::High, 1),
        ("Dontcare", PulseLevel::DontCare, 2),
        ("HighZ", PulseLevel::HighImpedance, 3),
    ] {
        assert_eq!(name.parse::<PulseLevel>(), Ok(level));
        assert_eq!(level as u8, code);
        std::fs::write(&input.0, format!("header\nDefault\n{name}\n.@\n")).unwrap();
        let rows = editor.load_psg_file(&session, &input.0)?.rows;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].level, level);
    }
    for token in ["low", "HIGH", "DontCare", "Don'tcare", "Highz", "Z", "0"] {
        std::fs::write(&input.0, format!("header\nDefault\nLow\n0\n{token}\n.@\n")).unwrap();
        let error = editor.load_psg_file(&session, &input.0).unwrap_err();
        assert!(error.contains(&format!("invalid pulse level: {token}")));
    }
    Ok(())
}

#[test]
fn digital_pulse_file_writes_canonical_level_names() -> Result<(), String> {
    let (mut editor, id) = pulse_editor()?;
    let session = editor.component_properties(id)?.session;
    let rows = pulses().rows;
    let bytes = editor.prepare_psg_file(&session, &rows)?;
    let text = std::str::from_utf8(&bytes).unwrap();
    assert_eq!(
        text.lines()
            .filter(|line| matches!(*line, "Low" | "High"))
            .collect::<Vec<_>>(),
        ["Low", "High", "Low"]
    );
    for (level, expected) in [
        (PulseLevel::Low, "Low"),
        (PulseLevel::High, "High"),
        (PulseLevel::DontCare, "Dontcare"),
        (PulseLevel::HighImpedance, "HighZ"),
    ] {
        let points = ["0", "1"].map(|time| PulseRow {
            time: time.into(),
            level,
        });
        let data = editor.prepare_psg_file(&session, &points)?;
        let output = std::str::from_utf8(&data).unwrap();
        assert_eq!(output.lines().nth(3), Some(expected));
        assert_eq!(output.lines().nth(6), Some(expected));
    }
    Ok(())
}

#[test]
fn digital_pulse_file_load_preserves_the_draft_on_bad_input() -> Result<(), String> {
    let (mut editor, id) = pulse_editor()?;
    let session = editor.component_properties(id)?.session;
    let before = snapshot(&editor);
    let input = super::super::output_path_tests::TestFile::new("psg");
    let invalid = super::super::output_path_tests::TestFile::new("psg");
    assert!(editor.psg_file_paths(&session)?.0.is_none());
    assert_eq!(Editor::psg_save_name(None), "noname.psg");
    std::fs::write(
        &input.0,
        b"@ Pulse generator file\r\n\r\nDefault\r\nHigh\r\n\r\n250\xb5\r\nLow\r\n.@ end of file\r\n",
    )
    .unwrap();
    let loaded = editor.load_psg_file(&session, &input.0)?;
    assert_eq!(loaded.name, input.0.file_name().unwrap().to_string_lossy());
    assert_eq!(
        Editor::psg_save_name(editor.psg_file_paths(&session)?.0.as_deref()),
        loaded.name
    );
    assert_eq!(loaded.rows.len(), 2);
    assert_eq!(loaded.rows[0].level, High);
    assert_eq!(loaded.rows[1].level, Low);
    for (body, message) in [
        ("bad", "Default"),
        ("Default\nHigh\n1\nMiddle", "Middle"),
        ("Default\nLow\n1\nHighZZ", "HighZZ"),
        ("Default\nDontCare", "DontCare"),
        ("Default\nLow\nNaN\nHigh", "Row 2"),
        ("Default\nLow\n1\nHigh\n0.5\nLow", "Row 3"),
    ] {
        std::fs::write(&invalid.0, format!("header\n{body}\n.@ end of file\n")).unwrap();
        let error = editor.load_psg_file(&session, &invalid.0).unwrap_err();
        assert!(error.contains(message), "{error}");
        assert_eq!(editor.psg_file_paths(&session)?.0.as_ref(), Some(&input.0));
    }
    assert_eq!(snapshot(&editor), before);
    editor.apply_pulse_properties(
        &session,
        "PSG0".into(),
        "",
        &PulseDraft {
            rows: loaded.rows,
            repeat_from: 0,
        },
    )?;
    let part = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.id.number() == id)
        .unwrap();
    assert_eq!(
        part.native_pulse(),
        Some([(0.0, High), (0.00025, Low)].as_slice())
    );
    assert!(editor.load_psg_file(&session, &input.0).is_err());
    Ok(())
}

#[test]
fn digital_pulse_file_export_verifies_paths_and_preserves_circuits() -> Result<(), String> {
    use super::super::output_path_tests::TestFile;
    let mut workspace = crate::editor::Workspace::default();
    let source = TestFile::new("tsc");
    let mut file_editor = pulse_editor()?.0;
    file_editor.save(&source.0)?;
    let alias = source.alias("psg");
    let original = std::fs::read(&source.0).unwrap();
    workspace.open(&source.0)?;
    workspace.new_document(true);
    let (editor, id) = pulse_editor()?;
    *workspace.active_mut() = editor;
    let session = workspace.active_mut().component_properties(id)?.session;
    let before = snapshot(workspace.active());
    let mut rows = pulses().rows;
    rows[1].time = "-1u".into();
    assert!(
        workspace
            .active()
            .prepare_psg_file(&session, &rows)
            .is_err()
    );
    rows[1].time = "0.25m".into();
    let bytes = workspace.active().prepare_psg_file(&session, &rows)?;
    assert_eq!(
        bytes,
        b"@ Pulse generator file\n\nDefault\nLow\n\n250u\nHigh\n\n500u\nLow\n\n.@ end of file\n"
    );
    assert!(
        workspace
            .save_psg_file(&session, &source.0, &bytes)
            .is_err()
    );
    assert!(
        workspace
            .save_psg_file(&session, &alias.0, &bytes)
            .unwrap_err()
            .contains("open circuit")
    );
    assert_eq!(std::fs::read(&source.0).unwrap(), original);
    let output = TestFile::new("psg");
    let name = workspace.save_psg_file(&session, &output.0.with_extension(""), &bytes)?;
    assert_eq!(name, output.0.file_name().unwrap().to_string_lossy());
    assert_eq!(std::fs::read(&output.0).unwrap(), bytes);
    assert_eq!(
        workspace.active().psg_file_paths(&session)?.0,
        Some(output.0.clone())
    );
    let loaded = workspace.active_mut().load_psg_file(&session, &output.0)?;
    assert_eq!(
        workspace
            .active()
            .prepare_psg_file(&session, &loaded.rows)?,
        bytes
    );
    assert_eq!(snapshot(workspace.active()), before);
    workspace.active_mut().cancel_component_properties(&session);
    assert!(
        workspace
            .save_psg_file(&session, &output.0, b"late")
            .is_err()
    );
    assert_eq!(std::fs::read(&output.0).unwrap(), bytes);
    Ok(())
}

#[test]
fn coincident_converter_rows_survive_properties_psg_and_native_save() -> Result<(), String> {
    use super::super::output_path_tests::TestFile;
    for name in ["coincident-42.tsc", "coincident-44.tsc"] {
        let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
            .join("digital")
            .join(name);
        let mut editor = fixture_editor();
        editor.open(&path)?;
        let id = editor
            .sheet
            .document()
            .parts()
            .iter()
            .find(|p| p.native_pulse_sequence().is_some())
            .ok_or("missing converter source")?
            .id
            .number();
        editor.edit(Edit::Select { id: Some(id) })?;
        let source = editor.component_properties(id)?;
        let mut draft = source.digital_pulse.ok_or("pulse unavailable")?;
        assert_eq!(draft.rows.len(), 3);
        assert_eq!(draft.rows[1].time, draft.rows[2].time);
        assert_eq!(draft.rows[1].level, Low);
        assert_eq!(draft.rows[2].level, High);
        let file = TestFile::new("psg");
        let bytes = editor.prepare_psg_file(&source.session, &draft.rows)?;
        std::fs::write(&file.0, bytes).unwrap();
        assert_eq!(
            editor.load_psg_file(&source.session, &file.0)?.rows,
            draft.rows
        );
        draft.repeat_from = 1;
        assert!(
            editor
                .apply_pulse_properties(&source.session, "Input".into(), &source.part.value, &draft)
                .is_err()
        );
        assert!(!editor.snapshot().modified);
        draft.repeat_from = 0;
        draft.rows[2].level = HighImpedance;
        editor.apply_pulse_properties(
            &source.session,
            "Input".into(),
            &source.part.value,
            &draft,
        )?;
        let saved = TestFile::new("tsc");
        editor.save(&saved.0)?;
        let mut reopened = fixture_editor();
        reopened.open(&saved.0)?;
        let id = reopened
            .sheet
            .part_called("Input")
            .ok_or("source label")?
            .number();
        reopened.edit(Edit::Select { id: Some(id) })?;
        assert_eq!(
            reopened.component_properties(id)?.digital_pulse,
            Some(draft)
        );
    }
    Ok(())
}

#[test]
fn digital_pulse_properties_refuse_invalid_rows_and_stale_edits() -> Result<(), String> {
    let (mut editor, id) = pulse_editor()?;
    let original = editor.snapshot();
    let draft = editor.component_properties(id)?;
    let session = &draft.session;
    let mut invalid = pulses();
    for (index, time) in [
        (0, "1n"),
        (1, ""),
        (1, "NaN"),
        (1, "1e40"),
        (1, "-2u"),
        (1, "0.1p"),
        (2, "100u"),
        (2, "0.00030000000001"),
    ] {
        invalid.rows[index].time = time.into();
        let error = editor
            .apply_pulse_properties(session, "Renamed".into(), "", &invalid)
            .unwrap_err();
        assert!(
            error.contains(&format!("Row {}", index + 1)),
            "{time}: {error}"
        );
        invalid = pulses();
    }
    assert!(
        editor
            .apply_pulse_properties(
                session,
                "Renamed".into(),
                "",
                &PulseDraft {
                    rows: vec![],
                    repeat_from: 0
                }
            )
            .is_err()
    );
    assert!(
        editor
            .apply_pulse_properties(session, "Renamed".into(), "5", &pulses())
            .is_err()
    );
    assert_eq!(editor.snapshot().parts, original.parts);
    assert!(!editor.snapshot().can_undo);
    editor.cancel_component_properties(session);
    assert!(
        editor
            .apply_pulse_properties(session, "Renamed".into(), "", &pulses())
            .is_err()
    );
    let pending = editor.component_properties(id)?;
    editor.edit(Edit::Select { id: None })?;
    assert!(
        editor
            .apply_pulse_properties(&pending.session, "Renamed".into(), "", &pulses())
            .is_err()
    );
    assert_eq!(editor.snapshot().parts, original.parts);
    Ok(())
}

#[test]
fn digital_pulse_properties_round_trip_without_an_installed_library() -> Result<(), String> {
    let (mut editor, id) = pulse_editor()?;
    let pending = editor.component_properties(id)?;
    let original = pending.digital_pulse.ok_or("Missing rows")?;
    assert_eq!(original.rows.len(), 2);
    let unchanged =
        editor.apply_pulse_properties(&pending.session, pending.part.label, "", &original)?;
    assert!(!unchanged.can_undo);
    let session = editor.component_properties(id)?.session;
    let updated = editor.apply_pulse_properties(&session, "DriveB".into(), "", &pulses())?;
    assert!(updated.modified);
    assert_eq!(editor.edit(Edit::Undo {})?.parts, unchanged.parts);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, updated.parts);
    let file = super::super::output_path_tests::TestFile::new("tsc");
    editor.save(&file.0)?;
    let mut reopened = fixture_editor();
    let saved = reopened.open(&file.0)?;
    assert_eq!(saved.parts, updated.parts);
    let new_id = reopened
        .sheet
        .part_called("DriveB")
        .ok_or("Missing renamed source")?
        .number();
    reopened.edit(Edit::Select { id: Some(new_id) })?;
    let saved = reopened.component_properties(new_id)?;
    let rows = saved.digital_pulse.ok_or("Missing saved rows")?;
    assert_eq!(rows.rows.len(), 3);
    let accepted = reopened.apply_pulse_properties(&saved.session, saved.part.label, "", &rows)?;
    assert!(!accepted.modified);
    assert!(!accepted.can_undo);
    Ok(())
}

#[test]
fn digital_pulse_repeat_persists_and_can_be_disabled_without_editing_rows() -> Result<(), String> {
    let (mut editor, id) = pulse_editor()?;
    let pending = editor.component_properties(id)?;
    let mut sequence = pulses();
    for index in [3, 4, u32::MAX] {
        sequence.repeat_from = index;
        let error = editor
            .apply_pulse_properties(&pending.session, "Wrong".into(), "", &sequence)
            .unwrap_err();
        assert!(error.contains("Repeat from"));
        assert!(!editor.snapshot().can_undo);
    }
    sequence.repeat_from = 2;
    editor.apply_pulse_properties(&pending.session, "Drive".into(), "", &sequence)?;
    let output = super::super::output_path_tests::TestFile::new("tsc");
    editor.save(&output.0)?;
    let mut reopened = fixture_editor();
    reopened.open(&output.0)?;
    let id = reopened.sheet.part_called("Drive").unwrap().number();
    reopened.edit(Edit::Select { id: Some(id) })?;
    let saved = reopened.component_properties(id)?;
    let mut draft = saved.digital_pulse.unwrap();
    assert_eq!(draft.repeat_from, 2);
    let bytes = reopened.prepare_psg_file(&saved.session, &draft.rows)?;
    draft.repeat_from = 0;
    reopened.apply_pulse_properties(&saved.session, saved.part.label, "", &draft)?;
    assert!(reopened.snapshot().modified);
    let disabled = reopened.component_properties(id)?;
    assert_eq!(disabled.digital_pulse.as_ref(), Some(&draft));
    assert_eq!(
        reopened.prepare_psg_file(&disabled.session, &draft.rows)?,
        bytes
    );
    reopened.edit(Edit::Undo {})?;
    assert_eq!(
        reopened
            .component_properties(id)?
            .digital_pulse
            .unwrap()
            .repeat_from,
        2
    );
    Ok(())
}

#[test]
fn digital_signed_repeat_plays_once_until_a_positive_row_is_chosen() -> Result<(), String> {
    let mut source = fixture_editor();
    source.open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/feedback.tsc"))?;
    let id = source
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.native_pulse().is_some_and(|rows| rows.len() == 17))
        .ok_or("Missing one-shot source")?
        .id
        .number();
    source.edit(Edit::Select { id: Some(id) })?;
    let pending = source.component_properties(id)?;
    let mut draft = pending
        .digital_pulse
        .ok_or("Missing signed repeat source")?;
    assert_eq!(draft.repeat_from, 0);
    let bytes = source.prepare_psg_file(&pending.session, &draft.rows)?;
    let input = super::super::output_path_tests::TestFile::new("psg");
    std::fs::write(&input.0, bytes).unwrap();
    // Isolate this source from the feedback loop in the half adder.
    let (mut editor, id) = pulse_editor()?;
    let session = editor.component_properties(id)?.session;
    draft.rows = editor.load_psg_file(&session, &input.0)?.rows;
    editor.apply_pulse_properties(&session, "Drive".into(), "", &draft)?;
    let once = timing::analyze(editor.sheet.document(), &|_| None, 3.0, true)?;
    let net = once
        .lanes
        .iter()
        .find(|lane| lane.name == "Input_B")
        .unwrap()
        .net;
    let edges = &once.nets[&net];
    assert_eq!(edges.len(), 16);
    assert_eq!(edges.last().unwrap().at_ps, 1_500_000_000_000);
    assert_eq!(edges.last().unwrap().level, High);
    let session = editor.component_properties(id)?.session;
    draft.repeat_from = 6;
    editor.apply_pulse_properties(&session, "Drive".into(), "", &draft)?;
    let repeated = timing::analyze(editor.sheet.document(), &|_| None, 3.0, true)?;
    assert!(repeated.nets[&net].len() > edges.len());
    Ok(())
}

#[test]
fn digital_pulse_repeat_runs_across_pages_and_stops_at_manual_input() -> Result<(), String> {
    let library = ComponentLibrary::at(None);
    let (mut editor, id) = pulse_editor()?;
    let pending = editor.component_properties(id)?;
    let mut draft = pulses();
    draft.rows.insert(
        1,
        PulseRow {
            time: "0".into(),
            level: High,
        },
    );
    draft.rows[2].level = Low;
    draft.rows[3].level = High;
    draft.repeat_from = 2;
    editor.apply_pulse_properties(&pending.session, "InputB".into(), "", &draft)?;
    let result = timing::analyze(editor.sheet.document(), &|_| None, 0.001, false)?;
    let net = result
        .lanes
        .iter()
        .find(|lane| lane.name == "Input_B")
        .unwrap()
        .net;
    assert_eq!(
        result.nets[&net]
            .iter()
            .map(|edge| (edge.at_ps, edge.level))
            .collect::<Vec<_>>(),
        [
            (0, High),
            (300_000_000, Low),
            (500_000_000, High),
            (800_000_000, Low),
            (1_000_000_000, High)
        ]
    );
    let owner = editor.interactive_owner();
    let first = editor.digital_step_page(&library, &owner, &Waveforms::new(), 0)?;
    let start = first.next_ps.ok_or("Missing repeat continuation")?;
    let second = editor.digital_step_page(&library, &owner, &Waveforms::new(), start)?;
    assert!(second.next_ps.is_some_and(|tick| tick > start));
    let held = second
        .nodes
        .iter()
        .find(|node| node.net == net)
        .unwrap()
        .edges[0];
    let edit = Transition {
        at_ps: start + 1,
        level: PulseLevel::from(held.level != High),
    };
    let changes = Waveforms::from([(net, vec![edit])]);
    let manual = editor.digital_step_page(&library, &owner, &changes, start + 1)?;
    assert!(manual.next_ps.is_none());
    assert_eq!(
        manual
            .nodes
            .iter()
            .find(|node| node.net == net)
            .unwrap()
            .edges,
        [edit]
    );
    assert!(
        editor
            .digital_step_page(&library, &owner, &changes, u64::MAX)
            .is_err()
    );
    Ok(())
}

#[test]
fn digital_four_states_round_trip_from_psg_through_tsc_and_tdr() -> Result<(), String> {
    use super::super::output_path_tests::TestFile;
    let (mut editor, id) = pulse_editor()?;
    let session = editor.component_properties(id)?.session;
    let input = TestFile::new("psg");
    std::fs::write(
        &input.0,
        "header\nDefault\nHighZ\n100u\nDontcare\n300u\nHigh\n500u\nLow\n.@\n",
    )
    .unwrap();
    let loaded = editor.load_psg_file(&session, &input.0)?;
    let draft = PulseDraft {
        rows: loaded.rows,
        repeat_from: 0,
    };
    let expected = [HighImpedance, DontCare, High, Low];
    assert_eq!(
        draft.rows.iter().map(|row| row.level).collect::<Vec<_>>(),
        expected
    );
    let serialized = serde_json::to_value(&draft).unwrap();
    assert_eq!(serialized["rows"][0]["level"], "highImpedance");
    assert_eq!(serialized["rows"][1]["level"], "dontCare");
    editor.apply_pulse_properties(&session, "DriveB".into(), "", &draft)?;
    let circuit = TestFile::new("tsc");
    editor.save(&circuit.0)?;
    let mut workspace = crate::Workspace::default();
    *workspace.active_mut() = fixture_editor();
    workspace.active_mut().open(&circuit.0)?;
    let reopened = workspace.active_mut();
    let id = reopened.sheet.part_called("DriveB").unwrap().number();
    reopened.edit(Edit::Select { id: Some(id) })?;
    let saved = reopened.component_properties(id)?;
    let rows = saved.digital_pulse.unwrap().rows;
    let exported = reopened.prepare_psg_file(&saved.session, &rows)?;
    std::fs::write(&input.0, exported).unwrap();
    assert_eq!(reopened.load_psg_file(&saved.session, &input.0)?.rows, rows);
    let library = ComponentLibrary::at(None);
    let owner = reopened.interactive_owner();
    let page = reopened.digital_step_page(&library, &owner, &Waveforms::new(), 0)?;
    let node = page
        .nodes
        .iter()
        .find(|node| node.name == "Input_B")
        .unwrap();
    assert_eq!(
        node.edges.iter().map(|edge| edge.level).collect::<Vec<_>>(),
        expected
    );
    let manual = Waveforms::from([(
        node.net,
        vec![
            Transition {
                at_ps: 1,
                level: DontCare,
            },
            Transition {
                at_ps: 2,
                level: HighImpedance,
            },
        ],
    )]);
    let overridden = reopened.digital_step_page(&library, &owner, &manual, 1)?;
    let node = overridden
        .nodes
        .iter()
        .find(|node| node.name == "Input_B")
        .unwrap();
    assert_eq!(node.edges, manual[&node.net]);
    let (prepared, pages) = reopened
        .prepare_digital_timing(&library, "1m", false)?
        .execute()?;
    let run = reopened
        .finish_result_archive(&prepared, pages)?
        .result
        .unwrap();
    let output = TestFile::new("tdr");
    let pending = reopened.prepare_result_archive_save(&run.id)?;
    workspace.finish_result_archive_save(&pending, &output.0)?;
    let mut results = fixture_editor();
    let (archive, pages) = results.prepare_result_archive().read(output.0.clone())?;
    let shown = results
        .finish_result_archive(&archive, pages)?
        .result
        .unwrap();
    let payload = serde_json::to_value(shown.archive.unwrap()).unwrap();
    let lanes = payload["plots"][0]["digital"].as_array().unwrap();
    let states = |name: &str| {
        lanes.iter().find(|lane| lane["name"] == name).unwrap()["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|event| event["value"].as_str().unwrap())
            .collect::<String>()
    };
    assert_eq!(states("Input_B"), "ZX10");
    assert_eq!(states("Carry"), "0X10");
    Ok(())
}

#[test]
fn digital_pulse_properties_drive_the_unsaved_and_reopened_half_adder() -> Result<(), String> {
    let library = ComponentLibrary::at(None);
    let (mut editor, id) = pulse_editor()?;
    let session = editor.component_properties(id)?.session;
    editor.apply_pulse_properties(&session, "InputB".into(), "", &pulses())?;
    let check = |editor: &Editor| -> Result<(), String> {
        let result = timing::analyze(editor.sheet.document(), &|_| None, 0.001, false)?;
        let sum = result
            .lanes
            .iter()
            .find(|lane| lane.name == "Sum")
            .ok_or("Missing sum")?;
        assert_eq!(
            result.nets[&sum.net][2].at_ps,
            300_000_000 + 27_000 + 15_000 + 19_000
        );
        assert_eq!(
            result.nets[&sum.net][3].at_ps,
            500_000_000 + 19_000 + 22_000 + 27_000
        );
        let nodes =
            editor.digital_steps(&library, &editor.interactive_owner(), &Waveforms::new())?;
        let carry = nodes
            .iter()
            .find(|node| node.name == "Carry")
            .ok_or("Missing carry")?;
        assert_eq!(carry.edges[1].at_ps, 300_000_000 + 27_000);
        assert_eq!(carry.edges[2].at_ps, 500_000_000 + 19_000);
        Ok(())
    };
    check(&editor)?;
    let output = super::super::output_path_tests::TestFile::new("tsc");
    editor.save(&output.0)?;
    let mut reopened = fixture_editor();
    reopened.open(&output.0)?;
    check(&reopened)
}

#[test]
fn digital_demultiplexer_steps_and_diagram_agree_on_ttl_paths() -> Result<(), String> {
    let library = ComponentLibrary::at(None);
    let mut editor = fixture_editor();
    let examples = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital");
    editor.open(&examples.join("demux.tsc"))?;
    let owner = editor.interactive_owner();
    let nodes = editor.digital_steps(&library, &owner, &Waveforms::new())?;
    let enable = nodes.iter().find(|node| node.name == "~G~").unwrap();
    assert!(enable.input);
    let tick = 100_000_000_000_u64;
    assert_eq!(
        enable.edges[1],
        Transition {
            at_ps: 4 * tick,
            level: High
        }
    );
    // The active-low enable closes after the fourth address. Selecting a
    // high address bit passes through both inverters before the NAND.
    let select = 15_000 + 22_000 + 15_000;
    let release = 15_000 + 22_000;
    let (prepared, pages) = editor
        .prepare_digital_timing(&library, "900m", false)?
        .execute()?;
    let shown = editor
        .finish_result_archive(&prepared, pages)?
        .result
        .unwrap();
    let archive = serde_json::to_value(shown.archive.unwrap()).unwrap();
    let lanes = archive["plots"][0]["digital"].as_array().unwrap();
    let names = lanes
        .iter()
        .map(|lane| lane["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "Y0", "Y1", "Y2", "Y3", "A", "B", "~G~", "C0", "C1", "C2", "C3"
        ]
    );
    for (index, lane) in lanes.iter().take(4).enumerate() {
        let output = nodes.iter().find(|node| node.name == names[index]).unwrap();
        assert!(!output.input);
        let address = u64::try_from(index).unwrap();
        let mut expected = Vec::new();
        if index != 0 {
            expected.push(Transition {
                at_ps: 0,
                level: High,
            });
        }
        expected.push(Transition {
            at_ps: if index == 0 {
                0
            } else {
                address * tick + select
            },
            level: Low,
        });
        expected.push(Transition {
            at_ps: (address + 1) * tick + release,
            level: High,
        });
        assert_eq!(output.edges, expected);
        let events = lane["events"].as_array().unwrap();
        assert_eq!(events.len(), expected.len());
        for (event, edge) in events.iter().zip(expected) {
            assert_eq!(
                timing::picoseconds(event["time"].as_f64().unwrap())?,
                edge.at_ps
            );
            assert_eq!(event["value"], if edge.level == High { "1" } else { "0" });
        }
    }
    let disable = Waveforms::from([(
        enable.net,
        vec![Transition {
            at_ps: 0,
            level: High,
        }],
    )]);
    let disabled = editor.digital_steps(&library, &owner, &disable)?;
    for name in &names[..4] {
        let node = disabled.iter().find(|node| node.name == *name).unwrap();
        assert_eq!(
            node.edges,
            [Transition {
                at_ps: 0,
                level: High
            }]
        );
    }
    assert!(!editor.sheet.document().is_modified());
    Ok(())
}

#[test]
fn digital_jumpers_in_feedback_loops_keep_uninitialized_latches_unknown() -> Result<(), String> {
    let library = ComponentLibrary::at(None);
    let mut editor = fixture_editor();
    editor.open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/feedback.tsc"))?;
    let owner = editor.interactive_owner();
    let first = editor.digital_step_page(&library, &owner, &Waveforms::new(), 0)?;
    let next = first.next_ps.ok_or("Missing feedback continuation")?;
    let second = editor.digital_step_page(&library, &owner, &Waveforms::new(), next)?;
    for page in [&first, &second] {
        for name in ["Q1", "~Q1~", "Q2", "~Q2~"] {
            let node = page.nodes.iter().find(|node| node.name == name).unwrap();
            assert_eq!(node.edges.len(), 1);
            assert_eq!(node.edges[0].level, DontCare);
        }
        let clock = page.nodes.iter().find(|node| node.name == "CK").unwrap();
        assert!(clock.edges.len() > 1);
    }
    for ideal in [true, false] {
        let (prepared, pages) = editor
            .prepare_digital_timing(&library, "1", ideal)?
            .execute()?;
        let shown = editor
            .finish_result_archive(&prepared, pages)?
            .result
            .unwrap();
        let archive = serde_json::to_value(shown.archive.unwrap()).unwrap();
        let lanes = archive["plots"][0]["digital"].as_array().unwrap();
        let events = |name: &str| {
            lanes.iter().find(|lane| lane["name"] == name).unwrap()["events"]
                .as_array()
                .unwrap()
        };
        assert_eq!(events("CK").len(), 107);
        assert_eq!(events("Q1")[0]["value"], "X");
        let control = events("~R1~");
        assert_eq!(control[0]["value"], "1");
        assert_eq!(control[1]["value"], "X");
        let delay = if ideal { 0 } else { 15_000 };
        assert_eq!(
            timing::picoseconds(control[1]["time"].as_f64().unwrap())?,
            200_000_000_000 + delay
        );
    }
    assert!(!editor.sheet.document().is_modified());
    Ok(())
}

#[test]
fn digital_rs_latch_preserves_state_and_resolves_native_set_and_reset() -> Result<(), String> {
    let library = ComponentLibrary::at(None);
    let mut editor = fixture_editor();
    editor.open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/rs.tsc"))?;
    let stepped = editor.digital_steps(&library, &editor.interactive_owner(), &Waveforms::new())?;
    for ideal in [true, false] {
        let (prepared, pages) = editor
            .prepare_digital_timing(&library, "550m", ideal)?
            .execute()?;
        let shown = editor
            .finish_result_archive(&prepared, pages)?
            .result
            .unwrap();
        let archive = serde_json::to_value(shown.archive.unwrap()).unwrap();
        let lanes = archive["plots"][0]["digital"].as_array().unwrap();
        let (rise, fall) = if ideal { (0, 0) } else { (22_000, 15_000) };
        // Active-low reset is released at 10 ms. The latch keeps Q low
        // until set at 100 ms. At 300 ms reset asserts as set releases.
        let ms = 1_000_000_000;
        for (name, expected) in [
            (
                "Q1",
                vec![
                    (0, Low),
                    (100 * ms + rise, High),
                    (300 * ms + rise + fall, Low),
                    (500 * ms + rise, High),
                ],
            ),
            (
                "~Q1~",
                vec![
                    (0, High),
                    (100 * ms + rise + fall, Low),
                    (300 * ms + rise, High),
                ],
            ),
        ] {
            let lane = lanes.iter().find(|lane| lane["name"] == name).unwrap();
            let events = lane["events"].as_array().unwrap();
            let node = stepped.iter().find(|node| node.name == name).unwrap();
            assert_eq!(events.len(), expected.len());
            for (index, (at_ps, level)) in expected.into_iter().enumerate() {
                assert_eq!(
                    timing::picoseconds(events[index]["time"].as_f64().unwrap())?,
                    at_ps
                );
                assert_eq!(
                    events[index]["value"],
                    if level == High { "1" } else { "0" }
                );
                if !ideal {
                    assert_eq!(node.edges[index], Transition { at_ps, level });
                }
            }
        }
    }
    let unstable = editor
        .prepare_digital_timing(&library, "610m", true)?
        .execute()
        .err()
        .unwrap();
    assert!(
        unstable.contains("600000000000 ps") && unstable.contains("oscillation"),
        "{unstable}"
    );
    Ok(())
}

#[test]
fn digital_rs_step_replays_the_release_and_recovers_with_one_input_held() -> Result<(), String> {
    const RELEASE: u64 = 600_000_000_000;
    let library = ComponentLibrary::at(None);
    let mut editor = fixture_editor();
    editor.open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/rs.tsc"))?;
    let owner = editor.interactive_owner();
    let page = |start, ideal, changes: &Waveforms| {
        editor.digital_step_page_with_mode(&library, &owner, changes, start, ideal)
    };
    let original = Waveforms::new();
    let before = page(0, true, &original)?;
    assert_eq!(before.next_ps, Some(RELEASE));
    assert!(before.nodes.iter().all(|node| {
        !node.edges.is_empty() && node.edges.iter().all(|edge| edge.at_ps < RELEASE)
    }));
    let error = page(RELEASE, true, &original).unwrap_err();
    assert!(
        error.contains("oscillation") && error.contains(&RELEASE.to_string()),
        "{error}"
    );

    // Both active-low inputs release together. The outputs start high,
    // fall together after 15 ns and rise together another 22 ns later.
    let delayed = page(RELEASE, false, &original)?;
    for name in ["Q1", "~Q1~"] {
        let output = delayed.nodes.iter().find(|node| node.name == name).unwrap();
        assert_eq!(output.edges[0].level, High);
        for (index, edge) in output.edges[1..7].iter().enumerate() {
            let cycle = u64::try_from(index / 2).unwrap();
            let falling = index % 2 == 0;
            assert_eq!(
                edge.at_ps,
                RELEASE + cycle * 37_000 + if falling { 15_000 } else { 37_000 }
            );
            assert_eq!(edge.level, if falling { Low } else { High });
        }
    }

    // The set input is the one asserted at 100 ms. Holding it active
    // prevents the ideal race or breaks the delayed oscillation.
    let set = before
        .nodes
        .iter()
        .find(|node| {
            node.input
                && node
                    .edges
                    .iter()
                    .any(|e| e.at_ps == 100_000_000_000 && e.level == Low)
        })
        .ok_or("Missing set input")?;
    for (ideal, at_ps, settled) in [
        (true, RELEASE - 1, RELEASE),
        (false, RELEASE + 38_000, RELEASE + 52_000),
    ] {
        let changes = Waveforms::from([(set.net, vec![Transition { at_ps, level: Low }])]);
        let fixed = page(settled, ideal, &changes)?;
        for (name, level) in [("Q1", High), ("~Q1~", Low)] {
            let output = fixed.nodes.iter().find(|node| node.name == name).unwrap();
            assert_eq!(output.edges[0].level, level);
        }
    }
    assert_eq!(page(0, true, &original)?.next_ps, Some(RELEASE));
    assert!(!editor.sheet.document().is_modified());
    Ok(())
}

fn isolate_clock_inverter(editor: &mut Editor) {
    // Retain the native clock and inverter and both remote jumper pairs.
    // The full circuit also has two cross-coupled NAND latches.
    let doc = editor.sheet.document();
    let remove = doc
        .parts()
        .iter()
        .filter(|part| {
            !(part.label == "#16"
                || (doc.is_jumper(part) && matches!(part.label.as_str(), "CK" | "~CK~"))
                || (part.kind == "Output" && part.label == "CK")
                || (part.kind == "GND" && part.at == Point::new(13, 45))
                || (doc.native_component_class(part.id) == Some(0x05f4)
                    && part.at == Point::new(17, 42)))
        })
        .map(|part| part.id)
        .collect::<Vec<_>>();
    editor.sheet.clear_selection();
    for id in remove {
        editor.sheet.select(id, true);
    }
    editor.sheet.delete_selection();
    assert_eq!(editor.sheet.document().parts().len(), 8);
    let probe = editor.sheet.place_pinned(
        "Output",
        Point::new(30, 43),
        vec![Pin::new("1", Point::default())],
    );
    editor.sheet.rename(probe, "Inverted");
}

#[test]
fn digital_clock_pages_and_diagram_follow_the_native_frequency() -> Result<(), String> {
    let library = ComponentLibrary::at(None);
    let mut editor = fixture_editor();
    editor.open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/feedback.tsc"))?;
    isolate_clock_inverter(&mut editor);
    let owner = editor.interactive_owner();
    let first = editor.digital_step_page(&library, &owner, &Waveforms::new(), 0)?;
    let ck = first.nodes.iter().find(|node| node.name == "CK").unwrap();
    assert!(!ck.input);
    assert_eq!(ck.edges.len(), 129);
    let start = first.next_ps.ok_or("Missing clock continuation")?;
    assert_eq!(start, timing::picoseconds(129.0 / 106.0)?);
    let second = editor.digital_step_page(&library, &owner, &Waveforms::new(), start)?;
    let continued = second.nodes.iter().find(|node| node.net == ck.net).unwrap();
    assert_eq!(
        continued.edges[0],
        Transition {
            at_ps: start,
            level: High
        }
    );
    let inverted = second
        .nodes
        .iter()
        .find(|node| node.name == "Inverted")
        .unwrap();
    assert_eq!(
        inverted.edges[1],
        Transition {
            at_ps: start + 15_000,
            level: Low
        }
    );
    let manual = Waveforms::from([(
        ck.net,
        vec![Transition {
            at_ps: 0,
            level: High,
        }],
    )]);
    assert!(
        editor
            .digital_steps(&library, &owner, &manual)
            .unwrap_err()
            .contains("not a digital pulse input")
    );
    let (prepared, pages) = editor
        .prepare_digital_timing(&library, "1", false)?
        .execute()?;
    let shown = editor
        .finish_result_archive(&prepared, pages)?
        .result
        .unwrap();
    let archive = serde_json::to_value(shown.archive.unwrap()).unwrap();
    let lanes = archive["plots"][0]["digital"].as_array().unwrap();
    let remote = lanes
        .iter()
        .find(|lane| lane["name"] == "Inverted")
        .unwrap();
    let fall = &remote["events"][1];
    assert_eq!(fall["value"], "0");
    assert_eq!(
        timing::picoseconds(fall["time"].as_f64().unwrap())?,
        ck.edges[1].at_ps + 15_000
    );
    let lane = lanes.iter().find(|lane| lane["name"] == "CK").unwrap();
    let events = lane["events"].as_array().unwrap();
    assert_eq!(events.len(), 107);
    for ((index, event), edge) in (0..107).zip(events).zip(&ck.edges) {
        let at = timing::picoseconds(f64::from(index) / 106.0)?;
        assert_eq!(timing::picoseconds(event["time"].as_f64().unwrap())?, at);
        assert_eq!(edge.at_ps, at);
        let high = index % 2 == 1;
        assert_eq!(edge.level, PulseLevel::from(high));
        assert_eq!(event["value"], if high { "1" } else { "0" });
    }
    Ok(())
}

#[test]
fn digital_steps_replay_accepted_inputs_through_real_gate_delays() -> Result<(), String> {
    let library = ComponentLibrary::at(None);
    let mut editor = fixture_editor();
    editor.open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc"))?;
    let before = snapshot(&editor);
    let owner = editor.interactive_owner();
    let mut changes = Waveforms::new();
    let original = editor.digital_steps(&library, &owner, &changes)?;
    let input = original
        .iter()
        .find(|node| node.name == "Input_B")
        .ok_or("Missing B")?;
    assert!(input.input);
    assert_eq!(input.edges[1].at_ps, 400_000_000);
    let set = 300_000_000;
    let clear = 500_000_000;
    changes.insert(
        input.net,
        vec![
            Transition {
                at_ps: set,
                level: High,
            },
            Transition {
                at_ps: clear,
                level: Low,
            },
        ],
    );
    let nodes = editor.digital_steps(&library, &owner, &changes)?;
    let sum = nodes
        .iter()
        .find(|node| node.name == "Sum")
        .ok_or("Missing Sum")?;
    let carry = nodes
        .iter()
        .find(|node| node.name == "Carry")
        .ok_or("Missing Carry")?;
    assert_eq!(
        sum.edges[2],
        Transition {
            at_ps: set + 27_000 + 15_000 + 19_000,
            level: Low
        }
    );
    assert_eq!(
        sum.edges[3],
        Transition {
            at_ps: clear + 19_000 + 22_000 + 27_000,
            level: High
        }
    );
    assert_eq!(carry.edges.len(), 3);
    assert_eq!(
        carry.edges[1],
        Transition {
            at_ps: set + 27_000,
            level: High
        }
    );
    assert_eq!(
        carry.edges[2],
        Transition {
            at_ps: clear + 19_000,
            level: Low
        }
    );
    changes.insert(
        sum.net,
        vec![Transition {
            at_ps: 0,
            level: High,
        }],
    );
    assert!(
        editor
            .digital_steps(&library, &owner, &changes)
            .unwrap_err()
            .contains("not a digital pulse input")
    );
    assert!(
        editor
            .digital_steps(&library, "stale", &Waveforms::new())
            .is_err()
    );
    assert_eq!(snapshot(&editor), before);
    Ok(())
}

#[test]
fn digital_timing_requires_known_inputs_and_rejects_stale_results() {
    let library = library(vec![entry("nand", "nand", "TNAnd2Gate", 1006)]);
    let mut editor = Editor::default();
    nand(&mut editor);
    let run = |editor: &mut Editor, ideal| {
        editor
            .prepare_digital_timing(&library, "1m", ideal)
            .unwrap()
            .execute()
    };
    assert!(run(&mut editor, true).unwrap_err().contains("floating"));
    for y in [0, 4] {
        editor.sheet.place_pinned(
            "GND",
            Point::new(-2, y),
            vec![Pin::new("1", Point::default())],
        );
    }
    assert!(
        run(&mut editor, false)
            .unwrap_err()
            .contains("propagation delay")
    );
    let (owner, pages) = run(&mut editor, true).unwrap();
    editor.new_document();
    assert!(editor.finish_result_archive(&owner, pages).is_err());
    assert!(editor.analysis_status().result.is_none());
}

#[test]
fn actual_boolean_results_and_report_use_registry_classes_without_changing_editor_state() {
    let library = library(vec![
        entry("nand", "nand", "TNAnd2Gate", 1006),
        entry("and", "and", "TAnd2Gate", 1002),
    ]);
    let mut editor = Editor::default();
    editor.example();
    let request = editor
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap();
    let result = request.execute().unwrap();
    editor.finish_analysis(&request, result).unwrap();
    nand(&mut editor);
    editor.sheet.place_pinned("And", Point::new(20, 0), pins());
    connect(&mut editor, Point::new(8, 2), Point::new(20, 0));
    connect(&mut editor, Point::new(8, 2), Point::new(20, 4));
    connect(&mut editor, Point::new(28, 2), Point::new(30, 2));
    let before = snapshot(&editor);
    let report = editor.digital_timing(&library).unwrap();
    assert_eq!(report.gates, 2);
    let nets = tiara_circuit::netlist::nets(editor.sheet.document());
    let output = |point| nets.iter().find(|net| net.holds(point)).unwrap().number;
    // Undriven inputs start low: NAND(0,0) is high, then AND(1,1) is high.
    assert!(report.nets[&output(Point::new(8, 2))]);
    assert!(report.nets[&output(Point::new(28, 2))]);
    assert!(
        (1..=report.gates * tiara_simulation::digital_solver::GOES + 1).contains(&report.passes)
    );
    assert_eq!(
        report.text,
        format!(
            "2 gates settled over {} nets in {} goes",
            report.nets.len(),
            report.passes
        )
    );
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn no_gates_unmarked_output_and_feedback_are_named_without_mutation() {
    let library = library(vec![entry("nand", "nand", "TNAnd2Gate", 1006)]);
    let mut editor = Editor::default();
    editor.example();
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("no gates")
    );
    let mut editor = Editor::default();
    nand(&mut editor);
    connect(&mut editor, Point::new(8, 2), Point::new(0, 0));
    connect(&mut editor, Point::new(8, 2), Point::new(0, 4));
    let before = snapshot(&editor);
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("never settles")
    );
    assert_eq!(snapshot(&editor), before);
    let mut editor = Editor::default();
    let mut unmarked = pins();
    unmarked[2].facing = Facing::Left;
    editor
        .sheet
        .place_pinned("Nand", Point::default(), unmarked);
    let before = snapshot(&editor);
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("pins do not say")
    );
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn stored_identity_resolves_duplicate_captions_but_stale_and_conflicting_classes_are_refused() {
    let and = entry("and", "gate", "TAnd2Gate", 1002);
    let nand_entry = entry("nand", "gate", "TNAnd2Gate", 1006);
    let library = library(vec![and.clone(), nand_entry.clone()]);
    let mut editor = Editor::default();
    editor.sheet.place_pinned("Gate", Point::default(), pins());
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("ambiguous")
    );
    let mut editor = Editor::default();
    editor
        .sheet
        .place_registry(nand_entry.identity().unwrap(), Point::default(), pins());
    connect(&mut editor, Point::new(0, 0), Point::new(-2, 0));
    connect(&mut editor, Point::new(0, 4), Point::new(-2, 4));
    connect(&mut editor, Point::new(8, 2), Point::new(10, 2));
    assert!(
        editor
            .digital_timing(&library)
            .unwrap()
            .nets
            .values()
            .any(|high| *high)
    );
    let mut stale = nand_entry.identity().unwrap();
    stale.handler = "TAnd2Gate".into();
    let mut changed = Editor::default();
    changed
        .sheet
        .place_registry(stale, Point::default(), pins());
    let before = snapshot(&changed);
    assert!(
        changed
            .digital_timing(&library)
            .unwrap_err()
            .contains("component changed")
    );
    assert_eq!(snapshot(&changed), before);
    editor
        .sheet
        .place_registry(and.identity().unwrap(), Point::new(20, 0), pins());
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("conflicting stored logic classes")
    );
}

#[test]
fn caption_and_id_lookup_do_not_turn_catalogue_models_or_hidden_parts_into_gates() {
    let library = library(vec![entry("nand", "nand", "TNAnd2Gate", 1006)]);
    let mut editor = Editor::default();
    let mut model =
        tiara_circuit::device_catalogue::read_line("SUBCKT Nand A B Y DEV:Owned [OpAmp]", "Owned")
            .unwrap();
    model.symbol = tiara_circuit::device_catalogue::Symbol::Automatic(model.pins.clone());
    editor
        .sheet
        .place_catalogue(model.identity(), Point::default(), pins());
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("catalogue model")
    );
    let mut editor = Editor::default();
    let part = editor.sheet.place_pinned("nand", Point::default(), pins());
    connect(&mut editor, Point::new(0, 0), Point::new(-2, 0));
    connect(&mut editor, Point::new(0, 4), Point::new(-2, 4));
    connect(&mut editor, Point::new(8, 2), Point::new(10, 2));
    assert_eq!(editor.digital_timing(&library).unwrap().gates, 1);
    editor.sheet.select(part, false);
    editor.sheet.hide_or_reconnect_selection();
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("no gates")
    );
}

#[test]
fn installed_nand_uses_its_actual_registry_class_and_saved_terminal_facings() {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from) else {
        return;
    };
    let library = ComponentLibrary::at(Some(&root));
    let snapshot = library.snapshot();
    let button = snapshot
        .groups
        .iter()
        .flat_map(|group| &group.entries)
        .find(|entry| entry.id == "id_component_nand2_gate")
        .unwrap();
    let entry = library.component(&button.key).unwrap();
    let gate = tiara_circuit::logic_gate::of_class(&entry.handler).unwrap();
    assert_eq!(gate.logic, tiara_circuit::logic_gate::Logic::Nand);
    assert_eq!(gate.inputs, 2);
    let mut editor = Editor::default();
    editor.place_component(&entry, Point::new(20, 20)).unwrap();
    let part = editor.sheet.document().parts()[0].clone();
    let places = part.pin_places();
    for (pin, (_, at)) in part.pins.iter().zip(&places) {
        let (dx, dy) = match pin.facing {
            Facing::Left => (-1, 0),
            Facing::Right => (1, 0),
            Facing::Up => (0, -1),
            Facing::Down => (0, 1),
        };
        connect(&mut editor, *at, at.moved(dx, dy));
    }
    let report = editor.digital_timing(&library).unwrap();
    let output = tiara_circuit::logic_gate::output_pin(
        &part.pins.iter().map(|pin| pin.facing).collect::<Vec<_>>(),
    )
    .unwrap();
    let nets = tiara_circuit::netlist::nets(editor.sheet.document());
    let net = nets
        .iter()
        .find(|net| net.holds(places[output].1))
        .unwrap()
        .number;
    assert_eq!(report.gates, 1);
    assert!(report.nets[&net]);
}

#[test]
fn connected_voltage_source_is_refused_instead_of_ignored_as_a_low_input() {
    let library = library(vec![entry("nand", "nand", "TNAnd2Gate", 1006)]);
    let mut editor = Editor::default();
    nand(&mut editor);
    editor.sheet.place_pinned_with_value(
        "V",
        Point::new(-10, 3),
        vec![
            Pin::new("+", Point::new(0, -3)),
            Pin::new("-", Point::new(0, 3)),
        ],
        "1",
    );
    connect(&mut editor, Point::new(-10, 0), Point::new(0, 0));
    connect(&mut editor, Point::new(-10, 0), Point::new(0, 4));
    editor.sheet.place_pinned(
        "GND",
        Point::new(-10, 6),
        vec![Pin::new("0", Point::default())],
    );
    let before = snapshot(&editor);
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("V1: Digital Timing Analysis cannot use")
    );
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn bus_and_conflicting_outputs_are_refused_and_ground_is_only_allowed_on_inputs() {
    let library = library(vec![entry("nand", "nand", "TNAnd2Gate", 1006)]);
    let mut editor = Editor::default();
    nand(&mut editor);
    editor.sheet.place_pinned(
        "GND",
        Point::new(0, 0),
        vec![Pin::new("0", Point::default())],
    );
    assert_eq!(editor.digital_timing(&library).unwrap().gates, 1);
    let mut editor = Editor::default();
    nand(&mut editor);
    editor.sheet.place_pinned(
        "GND",
        Point::new(8, 2),
        vec![Pin::new("0", Point::default())],
    );
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("cannot use this component on a gate net")
    );
    let mut editor = Editor::default();
    nand(&mut editor);
    editor.sheet.place_pinned("Nand", Point::default(), pins());
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("multiple gate outputs")
    );
    let mut editor = Editor::default();
    nand(&mut editor);
    editor
        .sheet
        .draw_wire(Point::new(0, 0), Point::new(-2, 0), WireKind::Bus);
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("digital bus expansion")
    );
}

#[test]
fn static_logic_distinguishes_bus_taps_from_unconnected_crossings() {
    let library = library(vec![entry("nand", "nand", "TNAnd2Gate", 1006)]);
    for (x, tap) in [(-2, true), (-1, false)] {
        let mut editor = Editor::default();
        nand(&mut editor);
        editor
            .sheet
            .draw_wire(Point::new(x, -1), Point::new(x, 1), WireKind::Bus);
        let result = editor.digital_timing(&library);
        if tap {
            assert!(result.unwrap_err().contains("digital bus expansion"));
        } else {
            assert_eq!(result.unwrap().gates, 1);
        }
    }
}

#[test]
fn digital_analysis_uses_the_active_macro_scope_without_changing_it_or_its_parent() {
    let library = library(vec![entry("nand", "nand", "TNAnd2Gate", 1006)]);
    let mut body = Editor::default();
    nand(&mut body);
    let mut editor = Editor::default();
    let macro_part = editor
        .sheet
        .place_pinned("Owned macro", Point::new(20, 20), Vec::new());
    assert!(
        editor
            .sheet
            .set_macro_body(macro_part, body.sheet.document().clone())
    );
    let parent = editor.sheet.document().clone();
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("no gates")
    );
    editor.sheet.select(macro_part, false);
    editor.enter_macro_scope().unwrap();
    let before = snapshot(&editor);
    assert_eq!(editor.digital_timing(&library).unwrap().gates, 1);
    assert_eq!(snapshot(&editor), before);
    editor.leave_macro_scope().unwrap();
    assert!(editor.sheet.document().same_contents(&parent));
}

#[test]
fn a_model_named_ground_is_not_an_owned_ground_reference() {
    let library = library(vec![entry("nand", "nand", "TNAnd2Gate", 1006)]);
    let mut editor = Editor::default();
    nand(&mut editor);
    let model =
        tiara_circuit::device_catalogue::read_line("SUBCKT GND P DEV:Owned [Other]", "Owned")
            .unwrap();
    editor.sheet.place_catalogue(
        model.identity(),
        Point::default(),
        vec![Pin::new("0", Point::default())],
    );
    assert!(
        editor
            .digital_timing(&library)
            .unwrap_err()
            .contains("cannot use this component on a gate net")
    );
}

#[test]
fn digital_switch_changes_persist_but_step_overrides_do_not() -> Result<(), String> {
    use super::super::output_path_tests::TestFile;
    let library = ComponentLibrary::at(None);
    let mut editor = fixture_editor();
    editor
        .open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/board-adder.tsc"))?;
    let id = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.label == "A")
        .ok_or("missing switch")?
        .id
        .number();
    editor.edit(Edit::Select { id: Some(id) })?;
    let before = editor.snapshot();
    let properties = editor.component_properties(id)?;
    assert_eq!(properties.switch_high, Some(false));
    editor.apply_switch_properties(
        &properties.session,
        "Test".into(),
        &properties.part.value,
        true,
    )?;
    assert!(
        editor
            .apply_switch_properties(
                &properties.session,
                "A".into(),
                &properties.part.value,
                false
            )
            .is_err()
    );
    assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
    editor.edit(Edit::Redo {})?;
    let file = TestFile::new("tsc");
    editor.save(&file.0)?;
    let mut loaded = fixture_editor();
    loaded.open(&file.0)?;
    let owner = loaded.interactive_owner();
    let baseline = loaded.digital_steps(&library, &owner, &Waveforms::new())?;
    let switch = baseline
        .iter()
        .find(|n| n.name == "Test" && n.input)
        .ok_or("renamed input")?;
    assert_eq!(switch.edges[0].level, High);
    let changes = Waveforms::from([(
        switch.net,
        vec![Transition {
            at_ps: 0,
            level: Low,
        }],
    )]);
    let manual = loaded.digital_steps(&library, &owner, &changes)?;
    assert_eq!(
        manual
            .iter()
            .find(|n| n.net == switch.net)
            .ok_or("driven net")?
            .edges[0]
            .level,
        Low
    );
    let saved = loaded
        .sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.label == "Test")
        .ok_or("missing saved switch")?;
    assert_eq!(saved.native_switch_high(), Some(true));
    assert!(!loaded.snapshot().modified);
    Ok(())
}
