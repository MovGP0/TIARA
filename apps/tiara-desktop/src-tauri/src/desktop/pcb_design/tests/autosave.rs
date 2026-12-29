use super::*;
use tiara_format_kicad_footprint::Footprints;
use tiara_format_ports::Import;

pub(super) fn linked(dir: &Path) -> Test<Session> {
    let path = dir.join("circuit.tsm");
    macro_file::write(
        &path,
        &macro_file::Macro {
            circuit: crate::desktop::pcb_export::tests::pcb_project_fixture().project_document(),
            ..Default::default()
        },
    )?;
    let mut ws = Workspace::default();
    ws.open(&path)?;
    let source = ws.prepare_pcb(&ws.active().interactive_owner())?;
    let board = source.board()?;
    let module = Footprints.import(MODULE.as_bytes())?;
    let mut layout = Layout::from_board(&board, 50., 40., |_| Ok(module.clone()))?;
    layout.apply(&Edit::AutoPlace)?;
    layout.apply(&Edit::AutoRoute)?;
    Ok(Session {
        id: Session::next_id(),
        revision: 1,
        source: Source::Linked {
            source: Box::new(source),
            board,
        },
        projects: Vec::new(),
        footprints: BTreeMap::new(),
        setup: Setup::default(),
        template: None,
        forward: None,
        design: Some(Design::new(layout)),
    })
}

const RESIZE: Edit = Edit::Resize {
    width: 63.,
    height: 45.,
};

#[test]
fn captures_only_dirty_named_boards_and_leaves_save_and_undo_frames_untouched() -> Test {
    let dir = tempfile::tempdir()?;
    let store = Store::new(dir.path().join("settings.json"));
    assert!(store.autosave_board()?.is_none());
    let mut session = linked(dir.path())?;
    assert!(session.autosave()?.is_none());
    let design = session.design.as_mut().ok_or("Missing design")?;
    let checkpoint = session
        .source
        .encode(&design.layout, session.setup.startup())?;
    let file = dir.path().join("Noname17.tiara-pcb");
    fs::write(&file, &checkpoint)?;
    design.save(file.clone(), checkpoint.clone());
    *store.lock()? = Some(session);
    assert!(store.autosave_board()?.is_none());
    {
        let mut slot = store.lock()?;
        let active = slot.as_mut().ok_or("Missing session")?;
        active
            .design
            .as_mut()
            .ok_or("Missing design")?
            .edit(&RESIZE)?;
        for name in ["NONAME.tiara-pcb", "wrong.tpc"] {
            let saved = active
                .design
                .as_mut()
                .and_then(|d| d.saved.as_mut())
                .ok_or("Missing save")?;
            saved.path = dir.path().join(name);
            assert!(active.autosave()?.is_none());
        }
        active
            .design
            .as_mut()
            .and_then(|d| d.saved.as_mut())
            .ok_or("Missing save")?
            .path = file.clone();
        drop(slot);
    }
    let snapshot = store.autosave_board()?.ok_or("No autosave")?;
    assert_eq!(snapshot.0, file);
    assert_ne!(snapshot.1, checkpoint);
    assert_eq!(fs::read(&file)?, checkpoint);
    let mut slot = store.lock()?;
    let active = slot.as_mut().ok_or("Missing session")?;
    let (header, layout) = project::decode(&snapshot.1, active.source.board()?)?;
    assert_eq!(header.schematic, "circuit");
    assert_eq!(active.revision, 1);
    let design = active.design.as_mut().ok_or("Missing design")?;
    assert_eq!(design.layout, layout);
    assert_eq!(
        design.saved.as_ref().ok_or("Missing save")?.original,
        checkpoint
    );
    design.undo()?;
    assert!(!design.dirty());
    design.redo()?;
    assert_eq!(active.autosave()?, Some(snapshot));
    active.design.as_mut().ok_or("Missing design")?.layout.width = -1.;
    assert!(active.autosave().is_err());
    assert!(active.design.as_ref().is_some_and(Design::dirty));
    drop(slot);
    assert_eq!(fs::read(&file)?, checkpoint);
    Ok(())
}

#[test]
fn recover_after_interruption_requires_new_file_and_preserves_connection_checks() -> Test {
    let dir = tempfile::tempdir()?;
    let original = dir.path().join("layout.tiara-pcb");
    let mut session = linked(dir.path())?;
    let design = session.design.as_mut().ok_or("Missing design")?;
    let checkpoint = session
        .source
        .encode(&design.layout, session.setup.startup())?;
    fs::write(&original, &checkpoint)?;
    design.save(original.clone(), checkpoint.clone());
    design.edit(&RESIZE)?;
    let (_, bytes) = session.autosave()?.ok_or("No autosave")?;
    fs::remove_file(&original)?;
    fs::remove_file(dir.path().join("circuit.tsm"))?;

    let ws = Workspace::default();
    let owner = ws.active().interactive_owner();
    let app = test::mock_builder()
        .manage(Mutex::new(ws))
        .build(test::mock_context(test::noop_assets()))?;
    let state = app.state::<Mutex<Workspace>>();
    let store = Store::new(dir.path().join("prefs.json"));
    let view = store.recover_board(&original, &bytes, &state, &owner)?;
    assert!(view.dirty && !view.can_undo && !view.can_redo);
    assert_eq!(
        view.layout.as_ref(),
        session.design.as_ref().map(|d| &d.layout)
    );
    assert_eq!(view.revision, 0);
    assert!(store.autosave_board()?.is_none());
    let request = Request {
        session: Some(view.session),
        revision: Some(0),
        action: Action::Save,
    };
    assert!(
        matches!(request.picker(&store)?, Some(Picker::Save(_,_,name)) if name=="layout-recovered")
    );

    let other = dir.path().join("other.tiara-pcb");
    let alias = dir.path().join("alias.tiara-pcb");
    let fresh = dir.path().join("fresh.tiara-pcb");
    fs::write(&other, b"unrelated file")?;
    {
        let mut slot = store.lock()?;
        let active = request.current(&mut slot)?;
        let mut save =
            |path: &Path| active.process(Action::SaveAs, Some(path.to_owned()), &store.1, &state);
        assert!(save(&original).is_err());
        assert!(!original.exists());
        fs::write(&original, &checkpoint)?;
        fs::hard_link(&original, &alias)?;
        assert!(save(&alias).is_err());
        assert!(save(&other).is_err());
        assert_eq!(fs::read(&other)?, b"unrelated file");
        save(&fresh)?;
        assert!(save(&alias).is_err());
        assert!(!active.design.as_ref().ok_or("Missing board")?.dirty());
        drop(slot);
    }
    assert_eq!(fs::read(&original)?, checkpoint);
    assert_eq!(fs::read(&alias)?, checkpoint);
    let saved = fs::read(&fresh)?;
    assert_eq!(saved, bytes);
    assert_eq!(
        project::decode(&saved, session.source.board()?)?
            .0
            .schematic,
        "circuit"
    );
    assert!(store.autosave_board()?.is_none());
    let mut slot = store.lock()?;
    let active = request.current(&mut slot)?;
    active.process(
        Action::Edit {
            edit: Edit::Resize {
                width: 70.,
                height: 50.,
            },
        },
        None,
        &store.1,
        &state,
    )?;
    drop(slot);
    assert_eq!(store.autosave_board()?.ok_or("Missing autosave")?.0, fresh);
    Ok(())
}

#[test]
fn recovery_rejects_stale_requests_bad_data_and_replacing_a_live_session() -> Test {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("layout.tiara-pcb");
    let session = linked(dir.path())?;
    let layout = &session.design.as_ref().ok_or("Missing design")?.layout;
    let bytes = session.source.encode(layout, session.setup.startup())?;
    let ws = Workspace::default();
    let owner = ws.active().interactive_owner();
    let state = Mutex::new(ws);
    let store = Store::new(dir.path().join("prefs.json"));
    assert!(store.recover_board(&file, &bytes, &state, "stale").is_err());
    assert!(
        store
            .recover_board(&file, b"truncated", &state, &owner)
            .is_err()
    );
    assert!(
        store
            .recover_board(&file.with_extension("tpc"), &bytes, &state, &owner)
            .is_err()
    );
    let mut bad = layout.clone();
    bad.parts[0].pads[0].number.clear();
    let mut invalid = bytes
        .split_inclusive(|b| *b == b'\n')
        .next()
        .ok_or("Missing header")?
        .to_owned();
    serde_json::to_writer(&mut invalid, &bad)?;
    assert!(
        store
            .recover_board(&file, &invalid, &state, &owner)
            .is_err()
    );
    assert!(store.lock()?.is_none());
    let id = session.id.clone();
    *store.lock()? = Some(session);
    assert!(store.recover_board(&file, &bytes, &state, &owner).is_err());
    assert_eq!(store.lock()?.as_ref().ok_or("Lost open session")?.id, id);
    assert!(!file.exists());
    Ok(())
}
