use super::{Kind, Task, TaskSet, linked_path};
use crate::macro_file::{self, Macro};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use tiara_circuit::schematic_document::{Pin, Point, Sheet, exam::Action};

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct Folder(PathBuf);

impl Folder {
    fn create(name: &str) -> std::io::Result<Self> {
        let path =
            std::env::temp_dir().join(format!("tiara-task-set-{}-{name}", std::process::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn task(kind: Kind) -> Task {
    Task {
        name: "R1".into(),
        prompt: "Which resistor has changed?".into(),
        file: "circuits/load.tsm".into(),
        version: 1,
        points: 20,
        advisor: true,
        kind,
    }
}

fn task_set(kind: Kind) -> TaskSet {
    TaskSet {
        title: "Measurements".into(),
        tasks: vec![task(kind)],
    }
}

const FIXED: Kind = Kind::Troubleshooting {
    random: false,
    faults_enabled: true,
    locked: true,
    editing: false,
};

fn circuit(value: &str) -> Checked<Sheet> {
    let mut sheet = Sheet::default();
    let pins = vec![
        Pin::new("1", Point::new(-1, 0)),
        Pin::new("2", Point::new(1, 0)),
    ];
    let id = sheet.place_pinned_with_value("R", Point::new(12, 4), pins, value);
    let version = sheet.edit_exam(0, Action::NewVersion)?;
    sheet.edit_exam(
        version,
        Action::SetFault {
            id: id.number(),
            value: "3k".into(),
        },
    )?;
    for (text, correct) in [("R1", true), ("R2", false)] {
        sheet.edit_exam(
            version,
            Action::SaveAnswer {
                index: None,
                text: text.into(),
                correct,
            },
        )?;
    }
    sheet.edit_exam(
        version,
        Action::SaveHint {
            index: None,
            insert: false,
            text: "Check R1.".into(),
            penalty: 25,
        },
    )?;
    Ok(sheet)
}

#[test]
fn exchanging_the_folder_preserves_order_scoring_and_linked_versions() -> Checked {
    let directory = Folder::create("exchange")?;
    let source = directory.0.join("original");
    let destination = directory.0.join("received");
    for (file, value) in [("circuits/load.tsm", "1k"), ("driver.TSM", "2k")] {
        macro_file::write(
            &source.join(file),
            &Macro {
                circuit: circuit(value)?.project_document(),
                ..Macro::default()
            },
        )?;
    }
    let mut set = task_set(Kind::Choice);
    set.tasks.push(Task {
        name: "Fault".into(),
        file: "driver.TSM".into(),
        points: 55,
        advisor: false,
        ..task(FIXED)
    });
    set.tasks.push(Task {
        name: "DC".into(),
        file: r"circuits\load.tsm".into(),
        version: 0,
        prompt: "Voltage across R1?".into(),
        ..task(Kind::Dc {
            value: -2.5,
            unit: "V".into(),
            tolerance: 2.0,
        })
    });
    set.tasks.push(Task {
        name: "AC".into(),
        points: 5,
        prompt: "Find the current phasor.".into(),
        ..task(Kind::Ac {
            value: 0.125,
            phase: -90.0,
            unit: "A".into(),
            tolerance: 0.25,
        })
    });
    set.tasks.swap(0, 1);
    let bytes = set.encode()?;
    let json: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(json["version"], 1);
    assert_eq!(json["set"]["tasks"][0]["kind"]["type"], "troubleshooting");
    assert_eq!(json["set"]["tasks"][0]["points"], 55);
    assert_eq!(json["set"]["tasks"][0]["advisor"], false);
    assert!(!std::str::from_utf8(&bytes)?.contains("Check R1."));
    fs::write(source.join("test.tiara-exam"), bytes)?;
    fs::rename(&source, &destination)?;
    let received = TaskSet::decode(&fs::read(destination.join("test.tiara-exam"))?)?;
    assert_eq!(received, set);
    let documents = received.load(&destination)?;
    received.validate(&documents)?;
    assert_eq!(documents[0].parts()[0].value, "2k");
    assert_eq!(documents[1].parts()[0].value, "1k");
    assert_eq!(documents[1], documents[2]);
    assert_eq!(
        documents[1]
            .exam()
            .version(1)
            .ok_or("no linked version")?
            .hints[0]
            .penalty,
        25
    );
    assert_eq!(documents[0].exam_preview(1)?.parts()[0].value, "3k");
    assert!(received.validate(&documents[..3]).is_err());
    fs::remove_file(destination.join("circuits/load.tsm"))?;
    assert!(
        received
            .load(&destination)
            .is_err_and(|e| e.contains("Task 2") && e.contains("load.tsm"))
    );
    fs::write(destination.join("circuits/load.tsm"), b"broken")?;
    assert!(received.load(&destination).is_err());
    Ok(())
}

#[test]
fn unknown_or_inconsistent_descriptors_are_rejected_before_opening_a_draft() -> Checked {
    let set = task_set(Kind::Choice);
    let record: Value = serde_json::from_slice(&set.encode()?)?;
    for (pointer, replacement) in [
        ("/format", json!("TINA")),
        ("/version", json!(2)),
        ("/set/tasks/0/points", json!(0)),
        ("/set/tasks/0/points", json!(1001)),
        ("/set/tasks/0/name", json!("x".repeat(31))),
        ("/set/tasks/0/prompt", json!(" ")),
        ("/set/tasks/0/kind/type", json!("unknown")),
        ("/set/tasks/0/file", json!("../x.tsm")),
        ("/set/tasks", json!([])),
    ] {
        let mut bad = record.clone();
        *bad.pointer_mut(pointer).ok_or("invalid test pointer")? = replacement;
        assert!(
            TaskSet::decode(&serde_json::to_vec(&bad)?).is_err(),
            "{pointer}"
        );
    }
    let mut many = set;
    many.tasks.resize(15, task(Kind::Choice));
    many.tasks[0].name = "Ω".repeat(30);
    many.encode()?;
    many.tasks.push(task(Kind::Choice));
    assert!(many.encode().is_err());
    Ok(())
}

#[test]
fn numeric_keys_require_finite_values_units_and_bounded_tolerances() {
    for (value, unit, tolerance) in [
        (f64::NAN, "V", 1.0),
        (1.0, "bogus", 1.0),
        (1.0, "A", -1.0),
        (1.0, "A", 101.0),
        (1.0, "A", f64::NAN),
    ] {
        assert!(
            task_set(Kind::Dc {
                value,
                unit: unit.into(),
                tolerance
            })
            .encode()
            .is_err()
        );
    }
    for (value, phase) in [(-1.0, 0.0), (1.0, f64::INFINITY)] {
        assert!(
            task_set(Kind::Ac {
                value,
                phase,
                unit: "V".into(),
                tolerance: 0.0
            })
            .encode()
            .is_err()
        );
    }
}

#[test]
fn missing_keys_or_ambiguous_faults_cannot_start_a_task() -> Checked {
    let mut sheet = circuit("1k")?;
    let mut choices = task_set(Kind::Choice);
    let check = |set: &TaskSet, sheet: &Sheet| set.validate(std::slice::from_ref(sheet.document()));
    choices.tasks[0].version = 2;
    assert!(check(&choices, &sheet).is_err());
    choices.tasks[0].version = 0;
    assert!(check(&choices, &sheet).is_err());
    choices.tasks[0].version = 1;
    sheet.edit_exam(
        1,
        Action::SaveAnswer {
            index: Some(0),
            text: "R1".into(),
            correct: false,
        },
    )?;
    assert!(check(&choices, &sheet).is_err());
    sheet.edit_exam(1, Action::DeleteAnswer { index: 0 })?;
    assert!(check(&choices, &sheet).is_err());
    let faults = task_set(FIXED);
    check(&faults, &sheet)?;
    let second = sheet.place_pinned("R", Point::new(4, 3), Vec::new());
    assert!(sheet.rename(second, "r1"));
    assert!(check(&faults, &sheet).is_err());
    assert!(sheet.rename(second, "R2"));
    check(&faults, &sheet)?;
    sheet.edit_exam(1, Action::RevertAll)?;
    assert!(check(&faults, &sheet).is_err());
    Ok(())
}

#[test]
fn original_troubleshooting_descriptors_keep_fixed_locked_faults() -> Checked {
    let set = task_set(FIXED);
    let mut old: Value = serde_json::from_slice(&set.encode()?)?;
    let kind = &mut old["set"]["tasks"][0]["kind"];
    *kind = json!({"type": "troubleshooting"});
    assert_eq!(TaskSet::decode(&serde_json::to_vec(&old)?)?, set);
    old["set"]["tasks"][0]["version"] = json!(0);
    assert!(TaskSet::decode(&serde_json::to_vec(&old)?).is_err());
    old["set"]["tasks"][0]["kind"] = json!({"type":"troubleshooting",
        "random":true, "faultsEnabled":false, "editing":true, "locked":false});
    let updated = TaskSet::decode(&serde_json::to_vec(&old)?)?;
    assert_eq!(serde_json::from_slice::<Value>(&updated.encode()?)?, old);
    old["set"]["tasks"][0]["kind"]["lock"] = json!(false);
    assert!(TaskSet::decode(&serde_json::to_vec(&old)?).is_err());
    Ok(())
}

#[test]
fn random_faults_exclude_empty_locked_and_stale_variants() -> Checked {
    let mut sheet = circuit("1k")?;
    let first = sheet.document().parts()[0].id;
    sheet.edit_exam(0, Action::NewVersion)?;
    let next = sheet.edit_exam(0, Action::NewVersion)?;
    let id = sheet.place_pinned_with_value(
        "R",
        Point::new(1, 2),
        vec![
            Pin::new("1", Point::new(-1, 0)),
            Pin::new("2", Point::new(1, 0)),
        ],
        "2k",
    );
    sheet.edit_exam(
        next,
        Action::SetFault {
            id: id.number(),
            value: "4k".into(),
        },
    )?;
    let random = task(Kind::Troubleshooting {
        random: true,
        faults_enabled: true,
        locked: true,
        editing: false,
    });
    assert_eq!(random.eligible_versions(sheet.document())?, [1, next]);
    sheet.select(first, false);
    sheet.set_selection_locked(true);
    assert_eq!(random.eligible_versions(sheet.document())?, [next]);
    assert!(task(FIXED).eligible_versions(sheet.document()).is_err());
    sheet.set_value(id, "4000");
    assert!(random.eligible_versions(sheet.document()).is_err());
    Ok(())
}

#[test]
fn draft_links_are_portable_and_relative() -> Checked {
    let folder = Folder::create("links")?;
    fs::create_dir(folder.0.join("folder.tsm"))?;
    assert!(linked_path(&folder.0, "folder.tsm").is_err());
    let mut set = task_set(Kind::Choice);
    for file in [
        "",
        "file.tsc",
        "/outside.tsm",
        "../a.tsm",
        r"C:\a.tsm",
        r"C:a.tsm",
        r"\\server\share\a.tsm",
        "folder/../a.tsm",
        r"folder\..\a.tsm",
        "a.tsm:other.tsm",
        "folder/.. /a.tsm",
        "a\nb.tsm",
    ] {
        set.tasks[0].file = file.into();
        assert!(set.encode().is_err(), "{file}");
    }
    Ok(())
}

#[cfg(any(unix, windows))]
#[test]
fn symlink_cannot_escape_the_set_directory() -> Checked {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    #[cfg(windows)]
    use std::os::windows::fs::symlink_file as symlink;
    let folder = Folder::create("escape")?;
    let base = folder.0.join("set");
    fs::create_dir(&base)?;
    let outside = folder.0.join("outside.tsm");
    fs::write(&outside, b"outside")?;
    let result = symlink(&outside, base.join("link.tsm"));
    #[cfg(windows)]
    if result
        .as_ref()
        .is_err_and(|why| why.raw_os_error() == Some(1314))
    {
        // Windows requires Developer Mode or the create-symbolic-link privilege.
        return Ok(());
    }
    result?;
    assert!(linked_path(&base, "link.tsm").is_err());
    Ok(())
}
