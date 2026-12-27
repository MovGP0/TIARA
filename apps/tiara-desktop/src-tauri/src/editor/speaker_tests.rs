use super::{AnalysisRequest, Edit, Editor, SpeakerIo};
use tiara_circuit::{
    component_registry::{Entry, Source},
    schematic_document::Point,
    spice_netlist::{SpeakerChannel, node_at},
    symbol_library::SymbolLibrary,
};
use tiara_simulation::analysis_request::{StartingPoint, TransientSettings};

type Test = Result<(), Box<dyn std::error::Error>>;

fn speaker_button() -> Entry {
    Entry {
        id: "id_component_speaker".into(),
        code: 60,
        handler: "TSpeaker".into(),
        source: Source::Library("Fixture.dll".into()),
        icon: 0,
        icon_path: String::new(),
    }
}

#[test]
fn speaker_registry_placement_and_undo_preserve_load_routing_and_transforms() -> Test {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("speaker.tsc");
    let mut workspace = crate::Workspace::default();
    workspace.new_native_document(None)?;
    let editor = workspace.active_mut();
    let mut entry = speaker_button();
    assert_eq!(
        crate::library::native_registry_kind(&entry),
        Some("Speaker")
    );
    let preview = editor.preview_component(&entry)?;
    assert!(preview.symbol.available);
    let at = Point::new(30, 20);
    entry.code += 1;
    assert!(editor.place_component(&entry, at).is_err());
    let placed = editor.place_component(&speaker_button(), at)?;
    let speaker = &placed.parts[0];
    assert_eq!(speaker.label, "SP1");
    assert_eq!(speaker.value, "8");
    assert_eq!(speaker.pin_places(), [("+", at), ("-", at.moved(0, 5))]);
    assert_eq!(
        editor.sheet.document().native_component_class(speaker.id),
        Some(0x023d)
    );
    let owner = editor.interactive_owner();
    assert_eq!(
        editor
            .last_component(&owner, &crate::ComponentLibrary::default())?
            .tool,
        "Speaker"
    );
    let id = speaker.id.number();
    editor.edit(Edit::Select { id: Some(id) })?;
    editor.edit(Edit::Rotate {})?;
    let reflected = editor.edit(Edit::Mirror {})?;
    let pose = &reflected.parts[0];
    assert_ne!(pose.rotation, speaker.rotation);
    assert_ne!(pose.mirrored, speaker.mirrored);
    let properties = editor.component_properties(id)?;
    assert_eq!(properties.speaker_io, Some(SpeakerIo::None));
    for invalid in ["0", "-1", "NaN", "1/0"] {
        assert!(
            editor
                .apply_speaker_properties(
                    &properties.session,
                    "Bad".into(),
                    invalid.into(),
                    SpeakerIo::Left
                )
                .is_err()
        );
        assert_eq!(editor.snapshot().parts, reflected.parts);
    }
    let edited = editor.apply_speaker_properties(
        &properties.session,
        "Monitor".into(),
        "16".into(),
        SpeakerIo::Right,
    )?;
    assert_eq!(
        edited.parts[0].native_speaker_channel(),
        Some(Some(SpeakerChannel::Right))
    );
    let restored = editor.edit(Edit::Undo {})?;
    assert_eq!(restored.parts[0].native_speaker_channel(), Some(None));
    assert_eq!(restored.parts[0].value, "8");
    assert_eq!(restored.parts[0].label, "SP1");
    assert_eq!(restored.parts[0].pin_places(), pose.pin_places());
    let redone = editor.edit(Edit::Redo {})?;
    assert_eq!(
        redone.parts[0].native_speaker_channel(),
        Some(Some(SpeakerChannel::Right))
    );
    editor.save(&path)?;
    let mut fresh = Editor {
        symbols: SymbolLibrary::at(None),
        ..Editor::default()
    };
    let reopened = fresh.open(&path)?;
    let part = &reopened.parts[0];
    assert_eq!(part.pin_places(), pose.pin_places());
    assert_eq!(
        (part.rotation, part.mirrored),
        (pose.rotation, pose.mirrored)
    );
    assert_eq!(part.value, "16");
    assert_eq!(part.label, "Monitor");
    assert_eq!(
        part.native_speaker_channel(),
        Some(Some(SpeakerChannel::Right))
    );
    Ok(())
}

fn solve_load(editor: &mut Editor, channel: Option<SpeakerChannel>, resistance: f64) -> Test {
    let node =
        node_at(editor.sheet.document(), Point::new(20, 15)).ok_or("Missing speaker node")?;
    let prepared = editor.prepare_analysis(AnalysisRequest::Transient {
        settings: TransientSettings {
            start_display: "0".into(),
            end_display: "2m".into(),
            starting_point: StartingPoint::ZeroInitialValues,
            ..TransientSettings::default()
        },
    })?;
    let result = editor.finish_analysis(&prepared, prepared.execute()?)?;
    assert_eq!(result.engine, "Built-in solver");
    let column = |label: &str| result.table.columns.iter().position(|name| name == label);
    let terminal = column(&format!("V({node})")).ok_or("Missing terminal voltage")?;
    let speaker = column("SP1");
    assert_eq!(speaker.is_some(), channel.is_some());
    assert_eq!(result.speaker_audio.is_some(), channel.is_some());
    if let Some(output) = speaker {
        assert_eq!(
            result
                .speaker_audio
                .as_ref()
                .and_then(|audio| audio.channel_at(output)),
            channel
        );
    }
    // A 10 V source and 1 kΩ resistor in series with the speaker.
    // Turning off audio must leave the load in the electrical circuit.
    let expected = 10.0 * resistance / (1000.0 + resistance);
    let row = result.table.rows.last().ok_or("No transient samples")?;
    assert!((row[terminal] - expected).abs() < 1e-8, "{row:?}");
    if let Some(output) = speaker {
        assert!((row[output] - expected).abs() < 1e-8);
    }
    Ok(())
}

#[test]
fn speaker_on_an_offline_native_sheet_drives_the_selected_transient_curve() -> Test {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("divider.tsc");
    let mut workspace = crate::Workspace::default();
    workspace.new_native_document(None)?;
    let editor = workspace.active_mut();
    for (kind, x, y) in [
        ("V", 10, 10),
        ("R", 10, 15),
        ("GND", 25, 20),
        ("Speaker", 20, 15),
    ] {
        editor.edit(Edit::Place {
            kind: kind.into(),
            at: Point::new(x, y),
        })?;
    }
    for (x, y, u, v) in [
        (10, 10, 10, 15),
        (15, 15, 20, 15),
        (20, 20, 25, 20),
        (15, 10, 25, 10),
        (25, 10, 25, 20),
    ] {
        editor.edit(Edit::Wire {
            from: Point::new(x, y),
            to: Point::new(u, v),
        })?;
    }
    solve_load(editor, None, 8.0)?;
    for (io, expected) in [
        (SpeakerIo::Mono, Some(SpeakerChannel::Mono)),
        (SpeakerIo::Left, Some(SpeakerChannel::Left)),
        (SpeakerIo::Right, Some(SpeakerChannel::Right)),
        (SpeakerIo::None, None),
    ] {
        let id = editor
            .sheet
            .document()
            .parts()
            .iter()
            .find(|p| p.label == "SP1")
            .ok_or("SP1")?
            .id
            .number();
        editor.edit(Edit::Select { id: Some(id) })?;
        let props = editor.component_properties(id)?;
        editor.apply_speaker_properties(&props.session, props.part.label, "16".into(), io)?;
        solve_load(editor, expected, 16.0)?;
        editor.save(&path)?;
        editor.open(&path)?;
        solve_load(editor, expected, 16.0)?;
    }
    Ok(())
}
