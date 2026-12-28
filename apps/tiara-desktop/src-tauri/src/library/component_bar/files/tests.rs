use super::{Files, disk::Limits, validate_name};
use std::fs;
use std::path::Path;
use tempfile::tempdir;

type Checked = Result<(), Box<dyn std::error::Error>>;

fn desired() -> Vec<(String, Vec<u8>)> {
    [
        ("Old.TCR", b"; edited\r\n".to_vec()),
        ("New.tcr", b"; created".to_vec()),
        ("Same.tcr", vec![b';', 0xe9]),
    ]
    .map(|(name, bytes)| (name.to_owned(), bytes))
    .into()
}

fn fixture(user: &Path) -> Checked {
    fs::create_dir(user)?;
    fs::write(user.join("Old.TCR"), b"; original")?;
    fs::write(user.join("Delete.tcr"), b"; unwanted")?;
    fs::write(user.join("Same.tcr"), [b';', 0xe9])?;
    fs::write(user.join("Other.ddb"), b"unrelated")?;
    Ok(())
}

#[test]
fn real_case_and_two_primary_registries_follow_the_runtime_order() -> Checked {
    let dir = tempdir()?;
    let installed = dir.path().join("installed");
    let user = dir.path().join("private");
    fs::create_dir_all(installed.join("Help"))?;
    fs::create_dir_all(user.join("nested"))?;
    fs::write(installed.join("a.tcr"), b"first")?;
    fs::write(installed.join("COMPREGY.TCR"), b"installed")?;
    fs::write(user.join("b.Tcr"), b"second")?;
    fs::write(user.join("compregy.tcr"), b"user")?;
    fs::write(user.join("nested/child.tcr"), b"not a tab")?;
    let files = Files::open(Some(&installed), &user)?;
    assert_eq!(
        files
            .entries()
            .iter()
            .map(|e| (e.name.as_str(), e.installed))
            .collect::<Vec<_>>(),
        [
            ("compregy.tcr", false),
            ("a.tcr", true),
            ("b.Tcr", false),
            ("COMPREGY.TCR", true)
        ]
    );
    assert!(matches!(files.backup(), Err(why) if why.contains("COMPREGY.bak")));
    fs::write(installed.join("Help/CompRegy.BAK"), b"factory")?;
    assert_eq!(files.backup()?, b"factory");
    files.publish(&[("compregy.tcr".into(), b"private".to_vec())], || Ok(()))?;
    assert_eq!(fs::read(installed.join("COMPREGY.TCR"))?, b"installed");
    assert_eq!(fs::read(user.join("compregy.tcr"))?, b"private");
    assert_eq!(fs::read(user.join("nested/child.tcr"))?, b"not a tab");
    Ok(())
}

#[test]
fn unsafe_names_and_case_collisions_never_reach_the_catalogue() -> Checked {
    assert_eq!(validate_name("Analog")?, "Analog.tcr");
    assert_eq!(validate_name("My v1.2.TCR")?, "My v1.2.TCR");
    for name in [
        "",
        ".tcr",
        "..",
        " test",
        "test.",
        "test .tcr",
        "A\0B",
        "x:alt",
        "//host",
        r"..\file.tcr",
        "file.tcr/b.tcr",
        "C:foo",
        "a?b",
        "second.txt",
        "a.tcr ",
        "LPT2",
        "Com9.foo.tcr",
        "aux.tcr",
        "CONOUT$",
        "nul",
        "lpt².tcr",
        &"ä".repeat(126),
    ] {
        assert!(validate_name(name).is_err(), "{name:?}");
    }
    let dir = tempdir()?;
    let installed = dir.path().join("shared");
    let user = dir.path().join("private");
    fs::create_dir(&installed)?;
    fs::write(installed.join("Factory.TCR"), b"existing")?;
    assert!(Files::open(Some(&installed), &installed).is_err());
    let files = Files::open(Some(&installed), &user)?;
    for names in [
        vec!["factory.tcr"],
        vec!["a.tcr", "A.TCR"],
        vec!["../a.tcr"],
        vec!["noext"],
    ] {
        let changes: Vec<_> = names
            .into_iter()
            .map(|name| (name.into(), vec![]))
            .collect();
        assert!(files.publish(&changes, || Ok(())).is_err());
        assert!(!user.exists());
    }
    files.publish(&[("Extra.TCR".to_owned(), vec![])], || Ok(()))?;
    assert!(user.join("Extra.TCR").is_file());
    Ok(())
}

#[test]
fn rejected_reload_restores_replacements_deletions_and_new_files_for_retry() -> Checked {
    let dir = tempdir()?;
    let user = dir.path().join("Catalog");
    fixture(&user)?;
    let saved = Files::open(None, &user)?;
    let error = saved.publish(&desired(), || {
        assert_eq!(
            fs::read(user.join("Old.TCR")).map_err(|why| why.to_string())?,
            b"; edited\r\n"
        );
        assert!(!user.join("Delete.tcr").exists());
        assert!(user.join("New.tcr").exists());
        Err::<(), _>("The workspace changed.".to_owned())
    });
    assert_eq!(error, Err("The workspace changed.".to_owned()));
    assert_eq!(Files::open(None, &user)?.entries(), saved.entries());
    assert_eq!(fs::read_dir(&user)?.count(), 4);
    assert_eq!(saved.publish(&desired(), || Ok(42))?, 42);
    assert_eq!(fs::read(user.join("Same.tcr"))?, [b';', 0xe9]);
    assert_eq!(fs::read(user.join("Other.ddb"))?, b"unrelated");
    assert!(!user.join("Delete.tcr").exists());
    assert_eq!(fs::read_dir(&user)?.count(), 4);
    Ok(())
}

#[test]
fn external_edits_survive_failed_rollback_and_unrelated_files_still_revert() -> Checked {
    let dir = tempdir()?;
    let user = dir.path().join("Catalog");
    fixture(&user)?;
    let saved = Files::open(None, &user)?;
    let error = saved.publish(&desired(), || {
        fs::write(user.join("Old.TCR"), "external").map_err(|why| why.to_string())?;
        Err::<(), _>("reload failed".to_owned())
    });
    assert!(matches!(error,Err(why) if why.contains("Rollback")));
    assert_eq!(fs::read(user.join("Old.TCR"))?, b"external");
    assert_eq!(fs::read(user.join("Delete.tcr"))?, b"; unwanted");
    assert!(!user.join("New.tcr").exists());
    Ok(())
}

#[test]
fn stale_catalogues_and_linked_installation_files_fail_before_publication() -> Checked {
    let dir = tempdir()?;
    let installed = dir.path().join("install");
    let user = dir.path().join("catalog");
    fixture(&user)?;
    fs::create_dir(&installed)?;
    let shared = installed.join("A.tcr");
    fs::write(&shared, b"old")?;
    let saved = Files::open(Some(&installed), &user)?;
    fs::write(&shared, b"new")?;
    assert!(saved.publish(&desired(), || Ok(())).is_err());
    fs::write(&shared, b"old")?;
    fs::write(user.join("Added.tcr"), b"new")?;
    assert!(saved.publish(&desired(), || Ok(())).is_err());
    fs::remove_file(user.join("Added.tcr"))?;
    fs::write(user.join("Same.tcr"), b"changed")?;
    assert!(saved.publish(&desired(), || Ok(())).is_err());
    assert_eq!(fs::read(user.join("Old.TCR"))?, b"; original");
    assert_eq!(fs::read(user.join("Same.tcr"))?, b"changed");
    fs::hard_link(&shared, user.join("Alias.tcr"))?;
    assert!(Files::open(Some(&installed), &user).is_err());
    assert_eq!(fs::read(&shared)?, b"old");
    Ok(())
}

#[cfg(unix)]
#[test]
fn links_in_paths_and_replaced_tabs_do_not_redirect_edits() -> Checked {
    use std::os::unix::fs::symlink;
    let dir = tempdir()?;
    let user = dir.path().join("Catalog");
    fixture(&user)?;
    let files = Files::open(None, &user)?;
    let alias = dir.path().join("Alias");
    symlink(&user, &alias)?;
    assert!(Files::open(None, &alias.join("nested")).is_err());
    let external = dir.path().join("Other.tcr");
    fs::write(&external, b"; original")?;
    fs::remove_file(user.join("Old.TCR"))?;
    symlink(&external, user.join("Old.TCR"))?;
    assert!(files.publish(&desired(), || Ok(())).is_err());
    assert_eq!(fs::read(&external)?, b"; original");
    Ok(())
}

#[test]
fn bounded_snapshot_and_output_reject_truncation_or_binary_data() -> Checked {
    let dir = tempdir()?;
    let user = dir.path().join("Catalog");
    fixture(&user)?;
    let original = Files::open(None, &user)?;
    for bad in [
        vec![0],
        vec![b'x'; 8193],
        vec![b'\n'; 100_000],
        vec![b'x'; 4 * 1024 * 1024 + 1],
    ] {
        assert!(
            original
                .publish(&[("Test.tcr".into(), bad)], || Ok(()))
                .is_err()
        );
    }
    let mut limits = Limits::default();
    let chunk = [vec![b'a'; 8191], vec![b'\n']].concat().repeat(512);
    for _ in 0..4 {
        limits.check("Part.tcr", &chunk)?;
    }
    assert!(limits.check("Last.tcr", b"x").is_err());
    assert_eq!(Files::open(None, &user)?.entries(), original.entries());
    fs::write(user.join("Huge.tcr"), vec![b'x'; 8193])?;
    assert!(Files::open(None, &user).is_err());
    Ok(())
}
