use super::*;
use crate::netlist_editor::tests::{change, open};
use crate::netlist_editor::{NetlistEditorCommand, NetlistSavePlan};
use tiara_core::netlist_viewer::{read_netlist, write_netlist};

static NEXT_FILE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

struct TestFile(PathBuf);

impl TestFile {
    fn new() -> Self {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder.join(format!(
            "netlist-open-{}-{}.cir",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        )))
    }
}

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn netlist_open_reads_real_utf8_without_changing_input_bytes_and_save_uses_the_adopted_path() {
    let file = TestFile::new();
    let source = "* UTF-8 Ω μ\r\nV1 1 0 5\r\n.END\r\n";
    write_netlist(&file.0, source).unwrap();
    let mut state = NetlistEditorState::default();
    let info = open(&mut state, "generated source");
    let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
        .unwrap()
        .unwrap();
    let prepared = state.prepare_open(&info.session, info.revision).unwrap();
    let read = read_netlist(&file.0)
        .map(|text| Some((file.0.clone(), text)))
        .map_err(|error| error.to_string());
    let info = state.finish_open(prepared, read).unwrap().unwrap();
    assert_eq!(std::fs::read(&file.0).unwrap(), source.as_bytes());
    assert_eq!(info.text, source);
    assert!(!info.modified);
    assert_eq!(state.document.file_name, file.0);
    assert_eq!(state.document.recent_files, std::slice::from_ref(&file.0));
    let text = "* replacement Ω\nR1 1 0 3k\n.END\n";
    let info = change(
        &mut state,
        &info,
        NetlistEditorCommand::Text {
            selection: None,
            text: text.into(),
        },
    )
    .unwrap()
    .unwrap();
    let NetlistSavePlan::Write(prepared) =
        state.prepare_save(&info.session, info.revision).unwrap()
    else {
        panic!("Opened source must own its saved file path");
    };
    state
        .finish_save(prepared, Some(&file.0), |request| {
            write_netlist(&request.path, &request.text).map_err(|error| error.to_string())
        })
        .unwrap();
    assert_eq!(std::fs::read(&file.0).unwrap(), text.as_bytes());
}

#[test]
fn netlist_open_invalid_utf8_and_missing_files_keep_the_previous_document_and_do_not_modify_inputs()
{
    for exists in [false, true] {
        let file = TestFile::new();
        let bytes = [0x66, 0x80, 0xff];
        if exists {
            std::fs::write(&file.0, bytes).unwrap();
        }
        let mut state = NetlistEditorState::default();
        let info = open(&mut state, "retained Ω source");
        let before = state.document.clone();
        let info = change(&mut state, &info, NetlistEditorCommand::OpenFile)
            .unwrap()
            .unwrap();
        let prepared = state.prepare_open(&info.session, info.revision).unwrap();
        let read = read_netlist(&file.0)
            .map(|text| Some((file.0.clone(), text)))
            .map_err(|error| error.to_string());
        let info = state.finish_open(prepared, read).unwrap().unwrap();
        assert!(info.file_error.is_some());
        assert!(!info.open_ready);
        assert_eq!(state.document, before);
        if exists {
            assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
        } else {
            assert!(!file.0.exists());
        }
    }
}
