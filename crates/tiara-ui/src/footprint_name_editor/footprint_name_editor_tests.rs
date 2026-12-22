use super::*;

fn component(id: ComponentId, kind: u16, name: &str, number: i32) -> ComponentRecord {
    ComponentRecord {
        id,
        record_type: RecordType::Component,
        kind,
        name: name.to_owned(),
        number,
        report_first: format!("first-{id}"),
        report_second: format!("second-{id}"),
        owner_context: Some(id + 100),
        report_membership: ReportMembership::Included,
        renumber_scope: ModelScope::Current,
        edit_scope: ModelScope::Current,
        nested_model: None,
    }
}

fn model(records: Vec<ComponentRecord>) -> ComponentModel {
    ComponentModel {
        id: 7,
        drawing_context: DrawingContext::Available,
        traversal: TraversalControl::Complete,
        records,
    }
}

#[derive(Default)]
struct Renumber {
    prepared: Vec<ComponentId>,
    ran_with: Vec<ComponentId>,
    notifications: Vec<ModelId>,
    completion: Option<RenumberCompletion>,
    replacement_first: Option<String>,
}

impl RenumberAdapter for Renumber {
    fn prepare_candidate(&mut self, candidate: &RenumberCandidate) {
        self.prepared.push(candidate.component_id);
    }

    fn run(
        &mut self,
        model: &mut ComponentModel,
        candidates: &[RenumberCandidate],
    ) -> RenumberCompletion {
        self.ran_with = candidates
            .iter()
            .map(|candidate| candidate.component_id)
            .collect();
        if let Some(replacement) = &self.replacement_first
            && let Some(component) = model.records.first_mut()
        {
            replacement.clone_into(&mut component.report_first);
        }
        self.completion.unwrap_or(RenumberCompletion::Unchanged)
    }

    fn notify_model_changed(&mut self, model: ModelId) {
        self.notifications.push(model);
    }
}

#[test]
fn renumber_collection_filters_records_and_recurses_into_nested_models() {
    let mut other = component(2, 1, "other", 0);
    other.record_type = RecordType::Other;
    let excluded_kind = component(3, 0x3a, "excluded", 0);
    let high_number = component(4, 1, "high", 2);
    let nested = model(vec![component(6, 2, "nested", 1)]);
    let mut nested_owner = component(5, 2, "owner", 0);
    nested_owner.renumber_scope = ModelScope::Nested;
    nested_owner.nested_model = Some(Box::new(nested));
    let report_model = model(vec![
        component(1, 1, "eligible", 0),
        other,
        excluded_kind,
        high_number,
        nested_owner,
    ]);
    let mut renumber = Renumber::default();
    let mut candidates = Vec::new();

    collect_eligible_renumber_records(&report_model, &mut renumber, &mut candidates);

    assert_eq!(renumber.prepared, [1, 6]);
    assert_eq!(
        candidates
            .iter()
            .map(|candidate| candidate.component_id)
            .collect::<Vec<_>>(),
        [1, 6]
    );
}

#[test]
fn shared_renumber_notifies_only_for_completed_changes() {
    let mut report_model = model(vec![component(1, 1, "R", 0)]);
    let mut unchanged = Renumber::default();
    run_shared_component_renumber(&mut report_model, &mut unchanged);
    assert!(unchanged.notifications.is_empty());

    let mut changed = Renumber {
        completion: Some(RenumberCompletion::Changed),
        ..Renumber::default()
    };
    run_shared_component_renumber(&mut report_model, &mut changed);
    assert_eq!(changed.notifications, [7]);
}

#[test]
fn rebuild_populates_rows_and_empty_models_keep_one_hidden_row() {
    let mut window = Window::new(model(vec![component(1, 1, "R", 0)]));
    assert_eq!(window.rows()[0].component_id, Some(1));
    assert!(window.first_column_visible());

    assert!(window.rebuild_report(model(Vec::new())));
    assert_eq!(window.rows(), [ReportRow::empty()]);
    assert!(!window.first_column_visible());
}

#[test]
fn stopped_rebuild_returns_false_and_keeps_partial_rows() {
    let mut report_model = model(vec![component(1, 1, "R", 0), component(2, 2, "C", 0)]);
    report_model.traversal = TraversalControl::StopAfter(1);

    let mut window = Window::default();
    assert!(!window.rebuild_report(report_model));
    assert_eq!(window.rows().len(), 1);
    assert_eq!(window.rows()[0].component_id, Some(1));
}

#[derive(Default)]
struct Report {
    calls: Vec<&'static str>,
    notified: Vec<ModelId>,
}

impl ReportAdapter for Report {
    fn decode_edits(&mut self, row: &ReportRow, _component: &ComponentRecord) -> ReportEdits {
        ReportEdits {
            first: row.first.clone(),
            second: (!row.second.is_empty()).then(|| row.second.clone()),
        }
    }

    fn refresh_application(&mut self) {
        self.calls.push("refresh");
    }

    fn notify_model_changed(&mut self, model: ModelId) {
        self.calls.push("notify");
        self.notified.push(model);
    }

    fn close_report(&mut self) {
        self.calls.push("close");
    }
}

#[test]
fn apply_updates_direct_and_matching_records_then_refreshes_and_closes() {
    let mut matching = component(2, 9, "R", 2);
    matching.report_membership = ReportMembership::Excluded;
    let mut window = Window::new(model(vec![
        component(1, 9, "R", 1),
        matching,
        component(3, 9, "other", 3),
    ]));
    window.update(Message::CellChanged {
        row: 0,
        column: GridColumn::First,
        value: "new-first".to_owned(),
    });
    window.update(Message::CellChanged {
        row: 0,
        column: GridColumn::Second,
        value: "new-second".to_owned(),
    });
    let mut report = Report::default();

    window.apply_and_close(&mut report);

    let records = &window.model().expect("model").records;
    assert_eq!(records[0].report_first, "new-first");
    assert_eq!(records[0].report_second, "new-second");
    assert_eq!(records[1].report_first, "new-first");
    assert_eq!(records[1].report_second, "new-second");
    assert_eq!(records[2].report_first, "first-3");
    assert_eq!(report.calls, ["refresh", "notify", "close"]);
    assert_eq!(report.notified, [7]);
}

#[test]
fn empty_apply_still_refreshes_and_closes_while_cancel_only_closes() {
    let mut window = Window::default();
    let mut apply_report = Report::default();
    window.apply_and_close(&mut apply_report);
    assert_eq!(apply_report.calls, ["refresh", "close"]);

    let mut window = Window::new(model(vec![component(1, 1, "R", 0)]));
    let before = window.model().cloned();
    let mut cancel_report = Report::default();
    window.cancel(&mut cancel_report);
    assert_eq!(cancel_report.calls, ["close"]);
    assert_eq!(window.model(), before.as_ref());
}

#[test]
fn renumber_handler_rebuilds_for_unchanged_completion_and_keeps_open() {
    let mut window = Window::new(model(vec![component(1, 1, "R", 0)]));
    let mut renumber = Renumber {
        replacement_first: Some("renumbered".to_owned()),
        ..Renumber::default()
    };

    assert!(window.renumber_and_rebuild(&mut renumber));

    assert_eq!(window.rows()[0].first, "renumbered");
    assert!(renumber.notifications.is_empty());
    assert_eq!(renumber.ran_with, [1]);
}

#[derive(Default)]
struct Location {
    active: Option<ContextId>,
    activated: Vec<ContextId>,
    prepared: Vec<ModelId>,
    revealed: Vec<ComponentId>,
}

impl LocationAdapter for Location {
    fn active_context(&self) -> Option<ContextId> {
        self.active
    }

    fn activate_context(&mut self, context: ContextId) {
        self.active = Some(context);
        self.activated.push(context);
    }

    fn prepare_model(&mut self, model: ModelId) {
        self.prepared.push(model);
    }

    fn reveal_component(&mut self, _model: ModelId, component: ComponentId) {
        self.revealed.push(component);
    }
}

#[test]
fn related_reveal_requires_matching_kind_name_and_different_number() {
    let selected = component(1, 4, "R", 1);
    let matching = component(2, 4, "R", 2);
    let same_number = component(3, 4, "R", 1);
    let mut location = Location::default();

    assert!(reveal_related_match(7, &selected, &matching, &mut location));
    assert!(!reveal_related_match(
        7,
        &selected,
        &same_number,
        &mut location
    ));
    assert_eq!(location.revealed, [2]);
}

#[test]
fn locate_activates_context_and_reveals_selected_and_related_records() {
    let mut window = Window::new(model(vec![
        component(1, 4, "R", 1),
        component(2, 4, "R", 2),
        component(3, 5, "R", 3),
    ]));
    let mut location = Location::default();

    let outcome = window.locate_selected(&mut location);

    assert_eq!(outcome, Ok(LocationOutcome::Revealed { count: 2 }));
    assert_eq!(location.activated, [101]);
    assert_eq!(location.prepared, [7]);
    assert_eq!(location.revealed, [1, 2]);
}

#[test]
fn locate_is_noop_for_empty_report() {
    let mut window = Window::default();
    let mut location = Location::default();

    assert_eq!(
        window.locate_selected(&mut location),
        Ok(LocationOutcome::NoRows)
    );
    assert!(location.activated.is_empty());
    assert!(location.revealed.is_empty());
}

#[test]
fn matching_edit_always_sets_first_and_preserves_marker_second() {
    let source = component(1, 4, "R", 1);
    let mut matching = component(2, 4, "R", 2);
    let edits = ReportEdits {
        first: "new-first".to_owned(),
        second: None,
    };

    assert!(apply_matching_report_record(&source, &mut matching, &edits));
    assert_eq!(matching.report_first, "new-first");
    assert_eq!(matching.report_second, "second-2");
}

#[test]
fn propagation_uses_explicit_nested_model_scope() {
    let mut source = component(1, 4, "R", 1);
    source.edit_scope = ModelScope::Nested;
    source.nested_model = Some(Box::new(ComponentModel {
        id: 8,
        drawing_context: DrawingContext::Unavailable,
        traversal: TraversalControl::Complete,
        records: vec![component(2, 4, "R", 2)],
    }));
    let mut report_model = model(vec![source, component(3, 4, "R", 3)]);
    let edits = ReportEdits {
        first: "nested-first".to_owned(),
        second: Some("nested-second".to_owned()),
    };

    assert_eq!(propagate_report_edits(&mut report_model, 1, &edits), 1);

    let nested = report_model.records[0]
        .nested_model
        .as_ref()
        .expect("nested model");
    assert_eq!(nested.records[0].report_first, "nested-first");
    assert_eq!(report_model.records[1].report_first, "first-3");
}
