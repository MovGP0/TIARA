use std::cell::RefCell;

use super::*;

#[derive(Debug, Default)]
struct LifecycleHost {
    loaded: Vec<TestBlock>,
    filled: Vec<usize>,
    help_contexts: Vec<u32>,
    released: Vec<usize>,
}

impl ReconciliationLifecycleHost<TestBlock> for LifecycleHost {
    fn load_current_circuit(&mut self) -> Circuit<TestBlock> {
        Circuit {
            blocks: self.loaded.clone(),
            modified: false,
        }
    }

    fn fill_current_list(&mut self, circuit: &Circuit<TestBlock>) {
        self.filled.push(circuit.blocks.len());
    }

    fn set_help_context(&mut self, context: u32) {
        self.help_contexts.push(context);
    }

    fn release_circuit(&mut self, circuit: Circuit<TestBlock>) {
        self.released.push(circuit.blocks.len());
    }
}

#[test]
fn create_loads_the_current_circuit_fills_the_list_and_sets_the_help_context() {
    let mut host = LifecycleHost {
        loaded: vec![block("R1", "a", "m", 1.0, "p")],
        ..LifecycleHost::default()
    };

    let session = create_reconciliation_session(&mut host);

    assert_eq!(session.current().blocks.len(), 1);
    assert!(session.selected().is_empty());
    assert_eq!(host.filled, [1]);
    assert_eq!(host.help_contexts, [HELP_CONTEXT]);
    assert!(host.released.is_empty());
}

#[test]
fn destroy_releases_the_selected_circuit_before_the_current_one() {
    let mut host = LifecycleHost {
        loaded: vec![block("R1", "a", "m", 1.0, "p")],
        ..LifecycleHost::default()
    };
    let session = create_reconciliation_session(&mut host);

    destroy_reconciliation_session(
        session,
        Some(Circuit {
            blocks: vec![
                block("R2", "b", "m", 2.0, "q"),
                block("R3", "c", "m", 3.0, "r"),
            ],
            modified: false,
        }),
        &mut host,
    );

    assert_eq!(host.released, [2, 1]);
}

#[test]
fn destroy_skips_a_selected_circuit_that_was_never_picked() {
    let mut host = LifecycleHost::default();
    let session = create_reconciliation_session(&mut host);

    destroy_reconciliation_session(session, None, &mut host);

    assert_eq!(host.released, [0]);
}

#[derive(Debug, Clone, PartialEq)]
struct TestBlock {
    name: &'static str,
    suffix: &'static str,
    metadata: &'static str,
    timestamp: f64,
    payload: &'static str,
}

impl ReconciliationBlock for TestBlock {
    fn name_text(&self) -> &str {
        self.name
    }

    fn key_suffix(&self) -> &str {
        self.suffix
    }

    fn secondary_metadata(&self) -> &str {
        self.metadata
    }

    fn timestamp(&self) -> f64 {
        self.timestamp
    }

    fn reconcile_into(&self, current: &mut Self) {
        current.payload = self.payload;
    }
}

const fn block(
    name: &'static str,
    suffix: &'static str,
    metadata: &'static str,
    timestamp: f64,
    payload: &'static str,
) -> TestBlock {
    TestBlock {
        name,
        suffix,
        metadata,
        timestamp,
        payload,
    }
}

struct Picker {
    selection: CircuitSelection<TestBlock>,
}

impl CircuitSelectionSource<TestBlock> for Picker {
    type Error = &'static str;

    fn select_and_load(&mut self) -> Result<CircuitSelection<TestBlock>, Self::Error> {
        Ok(std::mem::replace(
            &mut self.selection,
            CircuitSelection::Cancelled,
        ))
    }
}

struct FailingPicker;

impl CircuitSelectionSource<TestBlock> for FailingPicker {
    type Error = &'static str;

    fn select_and_load(&mut self) -> Result<CircuitSelection<TestBlock>, Self::Error> {
        Err("load failed")
    }
}

#[test]
fn key_and_match_use_both_recovered_identity_fields() {
    let first = block("U1", "A", "m1", 1.0, "first");
    let second = block("U1", "B", "m1", 1.0, "second");
    let duplicate = block("U1", "A", "m2", 1.0, "duplicate");

    assert_eq!(
        reconciliation_key(&first),
        ReconciliationKey {
            name_text: "U1",
            key_suffix: "A",
        }
    );
    assert_eq!(find_current_row(&[first, second], &duplicate), Some(0));
}

#[test]
fn picker_selects_only_newer_rows_with_equal_key_and_metadata() {
    let current = Circuit {
        blocks: vec![block("U1", "A", "same", 10.0, "current")],
        modified: false,
    };
    let selected = Circuit {
        blocks: vec![
            block("U1", "A", "same", 11.0, "newer"),
            block("U1", "A", "same", 10.0, "equal"),
            block("U1", "A", "other", 12.0, "other metadata"),
            block("U2", "A", "same", 12.0, "missing"),
        ],
        modified: false,
    };
    let mut picker = Picker {
        selection: CircuitSelection::Accepted(Some(selected)),
    };
    let mut session = ReconciliationSession::new(current);

    let effect = session.pick_circuit(&mut picker);

    assert_eq!(
        effect,
        Ok(PickEffect {
            accepted: true,
            loaded: true,
        })
    );
    assert_eq!(
        session
            .selected()
            .iter()
            .map(|row| row.selected)
            .collect::<Vec<_>>(),
        vec![true, false, false, false]
    );
}

#[test]
fn picker_cancel_preserves_state_and_loader_errors_propagate() {
    let current = Circuit {
        blocks: vec![block("U1", "A", "same", 10.0, "current")],
        modified: false,
    };
    let mut session = ReconciliationSession::new(current);
    let mut initial_picker = Picker {
        selection: CircuitSelection::Accepted(Some(Circuit {
            blocks: vec![block("U1", "A", "same", 11.0, "selected")],
            modified: false,
        })),
    };
    assert!(session.pick_circuit(&mut initial_picker).is_ok());
    let before = session.selected().to_vec();
    let mut cancel_picker = Picker {
        selection: CircuitSelection::Cancelled,
    };

    let cancel_effect = session.pick_circuit(&mut cancel_picker);
    let load_error = session.pick_circuit(&mut FailingPicker);

    assert_eq!(
        cancel_effect,
        Ok(PickEffect {
            accepted: false,
            loaded: true,
        })
    );
    assert_eq!(session.selected(), before);
    assert_eq!(load_error, Err("load failed"));
}

#[test]
fn null_loader_result_keeps_rows_but_clears_loaded_object_state() {
    let current = Circuit {
        blocks: vec![block("U1", "A", "same", 10.0, "current")],
        modified: false,
    };
    let mut session = ReconciliationSession::new(current);
    let mut initial_picker = Picker {
        selection: CircuitSelection::Accepted(Some(Circuit {
            blocks: vec![block("U1", "A", "same", 11.0, "selected")],
            modified: false,
        })),
    };
    assert!(session.pick_circuit(&mut initial_picker).is_ok());
    let mut null_picker = Picker {
        selection: CircuitSelection::Accepted(None),
    };

    let effect = session.pick_circuit(&mut null_picker);

    assert_eq!(
        effect,
        Ok(PickEffect {
            accepted: true,
            loaded: false,
        })
    );
    assert!(!session.selected_circuit_loaded());
    assert_eq!(session.selected().len(), 1);
    assert!(session.selected()[0].selected);
}

#[test]
fn copy_reconciles_only_selected_rows_with_matching_metadata() {
    let current = Circuit {
        blocks: vec![
            block("U1", "A", "same", 10.0, "old one"),
            block("U2", "A", "same", 10.0, "old two"),
        ],
        modified: false,
    };
    let mut session = ReconciliationSession::new(current);
    session.selected = vec![
        SelectableBlock {
            block: block("U1", "A", "same", 11.0, "new one"),
            selected: true,
        },
        SelectableBlock {
            block: block("U2", "A", "other", 11.0, "new two"),
            selected: true,
        },
        SelectableBlock {
            block: block("U2", "A", "same", 11.0, "not selected"),
            selected: false,
        },
    ];

    let effect = session.copy_selected(true);

    assert_eq!(
        effect,
        CopyEffect {
            reconciled_rows: 1,
            refresh_current_list: true,
        }
    );
    assert!(session.current().modified);
    assert_eq!(session.current().blocks[0].payload, "new one");
    assert_eq!(session.current().blocks[1].payload, "old two");
}

#[test]
fn accept_without_changes_only_sets_the_modal_result() {
    let current = Circuit {
        blocks: vec![block("U1", "A", "same", 10.0, "working")],
        modified: false,
    };
    let mut live = Circuit {
        blocks: vec![block("U1", "A", "same", 9.0, "live")],
        modified: false,
    };
    let original_live = live.clone();
    let mut session = ReconciliationSession::new(current);

    let effect = session.accept(&mut live);

    assert_eq!(
        effect,
        CommitEffect {
            committed: false,
            reconciled_rows: 0,
        }
    );
    assert_eq!(live, original_live);
    assert!(!session.is_hidden());
    assert_eq!(session.modal_result(), Some(1));
}

#[test]
fn accept_transfers_the_modified_working_copy_into_the_live_circuit() {
    let current = Circuit {
        blocks: vec![
            block("U1", "A", "same", 10.0, "working one"),
            block("U2", "A", "same", 10.0, "working two"),
        ],
        modified: true,
    };
    let mut live = Circuit {
        blocks: vec![
            block("U1", "A", "same", 9.0, "live one"),
            block("U2", "A", "other", 9.0, "live two"),
        ],
        modified: false,
    };
    let mut session = ReconciliationSession::new(current);

    let effect = session.accept(&mut live);

    assert_eq!(
        effect,
        CommitEffect {
            committed: true,
            reconciled_rows: 1,
        }
    );
    assert!(live.modified);
    assert_eq!(live.blocks[0].payload, "working one");
    assert_eq!(live.blocks[1].payload, "live two");
    assert!(session.current().blocks.is_empty());
    assert!(session.is_hidden());
    assert_eq!(session.modal_result(), Some(1));
}

struct HelpResolver {
    requested_paths: RefCell<Vec<PathBuf>>,
}

impl LocalizedHelpResolver for HelpResolver {
    fn resolve(&self, base_path: &Path) -> PathBuf {
        self.requested_paths
            .borrow_mut()
            .push(base_path.to_path_buf());
        base_path.with_file_name("TINA_de.CHM")
    }
}

#[derive(Default)]
struct HelpRecorder {
    requests: Vec<(u32, PathBuf)>,
}

impl HelpDispatcher for HelpRecorder {
    fn show_context(&mut self, context: u32, help_file: &Path) {
        self.requests.push((context, help_file.to_path_buf()));
    }
}

#[test]
fn help_resolves_tina_chm_and_opens_context_1042() {
    let resolver = HelpResolver {
        requested_paths: RefCell::new(Vec::new()),
    };
    let mut dispatcher = HelpRecorder::default();

    open_help(Path::new("help"), &resolver, &mut dispatcher);

    assert_eq!(
        resolver.requested_paths.into_inner(),
        vec![PathBuf::from("help").join("TINA.CHM")]
    );
    assert_eq!(
        dispatcher.requests,
        vec![(HELP_CONTEXT, PathBuf::from("help").join("TINA_de.CHM"))]
    );
}

#[test]
fn iced_update_exposes_each_reconciliation_action() {
    let mut window = Window::default();

    for action in [
        Action::PickCircuit,
        Action::CopySelected,
        Action::Accept,
        Action::Cancel,
        Action::OpenHelp,
    ] {
        window.update(Message::ActionRequested(action));
        assert_eq!(window.pending_action(), Some(action));
        assert_eq!(window.take_pending_action(), Some(action));
        assert_eq!(window.pending_action(), None);
    }
}
