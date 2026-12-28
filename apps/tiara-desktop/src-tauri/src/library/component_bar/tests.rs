use super::*;
use std::fs;
use tempfile::tempdir;
type Check = Result<(), Box<dyn std::error::Error>>;

#[derive(Default)]
struct Editor {
    store: Store,
    library: ComponentLibrary,
    workspace: Workspace,
}

impl Editor {
    fn open(home: Option<&Path>, dir: &Path) -> Result<Self, String> {
        let mut editor = Self::default();
        editor.workspace.replace_library(
            &mut editor.library,
            ComponentLibrary::with_user_catalogue(home, dir),
        );
        editor.send(Action::Open)?;
        Ok(editor)
    }

    fn request(&self, action: Action) -> Request {
        let current = self.store.0.as_ref();
        Request {
            session: current.map(|s| s.token.clone()),
            revision: current.map(|s| s.revision),
            action,
        }
    }

    fn send(&mut self, action: Action) -> Result<Reply, String> {
        self.store.dispatch(
            self.request(action),
            &mut self.library,
            &mut self.workspace,
            None,
        )
    }

    fn view(&mut self, action: Action) -> Result<Box<View>, String> {
        match self.send(action)? {
            Reply::Dialog { view } => Ok(view),
            _ => Err("Expected an open dialog".into()),
        }
    }
}

fn add_group() -> Action {
    Action::Edit {
        change: Change::AddGroup {
            item: Item::Group {
                name: "Test".into(),
                visible: true,
                icon: String::new(),
            },
        },
    }
}

#[test]
fn cancel_reset_and_defaults_only_touch_the_private_draft() -> Check {
    let dir = tempdir()?;
    let home = dir.path().join("home");
    let user = dir.path().join("user");
    fs::create_dir_all(home.join("help"))?;
    fs::create_dir(&user)?;
    fs::write(home.join("COMPREGY.TCR"), "[!Installed]\n")?;
    fs::write(home.join("help/COMPREGY.bak"), "[!Backup]\n")?;
    fs::write(user.join("Mine.tcr"), "[!Mine]\n")?;
    let mut e = Editor::open(Some(&home), &user)?;
    let previous = e.library.snapshot().revision;
    assert!(matches!(e.send(Action::Open),Err(why) if why.contains("already open")));
    let backup = e.view(Action::Defaults)?;
    assert_eq!(backup.active, Some(1));
    assert!(backup.dirty);
    assert!(matches!(&backup.rows[0].item,Item::Group{name,..} if name=="Backup"));
    let reset = e.view(Action::Reset)?;
    assert!(!reset.dirty);
    assert!(matches!(&reset.rows[0].item,Item::Group{name,..} if name=="Mine"));
    e.send(Action::Select { id: 0 })?;
    assert!(matches!(e.send(add_group()),Err(why) if why.contains("read-only")));
    assert!(
        e.send(Action::Create {
            name: "../evil".into()
        })
        .is_err()
    );
    e.send(Action::Create {
        name: "Other".into(),
    })?;
    let browse = e.request(Action::Browse);
    assert!(e.store.wants_macro(&browse)?);
    let outside = user.join("Outside.tsm");
    fs::write(&outside, b"{}")?;
    assert!(
        matches!(e.store.dispatch(browse,&mut e.library,&mut e.workspace,Some(&outside)),Err(why) if why.contains("MACROLIB"))
    );
    assert!(e.view(Action::Browse)?.picked.is_none());
    e.send(add_group())?;
    e.send(Action::Select { id: 1 })?;
    e.send(Action::DeleteFile)?;
    e.send(Action::Close)?;
    assert_eq!(e.library.snapshot().revision, previous);
    assert!(!user.join("Other.tcr").exists());
    assert_eq!(fs::read(user.join("Mine.tcr"))?, b"[!Mine]\n");
    assert_eq!(fs::read(home.join("COMPREGY.TCR"))?, b"[!Installed]\n");
    Ok(())
}

#[test]
fn protects_includes_and_only_removes_unreferenced_files_on_ok() -> Check {
    let dir = tempdir()?;
    let root = dir.path();
    fs::write(root.join("COMPREGY.TCR"), "%Second.tcr\n")?;
    fs::write(root.join("Second.tcr"), "[!Second]\n")?;
    fs::write(root.join("Third.tcr"), "[!Third]\n")?;
    let mut e = Editor::open(None, root)?;
    assert!(matches!(e.send(Action::DeleteFile),Err(why) if why.contains("first")));
    let view = e.view(Action::Select { id: 1 })?;
    let id = |name: &str| {
        view.files
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.id)
            .ok_or("missing file")
    };
    e.send(Action::Select {
        id: id("Second.tcr")?,
    })?;
    assert!(matches!(e.send(Action::DeleteFile),Err(why) if why.contains("included")));
    e.send(Action::Select {
        id: id("Third.tcr")?,
    })?;
    assert!(e.view(Action::DeleteFile)?.dirty);
    assert!(root.join("Third.tcr").exists());
    e.send(Action::Save)?;
    assert!(!root.join("Third.tcr").exists());
    assert_eq!(fs::read(root.join("Second.tcr"))?, b"[!Second]\n");
    Ok(())
}

#[test]
fn rechecks_duplicate_bindings_before_publish_and_refuses_missing_drawings() -> Check {
    let dir = tempdir()?;
    let file = dir.path().join("Mine.TCR");
    let symbol = dir.path().join("devices.ddb");
    let bytes = b"[!Parts]\r\noriginal,61002,TFixture,Imported.dll,0,test/probe\r\n";
    fs::write(&file, bytes)?;
    fs::write(&symbol, crate::symbol_fixture::ddb(&[("61002", 4)], 0))?;
    let mut e = Editor::open(None, dir.path())?;
    let rev = e.library.snapshot().revision;
    let missing = Item::Component {
        name: "Missing".into(),
        code: 61003,
        handler: "TFixture".into(),
        source: "Imported.dll".into(),
        icon: 0,
        path: String::new(),
    };
    assert!(
        matches!(e.send(Action::Edit{change:Change::Add{parent:1,item:missing}}),Err(why) if why.contains("drawing"))
    );
    let after = e.view(Action::Edit {
        change: Change::Duplicate {
            id: 2,
            name: "Copied".into(),
        },
    })?;
    assert_eq!(after.rows.len(), 3);
    assert_eq!(fs::read(&file)?, bytes);
    fs::remove_file(&symbol)?;
    assert!(e.send(Action::Save).is_err());
    assert_eq!(fs::read(&file)?, bytes);
    assert_eq!(e.library.snapshot().revision, rev);
    fs::write(&symbol, crate::symbol_fixture::ddb(&[("61002", 4)], 0))?;
    let Reply::Saved { reload } = e.send(Action::Save)? else {
        return Err("missing reload".into());
    };
    assert_ne!(reload.library.revision, rev);
    let group = reload
        .library
        .groups
        .iter()
        .find(|g| g.registration.as_deref() == Some("Mine.TCR"))
        .ok_or("Missing accepted group")?;
    assert_eq!(group.entries.len(), 2);
    assert_eq!(e.library.component(&group.entries[1].key)?.id, "Copied");
    Ok(())
}

#[test]
fn macro_requires_a_native_drawing_and_persists_a_portable_reference() -> Check {
    let dir = tempdir()?;
    let home = dir.path().join("home");
    let user = dir.path().join("Catalog");
    fs::create_dir_all(home.join("MACROLIB"))?;
    let file = home.join("MACROLIB/Gain.tsm");
    let mut e = Editor::open(Some(&home), &user)?;
    e.send(Action::Create {
        name: "Custom".into(),
    })?;
    e.send(add_group())?;
    fs::write(&file, b"{}")?;
    assert!(
        matches!(bindings::picked_macro(&e.library, &file), Err(why) if why.contains("embedded"))
    );

    // Reuse the two-pin test device without its DDB header and end record.
    let ddb = crate::symbol_fixture::ddb(&[("Gain", 4)], 0);
    let mut bytes = ddb[..11].to_vec();
    bytes.extend_from_slice(&[2, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0]); // descriptor
    bytes.extend_from_slice(&[9, 1, 0x18, 0]); // native Spice Macro
    let mut data = vec![0; 16]; // two short strings, three lengths and two flags
    data.extend_from_slice(&0x0102_u16.to_le_bytes());
    data.extend_from_slice(&ddb[19..ddb.len() - 8]);
    bytes.extend_from_slice(&u32::try_from(data.len())?.to_le_bytes());
    bytes.extend_from_slice(&data);
    bytes.extend_from_slice(&ddb[ddb.len() - 8..]);
    fs::write(&file, bytes)?;
    let request = e.request(Action::Browse);
    let Reply::Dialog { view } =
        e.store
            .dispatch(request, &mut e.library, &mut e.workspace, Some(&file))?
    else {
        return Err("Missing browse response".into());
    };
    let item = view.picked.ok_or("Missing macro")?;
    e.send(Action::Edit {
        change: Change::Add { parent: 1, item },
    })?;
    e.send(Action::Save)?;
    assert!(
        fs::read_to_string(user.join("Custom.tcr"))?
            .contains(r"Gain,57,TMacroHandler,$TINA\MACROLIB\Gain.tsm")
    );
    Ok(())
}

#[test]
fn changed_owner_inventory_or_files_cannot_be_overwritten() -> Check {
    let dir = tempdir()?;
    let file = dir.path().join("Mine.tcr");
    fs::write(&file, "[!A]\n")?;
    for case in 0..3 {
        let mut e = Editor::open(None, dir.path())?;
        let stale = e.request(Action::Save);
        e.send(add_group())?;
        assert!(
            e.store
                .dispatch(stale, &mut e.library, &mut e.workspace, None)
                .is_err()
        );
        match case {
            0 => {
                e.workspace.new_document(false);
            }
            1 => {
                e.workspace.replace_library(
                    &mut e.library,
                    ComponentLibrary::with_user_catalogue(None, dir.path()),
                );
            }
            _ => fs::write(&file, "[!External]\n")?,
        }
        assert!(matches!(e.send(Action::Save),Err(why) if why.contains("changed")));
        e.send(Action::Close)?;
        assert_eq!(
            fs::read_to_string(&file)?,
            if case == 2 { "[!External]\n" } else { "[!A]\n" }
        );
    }
    Ok(())
}
