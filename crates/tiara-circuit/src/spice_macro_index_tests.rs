use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use super::{INDEX_FILE, Index, Record, RefreshMode, compile_readable_spice, refresh};

// Independent fixture with five tables at offsets 57, 79, 91, 93 and 105.
const INDEX: &[u8] = b"\x18Spice Library Index File\x05V1.30\x04TEST\x00\
    \x39\x00\x00\x00\x4f\x00\x00\x00\x5b\x00\x00\x00\x5d\x00\x00\x00\x69\x00\x00\x00\
    \x02\x00\x01A\x0a\x00\x00\x00\x05\x00\x00\x00\x01A\x20\x00\x00\x00\x07\x00\x00\x00\
    \x01\x00\x01Q\x03\x00\x00\x00\x04\x00\x00\x00\
    \x00\x00\
    \x01\x00\x01\x80\x09\x00\x00\x00\x02\x00\x00\x00\
    \x00\x00";

#[test]
fn all_native_tables_round_trip_with_duplicates_and_code_page_bytes() {
    let index = Index::decode(INDEX).unwrap();
    let tables = index.tables();
    assert_eq!(tables.each_ref().map(Vec::len), [2, 1, 0, 1, 0]);
    assert_eq!(
        tables[0],
        [
            Record {
                name: b"A".to_vec(),
                offset: 10,
                length: 5
            },
            Record {
                name: b"A".to_vec(),
                offset: 32,
                length: 7
            },
        ]
    );
    assert_eq!(tables[1][0].name, b"Q");
    assert_eq!(tables[3][0].name, [0x80]);
    assert_eq!(index.encode().unwrap(), INDEX);
}

#[test]
fn invalid_native_index_images_are_refused() {
    for end in 0..INDEX.len() {
        assert!(
            Index::decode(&INDEX[..end]).is_err(),
            "prefix of length {end}"
        );
    }

    let mut bytes = INDEX.to_vec();
    bytes[37] += 1;
    assert!(
        Index::decode(&bytes)
            .unwrap_err()
            .to_string()
            .contains("table offset")
    );
    assert_eq!(
        Index::decode_library(&bytes).unwrap(),
        Index::decode(INDEX).unwrap()
    );
    bytes[37] -= 1;
    bytes[58] = 0xff;
    assert!(
        Index::decode(&bytes)
            .unwrap_err()
            .to_string()
            .contains("Negative")
    );
    bytes[58] = 0;
    bytes.push(0);
    assert!(
        Index::decode(&bytes)
            .unwrap_err()
            .to_string()
            .contains("Unexpected bytes")
    );
}

struct Folders {
    root: PathBuf,
    source: PathBuf,
    destination: PathBuf,
}

impl Folders {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "tiara-spice-index-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        let source = root.join("source");
        let destination = root.join("indexes");
        fs::create_dir(&source).unwrap();
        fs::create_dir(&destination).unwrap();
        Self {
            root,
            source,
            destination,
        }
    }

    fn library(&self, stem: &str, body: &[u8]) {
        fs::write(self.source.join(format!("{stem}.lib")), body).unwrap();
        fs::write(
            self.source.join(format!("{stem}.TLD")),
            "Owned test library\n",
        )
        .unwrap();
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn age(path: &std::path::Path) {
    let file = fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(946_684_800))
        .unwrap();
}

#[test]
fn ordinary_refresh_reuses_current_tables_while_rebuild_recompiles_every_pair() {
    let folders = Folders::new();
    folders.library("one", b".MODEL B D(Is=1p)\n");
    folders.library("two", b".MODEL A D(Is=1p)\n");
    let run = |mode| refresh(&folders.source, &folders.destination, mode, Ord::cmp).unwrap();
    let first = run(RefreshMode::Recompile);
    assert_eq!((first.compiled, first.reused), (2, 0));
    let aggregate = Index::read(&first.index).unwrap();
    let rows = &aggregate.tables()[1];
    assert_eq!(
        rows.iter()
            .map(|row| row.name.as_slice())
            .collect::<Vec<_>>(),
        [b"A", b"B"]
    );
    age(&folders.destination.join("one.IND"));
    let incremental = run(RefreshMode::Recompile);
    assert_eq!((incremental.compiled, incremental.reused), (1, 1));
    let forced = run(RefreshMode::Rebuild);
    assert_eq!((forced.compiled, forced.reused), (2, 0));
    assert_eq!(Index::read(&forced.index).unwrap(), aggregate);
    assert!(!folders.source.join(INDEX_FILE).exists());
}

#[test]
fn a_current_external_sidecar_contributes_all_tables_without_compiling_its_library() {
    let folders = Folders::new();
    folders.library("owned", b"<Encrypted Library>\n");
    age(&folders.source.join("owned.lib"));
    fs::write(folders.source.join("OWNED.IND"), INDEX).unwrap();
    let report = refresh(
        &folders.source,
        &folders.destination,
        RefreshMode::Recompile,
        Ord::cmp,
    )
    .unwrap();
    assert_eq!((report.compiled, report.reused), (0, 1));
    assert_eq!(
        Index::read(&report.index).unwrap().tables(),
        Index::decode(INDEX).unwrap().tables()
    );
    assert_eq!(fs::read(folders.source.join("OWNED.IND")).unwrap(), INDEX);
}

#[test]
fn a_failing_pair_keeps_the_published_index_and_caches() {
    let folders = Folders::new();
    folders.library("a", b".MODEL A D(Is=1p)\n");
    folders.library("z", b".MODEL Z D(Is=1p)\n");
    let run = |mode| refresh(&folders.source, &folders.destination, mode, Ord::cmp);
    let report = run(RefreshMode::Recompile).unwrap();
    let aggregate = fs::read(&report.index).unwrap();
    let cache = fs::read(folders.destination.join("a.IND")).unwrap();
    folders.library("a", b".MODEL A D(Is=2p)\n");
    folders.library("z", b".SUBCKT Z a b\n");
    let error = run(RefreshMode::Rebuild).unwrap_err();
    assert!(error.to_string().contains("z.lib"));
    assert_eq!(fs::read(report.index).unwrap(), aggregate);
    assert_eq!(fs::read(folders.destination.join("a.IND")).unwrap(), cache);
}

#[test]
fn a_rebuild_keeps_the_index_if_a_descriptor_has_no_readable_macro_blocks() {
    let folders = Folders::new();
    folders.library("mixed", b".MODEL A D(Is=1p)\n");
    let run = |mode| refresh(&folders.source, &folders.destination, mode, Ord::cmp);
    let report = run(RefreshMode::Recompile).unwrap();
    let index = fs::read(&report.index).unwrap();
    for kind in ["VHDLMACRO", "SPARAMS1P", "SPARAMS2P", "TSMMACRO"] {
        fs::write(
            folders.source.join("mixed.TLD"),
            format!("Owned test library\n{kind} EXAMPLE MCU:EXAMPLE [ADDA]\n"),
        )
        .unwrap();
        let error = run(RefreshMode::Rebuild).unwrap_err().to_string();
        assert!(error.contains("mixed.TLD") && error.contains("require an external index"));
        assert_eq!(fs::read(&report.index).unwrap(), index);
    }
}

#[test]
fn rebuild_includes_the_touchstone_header_in_each_port_range() {
    let folders = Folders::new();
    let one = b"# Hz S RI R 50\r\n.sparams1p DUT/1mA\r\n100 0 0\r\n.ENDSPARAMS \r\n";
    let two = b"! second\n# MHz S MA R 50\n.SPARAMS2P DUT/1mA\n1 0 0 1 0 1 0 0 0\n.endsparams";
    folders.library("network", &[one.as_slice(), two].concat());
    fs::write(
        folders.source.join("network.TLD"),
        "Owned\nSPARAMS1P DUT/1mA\nSPARAMS2P DUT/1mA\n",
    )
    .unwrap();
    let report = refresh(
        &folders.source,
        &folders.destination,
        RefreshMode::Rebuild,
        Ord::cmp,
    )
    .unwrap();
    let index = Index::read(&report.index).unwrap();
    let tables = index.tables();
    assert_eq!(tables.each_ref().map(Vec::len), [0, 0, 1, 1, 0]);
    for (table, offset, length) in [(2, one.len(), two.len()), (3, 0, one.len())] {
        let row = &tables[table][0];
        assert_eq!(row.name, b"DUT/1MA");
        assert_eq!(row.offset as usize, offset);
        assert_eq!(row.length as usize, length);
    }
}

#[test]
fn hdl_ranges_exclude_separators_and_ignore_embedded_spice_cards() {
    let folders = Folders::new();
    let first = b".VHDLMACROBEGIN gate\r\n.MODEL PRIVATE D\r\n.VHDLMACROEND\r\n";
    let second = b".vhdlmacrobegin bit2\n-- example\n.vhdlmacroend\n";
    let spice = b".SUBCKT X A B\n.ENDS\n";
    folders.library(
        "mixed",
        &[first.as_slice(), b"\r\n", second, spice].concat(),
    );
    fs::write(
        folders.source.join("mixed.TLD"),
        "Owned\nVHDLMACRO gate\nVHDLMACRO bit2\nSUBCKT X\n",
    )
    .unwrap();
    let report = refresh(
        &folders.source,
        &folders.destination,
        RefreshMode::Rebuild,
        Ord::cmp,
    )
    .unwrap();
    let index = Index::read(&report.index).unwrap();
    let tables = index.tables();
    assert_eq!(tables.each_ref().map(Vec::len), [1, 0, 0, 0, 2]);
    let rows = &tables[4];
    assert_eq!(rows[0].name, b"BIT2");
    assert_eq!(rows[0].offset as usize, first.len() + 2);
    assert_eq!(rows[0].length as usize, second.len());
    assert_eq!(rows[1].name, b"GATE");
    assert_eq!(rows[1].offset, 0);
    assert_eq!(rows[1].length as usize, first.len());
}

#[test]
fn malformed_macro_blocks_never_publish_partial_records() {
    for input in [
        ".SPARAMS1P X\n",
        ".SPARAMS2P\n.ENDSPARAMS\n",
        ".VHDLMACROBEGIN A\n.ENDSPARAMS\n",
        ".VHDLMACROBEGIN A\n.VHDLMACROBEGIN B\n.VHDLMACROEND\n",
        ".ENDSPARAMS\n",
        ".VHDLMACROEND\n",
        ".SUBCKT A\n.SPARAMS2P B\n.ENDSPARAMS\n.ENDS\n",
    ] {
        assert!(compile_readable_spice(input.as_bytes()).is_err(), "{input}");
    }
}

#[test]
fn readable_special_macro_ranges_match_the_installed_index() {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let root = PathBuf::from(root);
    let source = crate::device_catalogue::folder_in(&root);
    if !root.join(INDEX_FILE).is_file() || !source.is_dir() {
        return;
    }
    let native = Index::read(&root.join(INDEX_FILE)).unwrap();
    for file in fs::read_dir(source).unwrap() {
        let path = file.unwrap().path();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("tld"))
        {
            continue;
        }
        let descriptor = crate::device_catalogue::decode(&fs::read(&path).unwrap());
        if !descriptor.lines().skip(1).any(|line| {
            matches!(
                line.split_whitespace().next(),
                Some("SPARAMS1P" | "SPARAMS2P" | "VHDLMACRO")
            )
        }) {
            continue;
        }
        let library = path.with_extension("lib");
        if !library.is_file() {
            continue;
        }
        let bytes = fs::read(&library).unwrap();
        if bytes.starts_with(crate::model_library::ENCRYPTED.as_bytes()) {
            continue;
        }
        let tables = compile_readable_spice(&bytes).unwrap();
        assert!(
            tables[2..].iter().any(|rows| !rows.is_empty()),
            "{}",
            library.display()
        );
        for (generated, installed) in tables[2..].iter().zip(&native.tables()[2..]) {
            for record in generated {
                assert!(
                    installed.contains(record),
                    "{} {record:?}",
                    library.display()
                );
            }
        }
    }
}

#[test]
fn empty_refresh_reports_missing_pairs_and_targets_only_the_destination() {
    let folders = Folders::new();
    fs::write(folders.source.join("orphan.lib"), b".MODEL A D\n").unwrap();
    fs::write(folders.source.join("other.tld"), "Owned\n").unwrap();
    let report = refresh(
        &folders.source,
        &folders.destination,
        RefreshMode::Rebuild,
        Ord::cmp,
    )
    .unwrap();
    assert_eq!(
        (report.compiled, report.reused, report.unpaired.len()),
        (0, 0, 2)
    );
    assert!(
        Index::read(&report.index)
            .unwrap()
            .tables()
            .iter()
            .all(Vec::is_empty)
    );
    assert!(
        refresh(
            &folders.source,
            &folders.source,
            RefreshMode::Rebuild,
            Ord::cmp
        )
        .is_err()
    );
    assert!(!folders.source.join(INDEX_FILE).exists());
}

#[test]
fn a_new_index_uses_checked_native_field_widths() {
    let mut tables = std::array::from_fn(|_| Vec::new());
    tables[4].push(Record {
        name: vec![b'X'; 255],
        offset: u32::MAX,
        length: 0,
    });
    let valid = Index::from_tables(tables.clone());
    assert_eq!(Index::decode(&valid.encode().unwrap()).unwrap(), valid);

    tables[4][0].name.push(b'X');
    assert!(
        Index::from_tables(tables)
            .encode()
            .unwrap_err()
            .to_string()
            .contains("255")
    );
}

#[test]
fn installed_spmacros_index_round_trips_byte_for_byte() {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let path = std::path::PathBuf::from(installation).join("SPMACROS.IND");
    if !path.is_file() {
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let index = Index::read(&path).unwrap();
    assert!(!index.tables()[0].is_empty());
    assert!(!index.tables()[1].is_empty());
    assert_eq!(index.encode().unwrap(), bytes);
}

#[test]
fn readable_index_ranges_keep_original_bytes_across_line_endings() {
    let prefix = b"\xef\xbb\xbf* Fixture library\r\n; .MODEL COMMENT D\r";
    let circuit = b".subckt Alpha in out\r\n.model internal D\r.subckt nested a b\r\n.ends nested\n.ends Alpha\r\n";
    let separator = b"\r\n  ";
    let model = b".MoDeL diode D(Is=1p\r\n* continuation comment\r+ N=1)\n\n";
    let bytes = [prefix.as_slice(), circuit, separator, model, b"* End\r\n"].concat();
    let tables = compile_readable_spice(&bytes).unwrap();
    assert_eq!(tables.each_ref().map(Vec::len), [1, 1, 0, 0, 0]);
    assert_eq!(tables[0][0].name, b"ALPHA");
    assert_eq!(tables[1][0].name, b"DIODE");
    assert_eq!(tables[0][0].offset as usize, prefix.len());
    assert_eq!(
        tables[1][0].offset as usize,
        prefix.len() + circuit.len() + separator.len()
    );
    for (record, expected) in [
        (&tables[0][0], circuit.as_slice()),
        (&tables[1][0], model.as_slice()),
    ] {
        let offset = record.offset as usize;
        assert_eq!(&bytes[offset..offset + record.length as usize], expected);
    }
}

#[test]
fn missing_names_unclosed_subcircuits_and_protected_libraries_are_refused() {
    for (bytes, error) in [
        (b".MODEL ; unnamed\n".as_slice(), "no name"),
        (b".SUBCKT broken a b\n", "no matching .ENDS"),
        (b".ENDS\n", "no matching .SUBCKT"),
        (b"<Encrypted Library>\r\n", "external index"),
        (b"\xff\xfe\x00", "Unsupported SPICE library encoding"),
    ] {
        assert!(
            compile_readable_spice(bytes)
                .unwrap_err()
                .to_string()
                .contains(error)
        );
    }
}

#[test]
fn readable_ranges_match_sample_rows_in_the_installed_index() {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let installation = std::path::PathBuf::from(installation);
    let index_path = installation.join("SPMACROS.IND");
    if !index_path.is_file() {
        return;
    }
    let index = Index::read(&index_path).unwrap();
    for (file, table, name) in [
        ("3pin_osc.lib", 0, b"MAX7375AXR185".as_slice()),
        ("40XX_SW_MUX.lib", 1, b"MHCNEN".as_slice()),
    ] {
        let source = crate::device_catalogue::folder_in(&installation).join(file);
        if source.is_file() {
            let bytes = std::fs::read(source).unwrap();
            let compiled = compile_readable_spice(&bytes).unwrap();
            let row = compiled[table].iter().find(|row| row.name == name).unwrap();
            assert!(
                index.tables()[table].contains(row),
                "native index has no matching range for {file}"
            );
        }
    }
}
