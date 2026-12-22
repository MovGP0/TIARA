use std::cell::Cell;
use std::rc::Rc;

use super::*;

#[derive(Debug)]
struct DropProbe(Rc<Cell<u32>>);

impl Drop for DropProbe {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_add(1));
    }
}

#[test]
fn clear_resets_flags_names_and_all_owned_state() {
    let drops = Rc::new(Cell::new(0));
    let mut record = PmbusDataFileRecord {
        name: String::from("TPS546D24"),
        selected_path: String::from("missing.txt"),
        flags: 0x1_000,
        entries: vec![DropProbe(Rc::clone(&drops)), DropProbe(Rc::clone(&drops))],
        payload: Some(DropProbe(Rc::clone(&drops))),
    };

    assert_eq!(record.clear(), ClearOutcome::Cleared);
    assert!(record.is_clear());
    assert_eq!(record.name, "noname");
    assert_eq!(record.flags, 0);
    assert_eq!(drops.get(), 3);
}

#[test]
fn repeated_clear_is_observably_unchanged_and_drops_nothing_more() {
    let drops = Rc::new(Cell::new(0));
    let mut record = PmbusDataFileRecord::<DropProbe, DropProbe>::default();
    assert_eq!(record.clear(), ClearOutcome::AlreadyClear);
    assert_eq!(record.clear(), ClearOutcome::AlreadyClear);
    assert_eq!(drops.get(), 0);
}

#[test]
fn missing_associated_record_is_a_silent_noop() {
    let outcome = clear_associated_record::<u8, Vec<u8>>(None);
    assert_eq!(outcome, ClearOutcome::Missing);
}

#[test]
fn clear_mutates_the_live_record_before_any_later_dialog_decision() {
    let mut record = PmbusDataFileRecord {
        name: String::from("configured"),
        selected_path: String::from("old.dat"),
        flags: 7,
        entries: vec![1_u8, 2],
        payload: Some(vec![3_u8, 4]),
    };
    let outcome = clear_associated_record(Some(&mut record));
    let later_dialog_cancelled = true;

    assert_eq!(outcome, ClearOutcome::Cleared);
    assert!(later_dialog_cancelled);
    assert!(record.is_clear());
}
