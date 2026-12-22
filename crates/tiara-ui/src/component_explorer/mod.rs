use std::cmp::Ordering;

use iced::widget::{button, column, container, scrollable, text, text_input};
use iced::{Element, Length, Point, Rectangle, Task};

/// What the window is called and where it came from.
pub const TITLE: &str = "Component Explorer";
pub const SCREENSHOT: &str = "screenshots/Component_Explorer.png";
pub const FORM_RESOURCE: &str = "frmComponentExplorer";

/// The form has no `OnCreate`; what the window is built around is the
/// routine that answers a click on the tree, which is what this module
/// implements.
pub const ORIGINAL_FUNCTION: Option<&str> = Some("013ab400");

const VIEWPORT_MARGIN: f32 = 50.0;
const TREE_HIT_ON_BUTTON: u16 = 0x10;
const TREE_COLOR_NORMAL: u32 = 0xff00_0005;
const TREE_COLOR_SEARCH_SELECTION: u32 = 0x0000_8000;
const SEARCH_COLOR_ACTIVE: u32 = 0xff00_0008;
const SEARCH_COLOR_INACTIVE: u32 = 0xff00_0010;
const SEARCH_PLACEHOLDER: &str = "<Search>";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TreeNodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PageId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CircuitObjectId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircuitObject {
    pub id: CircuitObjectId,
    pub selection_identity: u64,
    pub owning_page: PageId,
    pub bounds: Rectangle,
}

impl CircuitObject {
    /// Returns the owning schematic page stored by a circuit object.
    ///
    /// This is the typed Rust mapping for Ghidra function `0x017FF620`,
    /// symbol `FUN_017ff620`. Rust field access replaces the recovered pointer
    /// load from object offset `+0x68`.
    #[must_use]
    pub const fn owning_page(&self) -> PageId {
        self.owning_page
    }
}

/// Supplies the recovered identity and selection operations of a schematic
/// object.
pub trait SchematicSelectionObject {
    type Identity: Clone + Eq;

    fn selection_identity(&self) -> Option<Self::Identity>;

    fn is_selected(&self) -> bool;

    fn select(&mut self, selection_mode: u8);

    fn clear_selection(&mut self);
}

/// Applies one selection state to a target and collection objects with the
/// same recovered identity.
///
/// This ports Ghidra function `0x01993F30`, symbol `FUN_01993f30`. The target
/// always receives the requested operation. Identity propagation occurs only
/// when the target supplies an identity. The recovered selection-mode byte is
/// forwarded only for selection, as in the original virtual calls.
pub fn apply_selection_state<T: SchematicSelectionObject>(
    collection: &mut [T],
    target: &mut T,
    selected: bool,
    selection_mode: u8,
) {
    let identity = target.selection_identity();
    set_selection_state(target, selected, selection_mode);

    let Some(identity) = identity else {
        return;
    };
    for object in collection {
        if object.selection_identity().as_ref() == Some(&identity) {
            set_selection_state(object, selected, selection_mode);
        }
    }
}

/// Clears every selected object in a schematic selection collection.
///
/// This ports Ghidra function `0x01994230`, symbol `FUN_01994230`, and its
/// per-object selected-state guard in `FUN_01994100`. Empty collections and
/// objects that are already clear cause no update.
pub fn clear_schematic_selection<T: SchematicSelectionObject>(collection: &mut [T]) {
    for object in collection {
        if object.is_selected() {
            object.clear_selection();
        }
    }
}

fn set_selection_state<T: SchematicSelectionObject>(
    object: &mut T,
    selected: bool,
    selection_mode: u8,
) {
    if selected {
        object.select(selection_mode);
    } else {
        object.clear_selection();
    }
}

/// Supplies the main editor callback that owns the active selection
/// collection.
pub trait ActiveSelectionProvider {
    type Collection;

    fn active_selection_collection(&mut self) -> Option<&mut Self::Collection>;
}

/// Gets the active schematic selection collection when the main editor exists.
///
/// This ports Ghidra function `0x019A45D0`, symbol `FUN_019a45d0`. `None`
/// represents either an absent main editor or a callback that has no active
/// collection.
pub fn active_schematic_selection<P: ActiveSelectionProvider>(
    editor: Option<&mut P>,
) -> Option<&mut P::Collection> {
    editor.and_then(ActiveSelectionProvider::active_selection_collection)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SecondaryContextId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenPageRecord {
    pub owning_page: PageId,
    pub secondary_context: Option<SecondaryContextId>,
    pub tab_index: usize,
}

/// Finds the last matching open-page record.
///
/// This ports Ghidra function `0x01C8A290`, symbol `FUN_01c8a290`. A missing
/// secondary context is a wildcard. The reverse-position search preserves the
/// recovered last-match result when duplicate records exist.
#[must_use]
pub fn find_open_page_index(
    records: &[OpenPageRecord],
    owning_page: PageId,
    secondary_context: Option<SecondaryContextId>,
) -> Option<usize> {
    records.iter().rposition(|record| {
        record.owning_page == owning_page
            && secondary_context.is_none_or(|context| record.secondary_context == Some(context))
    })
}

/// Adapter for the editor-specific branches of schematic page activation.
///
/// Record creation owns the recovered lock, encrypted-macro, and modified-
/// macro decisions. The remaining callbacks preserve the observable switch,
/// active-record, tab-selection, and dependent-window refresh sequence without
/// inventing unrecovered Delphi record types.
pub trait SchematicPageActivation {
    type Error;

    fn current_secondary_context(&self) -> Option<SecondaryContextId>;

    /// Creates an open-page record for a page that is not open yet.
    ///
    /// `Ok(None)` represents a cancelled or unavailable page, including the
    /// recovered locked or encrypted branches that do not create a record.
    ///
    /// # Errors
    ///
    /// Returns an editor-specific creation or policy error.
    fn create_page_record(
        &mut self,
        owning_page: PageId,
        secondary_context: Option<SecondaryContextId>,
    ) -> Result<Option<OpenPageRecord>, Self::Error>;

    fn store_current_context(&mut self);

    fn set_active_record(&mut self, record: OpenPageRecord);

    fn select_schematic_tab(&mut self, tab_index: usize);

    fn refresh_dependent_editors(&mut self, record: OpenPageRecord);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationSource {
    Existing,
    Created,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationOutcome {
    ReentrantNoOp,
    Unavailable,
    Activated {
        record_index: usize,
        source: ActivationSource,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageActivationState {
    open_pages: Vec<OpenPageRecord>,
    active_record_index: Option<usize>,
    activation_in_progress: bool,
}

impl PageActivationState {
    #[must_use]
    pub const fn new(open_pages: Vec<OpenPageRecord>) -> Self {
        Self {
            open_pages,
            active_record_index: None,
            activation_in_progress: false,
        }
    }

    /// Opens or activates a schematic editor context for an owning page.
    ///
    /// This is the Component Explorer adapter for Ghidra function
    /// `0x01C8AB30`, symbol `FUN_01c8ab30`. Re-entry is a no-op. A missing
    /// explicit context uses the active editor context. The function reuses the
    /// last matching record or delegates record creation, stores the outgoing
    /// context, applies the active record, selects its tab, refreshes dependent
    /// editors, and clears the guard on every result.
    ///
    /// # Errors
    ///
    /// Returns the editor-specific page-record creation error after clearing
    /// the re-entry guard.
    pub fn activate_page<A: SchematicPageActivation>(
        &mut self,
        adapter: &mut A,
        owning_page: PageId,
        requested_context: Option<SecondaryContextId>,
    ) -> Result<ActivationOutcome, A::Error> {
        if self.activation_in_progress {
            return Ok(ActivationOutcome::ReentrantNoOp);
        }

        self.activation_in_progress = true;
        let result = self.activate_page_inner(adapter, owning_page, requested_context);
        self.activation_in_progress = false;
        result
    }

    #[must_use]
    pub fn open_pages(&self) -> &[OpenPageRecord] {
        &self.open_pages
    }

    #[must_use]
    pub const fn active_record_index(&self) -> Option<usize> {
        self.active_record_index
    }

    #[must_use]
    pub const fn activation_in_progress(&self) -> bool {
        self.activation_in_progress
    }

    fn activate_page_inner<A: SchematicPageActivation>(
        &mut self,
        adapter: &mut A,
        owning_page: PageId,
        requested_context: Option<SecondaryContextId>,
    ) -> Result<ActivationOutcome, A::Error> {
        let secondary_context = requested_context.or_else(|| adapter.current_secondary_context());
        let (record_index, source) = if let Some(index) =
            find_open_page_index(&self.open_pages, owning_page, secondary_context)
        {
            (index, ActivationSource::Existing)
        } else {
            let Some(record) = adapter.create_page_record(owning_page, secondary_context)? else {
                return Ok(ActivationOutcome::Unavailable);
            };
            self.open_pages.push(record);
            (self.open_pages.len() - 1, ActivationSource::Created)
        };

        let record = self.open_pages[record_index];
        adapter.store_current_context();
        adapter.set_active_record(record);
        self.active_record_index = Some(record_index);
        adapter.select_schematic_tab(record.tab_index);
        adapter.refresh_dependent_editors(record);

        Ok(ActivationOutcome::Activated {
            record_index,
            source,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeNode {
    pub id: TreeNodeId,
    pub parent: Option<TreeNodeId>,
    pub circuit_object: Option<CircuitObject>,
}

impl TreeNode {
    #[must_use]
    pub const fn root(id: TreeNodeId) -> Self {
        Self {
            id,
            parent: None,
            circuit_object: None,
        }
    }

    #[must_use]
    pub const fn child(
        id: TreeNodeId,
        parent: TreeNodeId,
        circuit_object: Option<CircuitObject>,
    ) -> Self {
        Self {
            id,
            parent: Some(parent),
            circuit_object,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKey {
    F3,
    Other,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SearchTextTone {
    #[default]
    Inherited,
    Active,
    Inactive,
}

impl SearchTextTone {
    #[must_use]
    pub const fn recovered_color(self) -> Option<u32> {
        match self {
            Self::Inherited => None,
            Self::Active => Some(SEARCH_COLOR_ACTIVE),
            Self::Inactive => Some(SEARCH_COLOR_INACTIVE),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchRequest {
    pub query: String,
    pub start_index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    TreeSelectionChanged(Option<TreeNode>),
    CircuitTreeClicked,
    SearchChanged(String),
    SearchEntered,
    SearchExited,
    SearchKeyDown(SearchKey),
}

/// Narrow integration boundary from the Component Explorer to the active
/// Schematic Editor document.
pub trait SchematicNavigation {
    fn clear_active_selection(&mut self);

    fn open_page_index(&self, page: PageId) -> Option<usize>;

    fn active_page_index(&self) -> Option<usize>;

    fn activate_page(&mut self, page: PageId);

    fn has_active_selection_collection(&self) -> bool;

    fn select_target_and_identity_matches(&mut self, target: CircuitObject);

    fn visible_rectangle(&self) -> Rectangle;

    fn pan_to_reveal(&mut self, target: CircuitObject, margin: f32);
}

/// Supplies the category of the payload attached to a tree node's parent.
pub trait DockRefreshNode {
    fn parent_payload_category(&self) -> Option<u16>;
}

/// Supplies the recovered fields used to order two Component Explorer rows.
pub trait ComparableTreeNode {
    fn payload_category(&self) -> Option<u16>;

    fn label(&self) -> &str;
}

/// Clears the host's singleton reference when the explorer is destroyed.
pub trait ComponentExplorerRegistry {
    fn clear_component_explorer(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseDisposition {
    Free,
}

impl CloseDisposition {
    #[must_use]
    pub const fn recovered_code(self) -> u8 {
        match self {
            Self::Free => 2,
        }
    }
}

#[derive(Debug)]
pub struct Window {
    selected_node: Option<TreeNode>,
    docking_active: bool,
    search_focus_active: bool,
    search_text: String,
    search_text_tone: SearchTextTone,
    next_search_index: usize,
    pending_search: Option<SearchRequest>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            selected_node: None,
            docking_active: false,
            search_focus_active: false,
            search_text: SEARCH_PLACEHOLDER.to_owned(),
            search_text_tone: SearchTextTone::Inherited,
            next_search_index: 0,
            pending_search: None,
        }
    }
}

impl Window {
    pub fn update(
        &mut self,
        message: Message,
        schematic: &mut impl SchematicNavigation,
    ) -> Task<Message> {
        match message {
            Message::TreeSelectionChanged(node) => self.selected_node = node,
            Message::CircuitTreeClicked => self.synchronize_tree_selection(schematic),
            Message::SearchChanged(value) => self.on_search_changed(value),
            Message::SearchEntered => self.on_search_enter(),
            Message::SearchExited => self.on_search_exit(),
            Message::SearchKeyDown(key) => self.on_search_key_down(key),
        }

        Task::none()
    }

    /// Synchronizes a Component Explorer click with the active schematic.
    ///
    /// This is an original Rust implementation traced to Ghidra function
    /// `0x013AB400`, symbol `FUN_013ab400`. A root, missing node, or child
    /// without a circuit object clears the current selection. A valid object
    /// activates its owning page when needed, replaces the active selection,
    /// and requests a pan with a 50-unit margin only when the object is outside
    /// the visible rectangle.
    pub fn synchronize_tree_selection(&self, schematic: &mut impl SchematicNavigation) {
        let Some(node) = self.selected_node else {
            schematic.clear_active_selection();
            return;
        };

        if node.parent.is_none() {
            schematic.clear_active_selection();
            return;
        }

        let Some(target) = node.circuit_object else {
            schematic.clear_active_selection();
            return;
        };

        if schematic.open_page_index(target.owning_page()) != schematic.active_page_index() {
            schematic.activate_page(target.owning_page());
        }

        if !schematic.has_active_selection_collection() {
            return;
        }

        schematic.clear_active_selection();
        schematic.select_target_and_identity_matches(target);

        if !rectangle_contains(schematic.visible_rectangle(), target.bounds) {
            schematic.pan_to_reveal(target, VIEWPORT_MARGIN);
        }
    }

    /// Maps `frmComponentExplorer.OnClose` to the recovered free-on-close
    /// result (Ghidra `0x013AB310`, symbol `FUN_013ab310`).
    #[must_use]
    pub const fn close_disposition(&self) -> CloseDisposition {
        CloseDisposition::Free
    }

    /// Clears the singleton form reference for `frmComponentExplorer.OnDestroy`
    /// (Ghidra `0x013AB320`, symbol `FUN_013ab320`).
    pub fn on_destroy(registry: &mut impl ComponentExplorerRegistry) {
        registry.clear_component_explorer();
    }

    /// Translates `frmComponentExplorer.OnStartDock` (Ghidra `0x013AB330`,
    /// symbol `FUN_013ab330`) and marks the recovered docking flag as active.
    pub const fn on_start_dock(&mut self) {
        self.docking_active = true;
    }

    #[must_use]
    pub const fn is_docking_active(&self) -> bool {
        self.docking_active
    }

    /// Supplies the search-focus state used by the recovered draw and expansion
    /// handlers. The corresponding focus callbacks are separate porting tasks.
    pub const fn set_search_focus_active(&mut self, active: bool) {
        self.search_focus_active = active;
    }

    /// Queues a circuit-tree search after an iced text-input edit.
    ///
    /// This ports `edSearch.OnChange`, Ghidra function `0x013AB7C0`, symbol
    /// `FUN_013ab7c0`. The recovered handler calls `FUN_013ac520` only when the
    /// edit reports user modification. Iced emits [`Message::SearchChanged`]
    /// for user input, while [`Self::set_search_text_programmatically`] changes
    /// display state without queuing a request. A changed query always starts
    /// the shared search helper at index zero.
    pub fn on_search_changed(&mut self, value: String) {
        self.search_text = value;
        self.pending_search = Some(SearchRequest {
            query: self.search_text.clone(),
            start_index: 0,
        });
    }

    /// Applies the search edit's focused state and active text color.
    ///
    /// This ports `edSearch.OnEnter`, Ghidra function `0x013AB840`, symbol
    /// `FUN_013ab840`.
    pub const fn on_search_enter(&mut self) {
        self.search_focus_active = true;
        self.search_text_tone = SearchTextTone::Active;
    }

    /// Applies the search edit's unfocused state and inactive text color.
    ///
    /// This ports `edSearch.OnExit`, Ghidra function `0x013AB870`, symbol
    /// `FUN_013ab870`.
    pub const fn on_search_exit(&mut self) {
        self.search_text_tone = SearchTextTone::Inactive;
        self.search_focus_active = false;
    }

    /// Queues the next circuit-tree search only for F3.
    ///
    /// This ports `edSearch.OnKeyDown`, Ghidra function `0x013AB8A0`, symbol
    /// `FUN_013ab8a0`. Other keys are no-ops. F3 passes the next index stored
    /// after the prior shared-search result.
    pub fn on_search_key_down(&mut self, key: SearchKey) {
        if key == SearchKey::F3 {
            self.pending_search = Some(SearchRequest {
                query: self.search_text.clone(),
                start_index: self.next_search_index,
            });
        }
    }

    /// Changes the edit text without representing a user modification.
    pub fn set_search_text_programmatically(&mut self, value: String) {
        self.search_text = value;
    }

    /// Stores the next index produced by the separate shared-search helper.
    pub const fn record_search_match(&mut self, selected_index: usize) {
        self.next_search_index = selected_index + 1;
    }

    #[must_use]
    pub fn search_text(&self) -> &str {
        &self.search_text
    }

    #[must_use]
    pub const fn search_text_tone(&self) -> SearchTextTone {
        self.search_text_tone
    }

    #[must_use]
    pub const fn next_search_index(&self) -> usize {
        self.next_search_index
    }

    pub const fn take_search_request(&mut self) -> Option<SearchRequest> {
        self.pending_search.take()
    }

    /// Translates `frmComponentExplorer.OnEndDock` (Ghidra `0x013AB340`,
    /// symbol `FUN_013ab340`). Refreshes each row whose parent payload has
    /// category `0x39`, then clears the docking flag.
    pub fn on_end_dock<T: DockRefreshNode>(&mut self, nodes: &[T], mut refresh_39: impl FnMut(&T)) {
        for node in nodes {
            if node.parent_payload_category() == Some(0x39) {
                refresh_39(node);
            }
        }

        self.docking_active = false;
    }

    /// Allows `frmComponentExplorer.pnlHome.tvCircuit.OnCollapsing` when a dock
    /// interaction is active or the cursor is on the tree expansion button
    /// (Ghidra `0x013AB500`, symbol `FUN_013ab500`).
    #[must_use]
    pub const fn can_collapse(&self, hit_test: u16) -> bool {
        self.docking_active || hit_test == TREE_HIT_ON_BUTTON
    }

    /// Allows `frmComponentExplorer.pnlHome.tvCircuit.OnExpanding` when docking,
    /// search focus, or an expansion-button hit is active (Ghidra `0x013AB740`,
    /// symbol `FUN_013ab740`).
    #[must_use]
    pub const fn can_expand(&self, hit_test: u16) -> bool {
        self.docking_active || self.search_focus_active || hit_test == TREE_HIT_ON_BUTTON
    }

    /// Translates `frmComponentExplorer.OnDblClick` (Ghidra `0x013AB6E0`,
    /// symbol `FUN_013ab6e0`). An available payload must pass the recovered
    /// eligibility check before the Schematic Editor properties command runs.
    pub fn on_dbl_click<T>(
        &self,
        selected_payload: Option<&T>,
        is_eligible: impl FnOnce(&T) -> bool,
        edit_properties: impl FnOnce(),
    ) -> bool {
        let Some(payload) = selected_payload else {
            return false;
        };

        if !is_eligible(payload) {
            return false;
        }

        edit_properties();
        true
    }

    /// Returns the recovered brush color for
    /// `frmComponentExplorer.pnlHome.tvCircuit.OnCustomDrawItem` while search
    /// focus is active (Ghidra `0x013AB670`, symbol `FUN_013ab670`).
    #[must_use]
    pub const fn custom_draw_color(&self, selected: bool) -> Option<u32> {
        if self.search_focus_active {
            if selected {
                Some(TREE_COLOR_SEARCH_SELECTION)
            } else {
                Some(TREE_COLOR_NORMAL)
            }
        } else {
            None
        }
    }

    /// Translates `frmComponentExplorer` comparator helper at
    /// `0x013AB570` (`FUN_013ab570`): category `0x39` entries precede other
    /// payloads. Rows with missing or excluded payloads compare equal. All
    /// remaining rows use the host's locale-aware label comparison.
    pub fn compare_circuit_node<T: ComparableTreeNode>(
        &self,
        left: Option<&T>,
        right: Option<&T>,
        compare_labels: impl FnOnce(&str, &str) -> Ordering,
    ) -> Ordering {
        let (Some(left), Some(right)) = (left, right) else {
            return Ordering::Equal;
        };

        let (Some(left_category), Some(right_category)) =
            (left.payload_category(), right.payload_category())
        else {
            return Ordering::Equal;
        };

        if left_category == 0x39 && right_category != 0x39 {
            return Ordering::Less;
        }

        if left_category != 0x39 && right_category == 0x39 {
            return Ordering::Greater;
        }

        compare_labels(left.label(), right.label())
    }
}

fn rectangle_contains(outer: Rectangle, inner: Rectangle) -> bool {
    let bottom_right = Point::new(inner.x + inner.width, inner.y + inner.height);
    outer.contains(inner.position()) && outer.contains(bottom_right)
}

/// How far one step into the tree moves a line across.
const INDENT: usize = 14;

/// One line of the tree, as the shell hands it over.
///
/// The explorer does not hold the circuit - the editor does - so what to
/// draw comes in from outside. That keeps the window free of the sheet and
/// lets the tree be checked without one.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// What the line stands for.
    pub node: TreeNode,
    /// What it says.
    pub label: String,
    /// How far in it sits: a circuit is at nothing, a part in it at one.
    pub depth: usize,
}

impl Row {
    /// A line for a circuit, which has no object of its own.
    #[must_use]
    pub fn circuit(id: TreeNodeId, label: impl Into<String>) -> Self {
        Self {
            node: TreeNode::root(id),
            label: label.into(),
            depth: 0,
        }
    }

    /// A line for something on a circuit.
    #[must_use]
    pub fn part(
        id: TreeNodeId,
        parent: TreeNodeId,
        object: CircuitObject,
        label: impl Into<String>,
    ) -> Self {
        Self {
            node: TreeNode::child(id, parent, Some(object)),
            label: label.into(),
            depth: 1,
        }
    }
}

impl Window {
    /// Whether a line is the one picked out.
    #[must_use]
    pub fn is_selected(&self, row: &Row) -> bool {
        self.selected_node
            .is_some_and(|selected| selected.id == row.node.id)
    }

    /// The search box over the tree, which is what the form has.
    ///
    /// Clicking a line picks it out and then asks the sheet to show it,
    /// which is the two messages the recovered routine expects in that
    /// order.
    #[must_use]
    pub fn view(&self, rows: &[Row]) -> Element<'_, Message> {
        let search = text_input(SEARCH_PLACEHOLDER, self.search_text())
            .on_input(Message::SearchChanged)
            .on_submit(Message::SearchEntered)
            .size(12)
            .padding(4);

        let mut tree = column![].spacing(1);
        for row in rows {
            #[allow(
                clippy::cast_precision_loss,
                reason = "the tree is two deep, so this is 0 or 14"
            )]
            let indent = (row.depth * INDENT) as f32;
            let face = if self.is_selected(row) {
                format!("> {}", row.label)
            } else {
                row.label.clone()
            };
            tree = tree.push(
                button(text(face).size(12))
                    .padding(iced::Padding {
                        top: 2.0,
                        right: 6.0,
                        bottom: 2.0,
                        left: 6.0 + indent,
                    })
                    .width(Length::Fill)
                    .on_press(Message::TreeSelectionChanged(Some(row.node)))
                    .style(button::text),
            );
        }

        container(column![search, scrollable(tree).height(Length::Fill)].spacing(6))
            .padding(6)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[cfg(test)]
mod component_explorer_tests;
