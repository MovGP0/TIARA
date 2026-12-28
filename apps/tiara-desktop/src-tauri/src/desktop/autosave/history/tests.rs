use super::*;
type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn interrupted_session_prompts_once_and_clean_exit_preserves_manual_history() -> Test {
    let dir = tempfile::tempdir()?;
    let mut second = History::new(dir.path().into());
    let id = {
        let mut first = History::new(dir.path().into());
        first.save(Path::new("One.tsm"), b"dirty", 5)?;
        let rows = second.entries()?;
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].interrupted);
        rows[0].id.clone()
        // Simulate process loss by dropping the handle without finish.
    };
    assert!(second.entries()?[0].interrupted);
    assert_eq!(second.read(&id)?.2, b"dirty");
    second.save(Path::new("Two.tiara-pcb"), b"board", 5)?;
    second.finish();
    assert!(second.save(Path::new("One.tsm"), b"too late", 5).is_err());
    let mut next = History::new(dir.path().into());
    let entries = next.entries()?;
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().all(|row| !row.interrupted));
    assert!(entries.iter().any(|row| row.kind == Kind::Board));
    Ok(())
}

#[test]
fn rotation_respects_other_writers_and_pending_recoveries() -> Test {
    let dir = tempfile::tempdir()?;
    let mut first = History::new(dir.path().into());
    let mut second = History::new(dir.path().into());
    let path = Path::new("One.tsm");
    first.save(path, b"first window", 1)?;
    let id = first.entries()?[0].id.clone();
    second.save(path, b"second window", 1)?;
    assert_eq!(second.read(&id)?.2, b"first window");
    drop(first);
    second.save(path, b"edit", 1)?;
    assert_eq!(second.read(&id)?.2, b"first window");
    assert_eq!(second.entries()?.len(), 2);
    second.finish();
    let mut third = History::new(dir.path().into());
    third.save(path, b"later", 1)?;
    assert_eq!(third.entries()?.len(), 1);
    Ok(())
}

#[test]
fn rotation_keeps_distinct_generations_per_path_and_ignores_partial_files() -> Test {
    let dir = tempfile::tempdir()?;
    let mut store = History::new(dir.path().into());
    let source = Path::new("one/Circuit.tsc");
    let other = Path::new("two/Circuit.tsc");
    store.save(source, b"old", 2)?;
    let oldest = store.entries()?[0].id.clone();
    store.save(source, b"old", 2)?;
    assert_eq!(store.entries()?[0].id, oldest);
    store.save(other, b"unrelated", 2)?;
    store.save(source, b"middle", 2)?;
    fs::write(dir.path().join("partial.tmp"), b"unfinished")?;
    fs::write(dir.path().join("junk.tas"), b"unfinished")?;
    assert!(store.save(source, b"", 1).is_err());
    assert_eq!(store.read(&oldest)?.2, b"old");
    store.save(source, b"latest", 2)?;
    assert!(store.read(&oldest).is_err());
    assert_eq!(store.entries()?.len(), 3);
    store.save(source, b"latest", 1)?;
    let retained = store.entries()?;
    assert_eq!(retained.len(), 2);
    for row in retained {
        let (_, path, data) = store.read(&row.id)?;
        if path == source {
            assert_eq!(data, b"latest");
        } else {
            assert_eq!(path, other);
            assert_eq!(data, b"unrelated");
        }
    }
    assert!(dir.path().join("junk.tas").exists());
    Ok(())
}

#[test]
fn corrupt_or_replaced_generation_and_invalid_ids_cannot_be_restored() -> Test {
    use std::io::{Seek, SeekFrom};
    let dir = tempfile::tempdir()?;
    let mut store = History::new(dir.path().into());
    store.save(Path::new("Mine.tsm"), b"payload", 3)?;
    let id = store.entries()?[0].id.clone();
    let file = path(dir.path(), &id)?;
    let mut stream = fs::OpenOptions::new().write(true).open(&file)?;
    stream.seek(SeekFrom::End(-1))?;
    stream.write_all(b"!")?;
    drop(stream);
    assert!(matches!(store.read(&id),Err(why) if why.contains("Damaged")));
    assert!(store.read("../mine.tsm").is_err());
    fs::write(file, b"truncated")?;
    assert!(store.entries()?.is_empty());
    assert!(store.read(&id).is_err());
    Ok(())
}
