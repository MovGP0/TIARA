use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
enum NavigationCall {
    ClearSelection,
    ActivatePage(PageId),
    SelectTarget(CircuitObjectId, u64),
    PanToReveal(CircuitObjectId, f32),
}

struct NavigationRecorder {
    open_page_index: Option<usize>,
    active_page_index: Option<usize>,
    has_active_selection_collection: bool,
    visible_rectangle: Rectangle,
    calls: Vec<NavigationCall>,
}

impl Default for NavigationRecorder {
    fn default() -> Self {
        Self {
            open_page_index: Some(0),
            active_page_index: Some(0),
            has_active_selection_collection: true,
            visible_rectangle: Rectangle::new(Point::ORIGIN, iced::Size::new(100.0, 100.0)),
            calls: Vec::new(),
        }
    }
}

impl SchematicNavigation for NavigationRecorder {
    fn clear_active_selection(&mut self) {
        self.calls.push(NavigationCall::ClearSelection);
    }

    fn open_page_index(&self, _page: PageId) -> Option<usize> {
        self.open_page_index
    }

    fn active_page_index(&self) -> Option<usize> {
        self.active_page_index
    }

    fn activate_page(&mut self, page: PageId) {
        self.calls.push(NavigationCall::ActivatePage(page));
    }

    fn has_active_selection_collection(&self) -> bool {
        self.has_active_selection_collection
    }

    fn select_target_and_identity_matches(&mut self, target: CircuitObject) {
        self.calls.push(NavigationCall::SelectTarget(
            target.id,
            target.selection_identity,
        ));
    }

    fn visible_rectangle(&self) -> Rectangle {
        self.visible_rectangle
    }

    fn pan_to_reveal(&mut self, target: CircuitObject, margin: f32) {
        self.calls
            .push(NavigationCall::PanToReveal(target.id, margin));
    }
}

fn target(bounds: Rectangle) -> CircuitObject {
    CircuitObject {
        id: CircuitObjectId(7),
        selection_identity: 23,
        owning_page: PageId(3),
        bounds,
    }
}

fn selected_child(target: Option<CircuitObject>) -> TreeNode {
    TreeNode::child(TreeNodeId(2), TreeNodeId(1), target)
}

#[test]
fn click_without_a_node_clears_the_active_selection() {
    let mut window = Window::default();
    let mut schematic = NavigationRecorder::default();

    let _task = window.update(Message::CircuitTreeClicked, &mut schematic);

    assert_eq!(schematic.calls, vec![NavigationCall::ClearSelection]);
}

#[test]
fn root_and_child_without_an_object_clear_the_active_selection() {
    let mut window = Window::default();
    let mut schematic = NavigationRecorder::default();
    let _task = window.update(
        Message::TreeSelectionChanged(Some(TreeNode::root(TreeNodeId(1)))),
        &mut schematic,
    );
    let _task = window.update(Message::CircuitTreeClicked, &mut schematic);
    let _task = window.update(
        Message::TreeSelectionChanged(Some(selected_child(None))),
        &mut schematic,
    );
    let _task = window.update(Message::CircuitTreeClicked, &mut schematic);

    assert_eq!(
        schematic.calls,
        vec![
            NavigationCall::ClearSelection,
            NavigationCall::ClearSelection
        ]
    );
}

#[test]
fn target_on_the_active_page_replaces_selection_without_panning_when_visible() {
    let visible_target = target(Rectangle::new(
        Point::new(20.0, 30.0),
        iced::Size::new(10.0, 15.0),
    ));
    let mut window = Window::default();
    let mut schematic = NavigationRecorder::default();
    let _task = window.update(
        Message::TreeSelectionChanged(Some(selected_child(Some(visible_target)))),
        &mut schematic,
    );

    let _task = window.update(Message::CircuitTreeClicked, &mut schematic);

    assert_eq!(
        schematic.calls,
        vec![
            NavigationCall::ClearSelection,
            NavigationCall::SelectTarget(CircuitObjectId(7), 23)
        ]
    );
}

#[test]
fn target_on_another_page_activates_selects_and_pans_when_outside_viewport() {
    let hidden_target = target(Rectangle::new(
        Point::new(120.0, 40.0),
        iced::Size::new(10.0, 10.0),
    ));
    let mut window = Window::default();
    let mut schematic = NavigationRecorder {
        open_page_index: Some(2),
        active_page_index: Some(0),
        ..NavigationRecorder::default()
    };
    let _task = window.update(
        Message::TreeSelectionChanged(Some(selected_child(Some(hidden_target)))),
        &mut schematic,
    );

    let _task = window.update(Message::CircuitTreeClicked, &mut schematic);

    assert_eq!(
        schematic.calls,
        vec![
            NavigationCall::ActivatePage(PageId(3)),
            NavigationCall::ClearSelection,
            NavigationCall::SelectTarget(CircuitObjectId(7), 23),
            NavigationCall::PanToReveal(CircuitObjectId(7), 50.0)
        ]
    );
}

#[test]
fn missing_active_selection_stops_after_page_activation_without_message() {
    let mut window = Window::default();
    let mut schematic = NavigationRecorder {
        open_page_index: Some(2),
        active_page_index: Some(0),
        has_active_selection_collection: false,
        ..NavigationRecorder::default()
    };
    let _task = window.update(
        Message::TreeSelectionChanged(Some(selected_child(Some(target(Rectangle::new(
            Point::new(120.0, 40.0),
            iced::Size::new(10.0, 10.0),
        )))))),
        &mut schematic,
    );

    let _task = window.update(Message::CircuitTreeClicked, &mut schematic);

    assert_eq!(
        schematic.calls,
        vec![NavigationCall::ActivatePage(PageId(3))]
    );
}

#[test]
fn close_disposition_frees_the_form() {
    let window = Window::default();

    let disposition = window.close_disposition();

    assert_eq!(disposition, CloseDisposition::Free);
    assert_eq!(disposition.recovered_code(), 2);
}

#[derive(Default)]
struct RegistryRecorder {
    clear_count: usize,
}

impl ComponentExplorerRegistry for RegistryRecorder {
    fn clear_component_explorer(&mut self) {
        self.clear_count += 1;
    }
}

#[test]
fn destroy_clears_the_singleton_form_reference() {
    let mut registry = RegistryRecorder::default();

    Window::on_destroy(&mut registry);

    assert_eq!(registry.clear_count, 1);
}

#[derive(Debug, Clone, Copy)]
struct RefreshNode {
    id: u8,
    parent_category: Option<u16>,
}

impl DockRefreshNode for RefreshNode {
    fn parent_payload_category(&self) -> Option<u16> {
        self.parent_category
    }
}

#[test]
fn docking_start_marks_and_end_refreshes_rows_with_category_39_parents() {
    let mut window = Window::default();
    let mut refreshed = Vec::<u8>::new();
    let nodes = [
        RefreshNode {
            id: 1,
            parent_category: None,
        },
        RefreshNode {
            id: 2,
            parent_category: Some(0x39),
        },
        RefreshNode {
            id: 3,
            parent_category: Some(0x10),
        },
        RefreshNode {
            id: 4,
            parent_category: Some(0x39),
        },
    ];

    window.on_start_dock();
    assert!(window.is_docking_active());

    window.on_end_dock(&nodes, |node| refreshed.push(node.id));

    assert_eq!(refreshed, vec![2, 4]);
    assert!(!window.is_docking_active());
}

#[test]
fn collapse_requires_docking_or_an_expansion_button_hit() {
    let mut window = Window::default();
    assert!(!window.can_collapse(0x20));
    assert!(window.can_collapse(TREE_HIT_ON_BUTTON));

    window.on_start_dock();
    assert!(window.can_collapse(0x20));
}

#[test]
fn expand_accepts_docking_search_focus_or_an_expansion_button_hit() {
    let mut window = Window::default();
    assert!(!window.can_expand(0x20));
    assert!(window.can_expand(TREE_HIT_ON_BUTTON));

    window.on_start_dock();
    assert!(window.can_expand(0x20));

    let mut window = Window::default();
    window.set_search_focus_active(true);
    assert!(window.can_expand(0x20));
}

#[test]
fn user_search_change_queues_a_search_from_the_first_tree_row() {
    let mut window = Window::default();
    let mut schematic = NavigationRecorder::default();
    assert_eq!(window.search_text(), SEARCH_PLACEHOLDER);

    let _task = window.update(
        Message::SearchChanged("resistor".to_owned()),
        &mut schematic,
    );

    assert_eq!(window.search_text(), "resistor");
    assert_eq!(
        window.take_search_request(),
        Some(SearchRequest {
            query: "resistor".to_owned(),
            start_index: 0,
        })
    );
}

#[test]
fn programmatic_search_text_change_does_not_queue_user_search() {
    let mut window = Window::default();

    window.set_search_text_programmatically("restored".to_owned());

    assert_eq!(window.search_text(), "restored");
    assert_eq!(window.take_search_request(), None);
}

#[test]
fn search_enter_and_exit_update_focus_and_recovered_text_color() {
    let mut window = Window::default();
    let mut schematic = NavigationRecorder::default();
    assert_eq!(window.search_text_tone().recovered_color(), None);

    let _task = window.update(Message::SearchEntered, &mut schematic);

    assert!(window.can_expand(0x20));
    assert_eq!(
        window.search_text_tone().recovered_color(),
        Some(SEARCH_COLOR_ACTIVE)
    );

    let _task = window.update(Message::SearchExited, &mut schematic);

    assert!(!window.can_expand(0x20));
    assert_eq!(
        window.search_text_tone().recovered_color(),
        Some(SEARCH_COLOR_INACTIVE)
    );
}

#[test]
fn only_f3_repeats_search_from_the_stored_next_index() {
    let mut window = Window::default();
    let mut schematic = NavigationRecorder::default();
    window.set_search_text_programmatically("capacitor".to_owned());
    window.record_search_match(4);
    assert_eq!(window.next_search_index(), 5);

    let _task = window.update(Message::SearchKeyDown(SearchKey::Other), &mut schematic);
    assert_eq!(window.take_search_request(), None);

    let _task = window.update(Message::SearchKeyDown(SearchKey::F3), &mut schematic);
    assert_eq!(
        window.take_search_request(),
        Some(SearchRequest {
            query: "capacitor".to_owned(),
            start_index: 5,
        })
    );

    let _task = window.update(Message::SearchChanged("diode".to_owned()), &mut schematic);
    assert_eq!(
        window.take_search_request(),
        Some(SearchRequest {
            query: "diode".to_owned(),
            start_index: 0,
        })
    );
}

#[derive(Debug, Clone, Copy)]
struct TestNode {
    category: Option<u16>,
    label: &'static str,
}

impl ComparableTreeNode for TestNode {
    fn payload_category(&self) -> Option<u16> {
        self.category
    }

    fn label(&self) -> &str {
        self.label
    }
}

#[test]
fn comparator_orders_category_39_before_other_payloads() {
    let window = Window::default();
    let prioritized = TestNode {
        category: Some(0x39),
        label: "Zeta",
    };
    let ordinary = TestNode {
        category: Some(0x10),
        label: "Alpha",
    };

    assert_eq!(
        window.compare_circuit_node(Some(&prioritized), Some(&ordinary), |_, _| {
            panic!("label comparison is not used for mixed categories")
        }),
        Ordering::Less
    );
    assert_eq!(
        window.compare_circuit_node(Some(&ordinary), Some(&prioritized), |_, _| {
            panic!("label comparison is not used for mixed categories")
        }),
        Ordering::Greater
    );
}

#[test]
fn comparator_delegates_other_rows_to_label_ordering() {
    let window = Window::default();
    let left = TestNode {
        category: Some(0x10),
        label: "Alpha",
    };
    let right = TestNode {
        category: Some(0x22),
        label: "Beta",
    };

    let ordering = window.compare_circuit_node(Some(&left), Some(&right), Ord::cmp);

    assert_eq!(ordering, Ordering::Less);
}

#[test]
fn comparator_treats_missing_or_excluded_payloads_as_equal() {
    let window = Window::default();
    let excluded = TestNode {
        category: None,
        label: "Excluded",
    };
    let ordinary = TestNode {
        category: Some(0x10),
        label: "Ordinary",
    };

    assert_eq!(
        window.compare_circuit_node(Some(&excluded), Some(&ordinary), |_, _| {
            panic!("label comparison is not used for excluded payloads")
        }),
        Ordering::Equal
    );
    assert_eq!(
        window.compare_circuit_node::<TestNode>(None, Some(&ordinary), |_, _| {
            panic!("label comparison is not used for missing rows")
        }),
        Ordering::Equal
    );
}

#[test]
fn custom_draw_color_is_active_only_during_search_focus() {
    let mut window = Window::default();
    assert_eq!(window.custom_draw_color(false), None);

    window.set_search_focus_active(true);
    assert_eq!(window.custom_draw_color(false), Some(TREE_COLOR_NORMAL));
    assert_eq!(
        window.custom_draw_color(true),
        Some(TREE_COLOR_SEARCH_SELECTION)
    );
}

#[test]
fn double_click_edits_only_an_eligible_selected_payload() {
    let window = Window::default();
    let payload = 7_u8;
    let mut opened = false;
    assert!(window.on_dbl_click(
        Some(&payload),
        |value| *value == 7,
        || {
            opened = true;
        }
    ));
    assert!(opened);

    let mut opened = false;
    assert!(!window.on_dbl_click(
        Some(&payload),
        |_| false,
        || {
            opened = true;
        }
    ));
    assert!(!opened);

    assert!(!window.on_dbl_click::<u8>(
        None,
        |_| panic!("eligibility is not checked without a payload"),
        || {
            opened = true;
        }
    ));
    assert!(!opened);
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SelectionObject {
    identity: Option<u64>,
    selected: bool,
    select_modes: Vec<u8>,
    clear_count: usize,
}

impl SelectionObject {
    const fn new(identity: Option<u64>, selected: bool) -> Self {
        Self {
            identity,
            selected,
            select_modes: Vec::new(),
            clear_count: 0,
        }
    }
}

impl SchematicSelectionObject for SelectionObject {
    type Identity = u64;

    fn selection_identity(&self) -> Option<Self::Identity> {
        self.identity
    }

    fn is_selected(&self) -> bool {
        self.selected
    }

    fn select(&mut self, selection_mode: u8) {
        self.selected = true;
        self.select_modes.push(selection_mode);
    }

    fn clear_selection(&mut self) {
        self.selected = false;
        self.clear_count += 1;
    }
}

#[test]
fn circuit_object_returns_its_owning_schematic_page() {
    let object = target(Rectangle::default());

    assert_eq!(object.owning_page(), PageId(3));
}

#[test]
fn selection_state_applies_to_target_and_every_identity_match() {
    let mut target = SelectionObject::new(Some(23), false);
    let mut collection = [
        SelectionObject::new(Some(23), false),
        SelectionObject::new(Some(99), false),
        SelectionObject::new(Some(23), false),
    ];

    apply_selection_state(&mut collection, &mut target, true, 7);

    assert_eq!(target.select_modes, [7]);
    assert_eq!(collection[0].select_modes, [7]);
    assert!(collection[1].select_modes.is_empty());
    assert_eq!(collection[2].select_modes, [7]);

    apply_selection_state(&mut collection, &mut target, false, 99);

    assert_eq!(target.clear_count, 1);
    assert_eq!(collection[0].clear_count, 1);
    assert_eq!(collection[1].clear_count, 0);
    assert_eq!(collection[2].clear_count, 1);
}

#[test]
fn missing_target_identity_does_not_propagate_selection() {
    let mut target = SelectionObject::new(None, false);
    let mut collection = [SelectionObject::new(None, false)];

    apply_selection_state(&mut collection, &mut target, true, 3);

    assert_eq!(target.select_modes, [3]);
    assert!(collection[0].select_modes.is_empty());
}

#[test]
fn clear_selection_updates_only_objects_that_are_selected() {
    let mut collection = [
        SelectionObject::new(Some(1), true),
        SelectionObject::new(Some(2), false),
    ];

    clear_schematic_selection(&mut collection);

    assert_eq!(collection[0].clear_count, 1);
    assert_eq!(collection[1].clear_count, 0);
}

struct SelectionProvider {
    collection: Vec<SelectionObject>,
    available: bool,
}

impl ActiveSelectionProvider for SelectionProvider {
    type Collection = Vec<SelectionObject>;

    fn active_selection_collection(&mut self) -> Option<&mut Self::Collection> {
        self.available.then_some(&mut self.collection)
    }
}

#[test]
fn active_selection_requires_an_editor_and_an_available_callback_result() {
    assert!(active_schematic_selection::<SelectionProvider>(None).is_none());

    let mut provider = SelectionProvider {
        collection: vec![SelectionObject::new(Some(1), false)],
        available: false,
    };
    assert!(active_schematic_selection(Some(&mut provider)).is_none());

    provider.available = true;
    assert_eq!(
        active_schematic_selection(Some(&mut provider)).map(|values| values.len()),
        Some(1)
    );
}

#[test]
fn open_page_lookup_uses_a_context_wildcard_and_returns_the_last_match() {
    let context = SecondaryContextId(4);
    let records = [
        OpenPageRecord {
            owning_page: PageId(3),
            secondary_context: Some(context),
            tab_index: 2,
        },
        OpenPageRecord {
            owning_page: PageId(8),
            secondary_context: None,
            tab_index: 3,
        },
        OpenPageRecord {
            owning_page: PageId(3),
            secondary_context: Some(SecondaryContextId(9)),
            tab_index: 4,
        },
        OpenPageRecord {
            owning_page: PageId(3),
            secondary_context: Some(context),
            tab_index: 5,
        },
    ];

    assert_eq!(find_open_page_index(&records, PageId(3), None), Some(3));
    assert_eq!(
        find_open_page_index(&records, PageId(3), Some(context)),
        Some(3)
    );
    assert_eq!(
        find_open_page_index(&records, PageId(8), Some(context)),
        None
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivationCall {
    Create(PageId, Option<SecondaryContextId>),
    StoreCurrent,
    SetActive(OpenPageRecord),
    SelectTab(usize),
    Refresh(OpenPageRecord),
}

struct ActivationRecorder {
    current_context: Option<SecondaryContextId>,
    create_result: Result<Option<OpenPageRecord>, &'static str>,
    calls: Vec<ActivationCall>,
}

impl SchematicPageActivation for ActivationRecorder {
    type Error = &'static str;

    fn current_secondary_context(&self) -> Option<SecondaryContextId> {
        self.current_context
    }

    fn create_page_record(
        &mut self,
        owning_page: PageId,
        secondary_context: Option<SecondaryContextId>,
    ) -> Result<Option<OpenPageRecord>, Self::Error> {
        self.calls
            .push(ActivationCall::Create(owning_page, secondary_context));
        self.create_result
    }

    fn store_current_context(&mut self) {
        self.calls.push(ActivationCall::StoreCurrent);
    }

    fn set_active_record(&mut self, record: OpenPageRecord) {
        self.calls.push(ActivationCall::SetActive(record));
    }

    fn select_schematic_tab(&mut self, tab_index: usize) {
        self.calls.push(ActivationCall::SelectTab(tab_index));
    }

    fn refresh_dependent_editors(&mut self, record: OpenPageRecord) {
        self.calls.push(ActivationCall::Refresh(record));
    }
}

const fn activation_recorder(
    current_context: Option<SecondaryContextId>,
    create_result: Result<Option<OpenPageRecord>, &'static str>,
) -> ActivationRecorder {
    ActivationRecorder {
        current_context,
        create_result,
        calls: Vec::new(),
    }
}

#[test]
fn page_activation_reuses_last_record_and_runs_the_switch_sequence() {
    let context = SecondaryContextId(5);
    let first = OpenPageRecord {
        owning_page: PageId(3),
        secondary_context: Some(context),
        tab_index: 1,
    };
    let last = OpenPageRecord {
        tab_index: 4,
        ..first
    };
    let mut state = PageActivationState::new(vec![first, last]);
    let mut adapter = activation_recorder(Some(context), Ok(None));

    let outcome = state.activate_page(&mut adapter, PageId(3), None);

    assert_eq!(
        outcome,
        Ok(ActivationOutcome::Activated {
            record_index: 1,
            source: ActivationSource::Existing,
        })
    );
    assert_eq!(
        adapter.calls,
        [
            ActivationCall::StoreCurrent,
            ActivationCall::SetActive(last),
            ActivationCall::SelectTab(4),
            ActivationCall::Refresh(last),
        ]
    );
    assert_eq!(state.active_record_index(), Some(1));
    assert!(!state.activation_in_progress());
}

#[test]
fn page_activation_creates_a_missing_record_and_selects_its_tab() {
    let context = SecondaryContextId(7);
    let created = OpenPageRecord {
        owning_page: PageId(8),
        secondary_context: Some(context),
        tab_index: 6,
    };
    let mut state = PageActivationState::default();
    let mut adapter = activation_recorder(None, Ok(Some(created)));

    let outcome = state.activate_page(&mut adapter, PageId(8), Some(context));

    assert_eq!(
        outcome,
        Ok(ActivationOutcome::Activated {
            record_index: 0,
            source: ActivationSource::Created,
        })
    );
    assert_eq!(state.open_pages(), [created]);
    assert_eq!(
        adapter.calls[0],
        ActivationCall::Create(PageId(8), Some(context))
    );
    assert_eq!(
        adapter.calls.last(),
        Some(&ActivationCall::Refresh(created))
    );
}

#[test]
fn unavailable_error_and_reentrant_activation_do_not_leave_the_guard_set() {
    let mut state = PageActivationState::default();
    let mut unavailable = activation_recorder(None, Ok(None));
    assert_eq!(
        state.activate_page(&mut unavailable, PageId(2), None),
        Ok(ActivationOutcome::Unavailable)
    );
    assert!(!state.activation_in_progress());

    let mut failing = activation_recorder(None, Err("creation failed"));
    assert_eq!(
        state.activate_page(&mut failing, PageId(2), None),
        Err("creation failed")
    );
    assert!(!state.activation_in_progress());

    state.activation_in_progress = true;
    let call_count = failing.calls.len();
    assert_eq!(
        state.activate_page(&mut failing, PageId(2), None),
        Ok(ActivationOutcome::ReentrantNoOp)
    );
    assert_eq!(failing.calls.len(), call_count);
}
