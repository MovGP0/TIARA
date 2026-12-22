use super::*;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrder};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "tiara-library-refresh-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, AtomicOrder::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn catalogue(&self) -> PathBuf {
        self.0.join("Catalog")
    }

    fn published(&self) -> PathBuf {
        self.catalogue().join("SpiceIndexes").join(INDEX_FILE)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pair(source: &Path, name: &str) {
    fs::create_dir_all(source).unwrap();
    fs::write(
        source.join("same.lib"),
        format!(".SUBCKT {name} IN OUT\nR1 IN OUT 1k\n.ENDS\n"),
    )
    .unwrap();
    fs::write(
        source.join("same.tld"),
        format!("Maker\nSUBCKT {name} IN OUT DEV:Owned [OpAmp]\n"),
    )
    .unwrap();
}

#[test]
fn roots_with_identical_file_names_have_independent_caches_and_one_publication() {
    let fixture = Fixture::new();
    let root = fixture.0.join("installed");
    let second = fixture.0.join("other");
    let installed = device_catalogue::folder_in(&root);
    let migrated = fixture.catalogue().join(MIGRATED_SPICE_FOLDER);
    pair(&installed, "ZZZ");
    pair(&migrated, "AAA");
    pair(&device_catalogue::folder_in(&second), "BBB");
    let mut workspace = Workspace::default();
    let mut library = ComponentLibrary::with_user_catalogue(Some(&root), &fixture.catalogue());
    let previous = library.snapshot().revision;
    let first = library.prepare_reload(Some(Mode::Recompile)).unwrap();
    assert!(!fixture.published().exists());
    let result = first.publish(&mut workspace, &mut library).unwrap();
    assert!(result.message.contains("compiled 2, reused 0"));
    assert_ne!(result.library.revision, previous);
    assert_eq!(result.library.total_models, 2);
    let names = || {
        Index::read(&fixture.published()).unwrap().tables()[0]
            .iter()
            .map(|row| row.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(), [b"AAA", b"ZZZ"]);
    for (mode, counts) in [
        (Mode::Recompile, "compiled 0, reused 2"),
        (Mode::Rebuild, "compiled 2, reused 0"),
    ] {
        let result = library
            .prepare_reload(Some(mode))
            .unwrap()
            .publish(&mut workspace, &mut library)
            .unwrap();
        assert!(result.message.contains(counts));
    }
    library = ComponentLibrary::with_user_catalogue(Some(&second), &fixture.catalogue());
    let result = library
        .prepare_reload(Some(Mode::Recompile))
        .unwrap()
        .publish(&mut workspace, &mut library)
        .unwrap();
    assert!(result.message.contains("compiled 1, reused 1"));
    assert_eq!(names(), [b"AAA", b"BBB"]);
    for folder in [&installed, &migrated] {
        assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
    }
}

#[test]
fn failed_second_source_and_failed_publication_keep_previous_inventory() {
    let fixture = Fixture::new();
    let root = fixture.0.join("installed");
    let installed = device_catalogue::folder_in(&root);
    let migrated = fixture.catalogue().join(MIGRATED_SPICE_FOLDER);
    pair(&installed, "ORIGINAL");
    let mut library = ComponentLibrary::with_user_catalogue(Some(&root), &fixture.catalogue());
    let mut workspace = Workspace::default();
    let mode = Some(Mode::Rebuild);
    library
        .prepare_reload(mode)
        .unwrap()
        .publish(&mut workspace, &mut library)
        .unwrap();
    let previous = library.snapshot().revision;
    let published = fs::read(fixture.published()).unwrap();
    pair(&installed, "NEW");
    pair(&migrated, "PROTECTED");
    fs::write(migrated.join("same.lib"), "<Encrypted Library>\n").unwrap();
    let error = library.prepare_reload(mode).err().unwrap().to_string();
    assert!(error.contains("same.lib") && error.contains("encrypted"));
    assert_eq!(fs::read(fixture.published()).unwrap(), published);
    assert_eq!(library.snapshot().revision, previous);
    let mut pending = library.prepare_reload(None).unwrap();
    pending.index = Some(Publication {
        path: fixture.catalogue(),
        bytes: vec![],
        message: String::new(),
    });
    assert!(pending.publish(&mut workspace, &mut library).is_err());
    assert_eq!(library.snapshot().revision, previous);
    assert_eq!(
        library
            .prepare_reload(None)
            .unwrap()
            .publish(&mut workspace, &mut library)
            .unwrap()
            .library
            .total_models,
        2
    );
}

#[test]
fn current_native_aggregate_is_reusable_but_cannot_mask_newer_protected_source() {
    let fixture = Fixture::new();
    let root = fixture.0.join("installed");
    let installed = device_catalogue::folder_in(&root);
    pair(&installed, "LOCKED");
    fs::write(installed.join("same.lib"), "<Encrypted Library>\n").unwrap();
    let path = root.join(INDEX_FILE);
    let rows =
        tiara_circuit::spice_macro_index::compile_readable_spice(b".SUBCKT LOCKED A B\n.ENDS\n")
            .unwrap();
    let original = Index::from_tables(rows).encode().unwrap();
    fs::write(&path, &original).unwrap();
    let normal = || prepare(Some(&root), &fixture.catalogue(), Mode::Recompile);
    assert_eq!(normal().unwrap().bytes, original);
    assert!(prepare(Some(&root), &fixture.catalogue(), Mode::Rebuild).is_err());
    assert!(prepare(Some(&root), &root.join("Catalog"), Mode::Recompile).is_err());
    assert!(!root.join("Catalog").exists());
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();
    assert!(normal().err().unwrap().to_string().contains("same.lib"));
}

#[cfg(windows)]
#[test]
fn native_word_order_matches_the_installed_tables() {
    assert_eq!(compare_names(b"ab", b"AB"), Ordering::Equal);
    assert_eq!(compare_names(b"A_B", b"AA"), Ordering::Less);
    let Some(root) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let root = PathBuf::from(root);
    let path = root.join(INDEX_FILE);
    if path.is_file() {
        let index = Index::read(&path).unwrap();
        let source = device_catalogue::folder_in(&root);
        if source.is_dir() && installed_index(&source).unwrap().is_some() {
            let fixture = Fixture::new();
            let pending = prepare(Some(&root), &fixture.catalogue(), Mode::Recompile).unwrap();
            assert!(pending.message.contains("compiled 0, reused 1"));
            assert_eq!(
                Index::decode(&pending.bytes).unwrap().tables(),
                index.tables()
            );
        }
        for table in index.tables() {
            assert!(
                table.is_sorted_by(|left, right| compare_names(&left.name, &right.name).is_le())
            );
        }
    }
}
