use super::*;

#[test]
fn accepted_settings_seed_the_next_operation() {
    let mut state = PrinterSetupState::<String>::default();
    let prepared = state.prepare().unwrap();
    assert!(prepared.settings.is_empty());
    assert!(
        state
            .finish(prepared, Ok(Some("selected".into())), || Ok(()))
            .unwrap()
    );
    assert_eq!(state.prepare().unwrap().settings, "selected");
}

#[test]
fn cancel_and_failure_preserve_settings_and_allow_retry() {
    let mut state = PrinterSetupState {
        settings: "original".to_string(),
        pending: None,
    };
    for result in [Ok(None), Err("driver unavailable".into())] {
        let prepared = state.prepare().unwrap();
        let _ = state.finish(prepared, result, || Ok(()));
        assert_eq!(state.settings, "original");
        assert!(state.pending.is_none());
    }
    assert!(state.prepare().is_ok());
}

#[test]
fn concurrent_and_stale_operations_cannot_replace_settings_or_release_a_newer_owner() {
    let mut state = PrinterSetupState::<String>::default();
    let first = state.prepare().unwrap();
    let obsolete = PreparedPrinterSetup {
        id: first.id,
        settings: first.settings.clone(),
    };
    assert!(state.prepare().is_err());
    state.finish(first, Ok(None), || Ok(())).unwrap();
    let next = state.prepare().unwrap();
    assert!(
        state
            .finish(obsolete, Ok(Some("obsolete".into())), || panic!(
                "Stale provider must not validate"
            ))
            .is_err()
    );
    assert_eq!(state.pending, Some(next.id));
    assert!(state.settings.is_empty());
}

#[test]
fn stale_source_discards_new_settings_and_releases_its_printer_reservation() {
    let mut state = PrinterSetupState {
        settings: "original".to_string(),
        pending: None,
    };
    let prepared = state.prepare().unwrap();
    assert!(
        state
            .finish(prepared, Ok(Some("new".into())), || Err(
                "source closed".into()
            ))
            .is_err()
    );
    assert_eq!(state.prepare().unwrap().settings, "original");
}
