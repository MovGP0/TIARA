use super::{MAX_DEPTH, MAX_FILE_BYTES, MAX_LINE_BYTES, Registry};
use std::fs;
use std::io::Result;
use std::path::PathBuf;

struct Fixture {
    folder: PathBuf,
    installation: PathBuf,
    user: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Result<Self> {
        let folder =
            std::env::temp_dir().join(format!("tiara-registries-{}-{name}", std::process::id()));
        let installation = folder.join("installation");
        let user = folder.join("user");
        fs::create_dir(&folder)?;
        fs::create_dir(&installation)?;
        fs::create_dir(&user)?;
        Ok(Self {
            folder,
            installation,
            user,
        })
    }

    fn load(&self) -> Registry {
        Registry::from_catalogues(Some(&self.installation), Some(&self.user))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn ids(bar: &Registry) -> Vec<&str> {
    bar.groups().iter().map(|g| g.id.as_str()).collect()
}

#[test]
fn discovery_exchanges_each_primary_with_the_first_file_and_keeps_standalone_files() -> Result<()> {
    let f = Fixture::new("order")?;
    fs::write(f.installation.join("A.tcr"), "[!first]")?;
    fs::write(f.installation.join("Compregy.TCR"), "[!main]")?;
    fs::write(f.installation.join("b.tcr"), "[!second]")?;
    fs::write(f.user.join("Compregy.tCr"), "[!local]")?;
    fs::write(f.user.join("A.tcr"), "[!different]")?;
    fs::write(f.user.join("other.tcr.bak"), "[!backup]")?;
    let bar = f.load();
    assert_eq!(ids(&bar), ["local", "second", "first", "different", "main"]);
    assert_eq!(bar.registration(0), Some("Compregy.tCr"));
    assert_eq!(bar.registration(4), None);
    assert!(bar.imported(3));
    assert!(!bar.imported(2));
    let once = Registry::from_catalogues(Some(&f.user), Some(&f.user));
    assert_eq!(ids(&once), ["local", "different"]);
    assert!(!once.imported(0));
    Ok(())
}

#[test]
fn includes_expand_once_in_place_relative_to_the_top_level_catalogue() -> Result<()> {
    let f = Fixture::new("includes")?;
    fs::create_dir(f.user.join("Parts"))?;
    fs::write(
        f.user.join("COMPREGY.TCR"),
        "[!first]\n%parts\\addon.TCR\n%Common.tcr\n[!last]\nr,9,T,A.dll,1",
    )?;
    fs::write(
        f.user.join("Parts/Addon.tcr"),
        "inherited,1,T,A.dll,1\n[!second]\n%COMMON.tcr\n%COMPREGY.TCR",
    )?;
    fs::write(
        f.user.join("Common.tcr"),
        "[$hidden]\n%./Common.tcr\nh,3,T,A.dll,1",
    )?;
    fs::write(
        f.user.join("unrelated.tcr"),
        "orphan,1,T,A.dll,1\n[!standalone]",
    )?;
    let bar = Registry::from_catalogues(None, Some(&f.user));
    assert_eq!(
        ids(&bar),
        ["first", "second", "hidden", "last", "standalone"]
    );
    assert_eq!(bar.registration(1), Some("Addon.tcr"));
    assert_eq!(bar.groups()[0].entries[0].id, "inherited");
    assert_eq!(bar.buttons(), 3);
    assert_eq!(bar.tabs().len(), 4);
    assert_eq!(
        bar.entry_for_key(&bar.entry_key(2, 0)).map(|e| e.code),
        Some(3)
    );
    assert_eq!(
        bar.entry_for_key(&bar.entry_key(3, 0)).map(|e| e.code),
        Some(9)
    );
    Ok(())
}

#[test]
fn imported_duplicates_do_not_shadow_installed_bindings_or_alias_variants() -> Result<()> {
    let f = Fixture::new("identity")?;
    fs::write(
        f.installation.join("compregy.tcr"),
        "[!group]\nx,9,T1,A.dll,1\n[!group]\nx,11,T2,A.dll,2\nfamily@10,12,T2,A.dll,2",
    )?;
    fs::write(
        f.user.join("compregy.tcr"),
        "[!group]\nx,10,T3,B.dll,3\nx,13,T4,C.dll,4\nx,13,T4,C.dll,4",
    )?;
    let bar = f.load();
    assert_eq!(bar.group_key(1), "group");
    assert_ne!(bar.group_key(0), bar.group_key(1));
    assert_ne!(bar.group_key(0), bar.group_key(2));
    assert_ne!(bar.group_key(1), bar.group_key(2));
    assert_eq!(bar.entry_key(1, 0), "x");
    assert_eq!(bar.entry_for_key("x").map(|e| e.code), Some(9));
    assert!(bar.entry_for_key("family@10").is_none());
    assert_ne!(bar.entry_key(0, 1), bar.entry_key(0, 2));
    for (group_index, group) in bar.groups().iter().enumerate() {
        for (index, entry) in group.entries.iter().enumerate() {
            let key = bar.entry_key(group_index, index);
            assert!(!key.contains('@'));
            assert_eq!(bar.entry_for_key(&key), Some(entry));
        }
    }
    assert_eq!(
        bar.entry_for_key(&bar.entry_key(0, 0))
            .map(|e| e.id.as_str()),
        Some("x")
    );
    Ok(())
}

#[test]
fn reordering_the_catalogue_cannot_redirect_a_saved_key() -> Result<()> {
    let f = Fixture::new("reorder")?;
    let path = f.user.join("Extra.tcr");
    fs::write(&path, "[!group]\nthing,10,T3,B.dll,3\nthing,11,T4,C.dll,4")?;
    let first = f.load();
    let old = first.entry_key(0, 0);
    fs::write(f.user.join("A.tcr"), "[!group]\nthing,10,T3,B.dll,3")?;
    fs::write(&path, "[!group]\nthing,11,T4,C.dll,4\nthing,10,T3,B.dll,3")?;
    let fresh = f.load();
    assert_eq!(first.group_key(0), fresh.group_key(1));
    assert_ne!(fresh.entry_key(0, 0), old);
    assert_eq!(fresh.entry_key(1, 1), old);
    assert_eq!(fresh.entry_for_key(&old).map(|e| e.code), Some(10));
    fs::write(&path, "[!group]\nthing,10,T3,Other.dll,3")?;
    assert!(f.load().entry_for_key(&old).is_none());
    Ok(())
}

#[test]
fn nested_include_limit_leaves_later_files_available() -> Result<()> {
    let f = Fixture::new("depth")?;
    fs::create_dir(f.user.join("nested"))?;
    fs::write(f.user.join("compregy.tcr"), "%nested/1.tcr")?;
    for level in 1..=MAX_DEPTH {
        fs::write(
            f.user.join(format!("nested/{level}.tcr")),
            format!("[!{level}]\n%nested/{}.tcr", level + 1),
        )?;
    }
    fs::write(f.user.join("later.tcr"), "[!later]")?;
    let bar = f.load();
    assert_eq!(bar.groups().len(), MAX_DEPTH);
    assert_eq!(bar.groups()[MAX_DEPTH - 1].id, "later");
    Ok(())
}

#[test]
fn excludes_unsafe_includes_binary_files_and_oversized_input() -> Result<()> {
    let f = Fixture::new("safety")?;
    let outside = f.folder.join("outside.tcr");
    fs::write(&outside, "[!outside]")?;
    fs::write(f.user.join("other.txt"), "[!unrelated]")?;
    fs::write(f.user.join("binary.tcr"), "[!binary]\n\0")?;
    fs::File::create(f.user.join("large.tcr"))?.set_len(MAX_FILE_BYTES + 1)?;
    fs::write(
        f.user.join("compregy.tcr"),
        format!(
            "%../outside.tcr\n%..\\outside.tcr\n%{}\n%other.txt\n[!{}]\n[!ok]",
            outside.display(),
            "x".repeat(MAX_LINE_BYTES)
        ),
    )?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, f.user.join("alias.tcr"))?;
        std::os::unix::fs::symlink(&f.folder, f.user.join("escape"))?;
        fs::write(f.user.join("include.tcr"), "%escape/outside.tcr")?;
        assert!(!Registry::from_catalogues(None, Some(&f.user.join("escape"))).is_loaded());
    }
    assert_eq!(ids(&f.load()), ["ok"]);
    Ok(())
}
