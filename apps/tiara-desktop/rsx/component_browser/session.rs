//! Own selection and request lifetimes independently of the visible tool panel.
mod metadata;

use super::{BrowserCommand, Entry, Model, Preview};
use metadata::{BasicPart, Definitions, ModelDrawing, Rows};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Panel availability, request status and native capabilities vary independently"
)]
struct Configuration {
    active: bool,
    group: String,
    offset: usize,
    saved_total: usize,
    saved_pending: bool,
    libraries: usize,
    installed: bool,
    total_models: usize,
    categories: Vec<String>,
    native_document: bool,
    symbol_revision: u64,
}

impl Configuration {
    fn all(&self) -> bool {
        self.group == "*" || (self.group.is_empty() && self.libraries > 0)
    }

    fn categories(&self) -> Option<&[String]> {
        (self.installed && (self.total_models > 0 || !self.categories.is_empty()))
            .then_some(self.categories.as_slice())
    }

    fn search(&self, text: &str) -> Option<CatalogueQuery> {
        let category = self.group.strip_prefix("model:");
        if !self.active || self.categories().is_none() || !(self.all() || category.is_some()) {
            return None;
        }
        Some(CatalogueQuery {
            text: text.into(),
            category: category.unwrap_or_default().into(),
            offset: self.offset,
        })
    }
}

#[derive(Default, Deserialize)]
struct CataloguePage {
    total: usize,
    offset: usize,
    entries: Vec<Model>,
}

#[derive(PartialEq, Serialize)]
struct CatalogueQuery {
    text: String,
    category: String,
    offset: usize,
}

#[derive(Serialize)]
enum PreviewQuery {
    Model(u64),
    Component(String),
}

#[derive(Deserialize)]
enum BrowserEvent {
    Configure(Configuration),
    Ui(Box<BrowserCommand>),
    Error(String),
    Results(CataloguePage),
    Drawing(ModelDrawing),
    DrawingFailed(String),
    Saved(u64),
    Page(usize),
    Reload,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Effects {
    group: Option<String>,
    tool: Option<String>,
    reset: Option<usize>,
    select: Option<u64>,
    place_model: Option<(u64, String)>,
    place_component: Option<(String, String)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BrowserResponse<'a> {
    effects: Effects,
    count: usize,
    total: usize,
    search: Option<&'a CatalogueQuery>,
    preview_query: Option<PreviewQuery>,
    revision: u32,
    basic: Option<BasicPart<'a>>,
    metadata: Rows,
    native: bool,
    view: BrowserSnapshot<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BrowserSnapshot<'a> {
    categories: Option<&'a [String]>,
    text: &'a str,
    model: Option<&'a Model>,
    models: &'a [Model],
    component: Option<&'a Entry>,
    family: Option<&'a Entry>,
    preview: &'a Preview,
    model_total: usize,
    pending: bool,
    error: &'a str,
}

#[wasm_bindgen]
pub struct ComponentBrowserSession {
    definitions: Definitions,
    config: Configuration,
    count: usize,
    text: String,
    search: Option<CatalogueQuery>,
    loading: bool,
    error: String,
    page: CataloguePage,
    model: Option<Model>,
    component: Option<Entry>,
    family: Option<Entry>,
    revision: u32,
    preview: Preview,
    drawing: Option<ModelDrawing>,
}

#[wasm_bindgen]
impl ComponentBrowserSession {
    #[wasm_bindgen(constructor)]
    pub fn new(definitions: &str) -> Result<Self, JsError> {
        Ok(Self {
            definitions: serde_json::from_str(definitions)?,
            config: Configuration::default(),
            count: 0,
            text: String::new(),
            search: None,
            loading: false,
            error: String::new(),
            page: CataloguePage::default(),
            model: None,
            component: None,
            family: None,
            revision: 0,
            preview: Preview::default(),
            drawing: None,
        })
    }

    pub fn dispatch(&mut self, event: &str) -> Result<String, JsError> {
        let mut effects = Effects::default();
        match serde_json::from_str(event)? {
            BrowserEvent::Configure(config) => self.configure(config),
            BrowserEvent::Ui(command) => self.apply(*command, &mut effects),
            BrowserEvent::Error(message) => {
                self.error = message;
                self.loading = false;
            }
            BrowserEvent::Results(mut page) => {
                // A catalogue may clamp offsets beyond the last page. Do not
                // repeat those models alongside a later saved library page.
                if page.offset != self.config.offset {
                    page.entries.clear();
                }
                self.page = page;
                self.loading = false;
            }
            BrowserEvent::Drawing(drawing) => {
                self.preview.busy = false;
                if let Some(entry) = &self.component
                    && !drawing.symbol.available
                {
                    self.preview.error = format!("Error: {}: symbol unavailable.", entry.name);
                } else {
                    self.preview.notices = Some(drawing.symbol.notices.clone());
                    self.drawing = Some(drawing);
                }
            }
            BrowserEvent::DrawingFailed(message) => {
                self.preview.busy = false;
                self.preview.error = message;
            }
            BrowserEvent::Saved(id) => {
                self.clear(&mut effects);
                effects.select = Some(id);
            }
            BrowserEvent::Page(offset) => {
                self.clear(&mut effects);
                effects.reset = Some(offset);
            }
            BrowserEvent::Reload => {
                self.clear(&mut effects);
                self.text.clear();
                self.refresh();
            }
        }
        Ok(serde_json::to_string(&self.snapshot(effects))?)
    }
}

impl ComponentBrowserSession {
    fn configure(&mut self, config: Configuration) {
        let refresh = self.config.symbol_revision != config.symbol_revision
            || (self.component.is_some() && self.config.native_document != config.native_document);
        self.config = config;
        self.refresh();
        if refresh {
            self.reload_preview();
        }
    }

    fn refresh(&mut self) {
        let next = self.config.search(&self.text);
        if self.search == next {
            return;
        }
        self.search = next;
        self.loading = self.search.is_some();
        self.page = CataloguePage::default();
        if self.loading {
            self.error.clear();
            if self.model.take().is_some() {
                self.reload_preview();
            }
        }
    }

    fn preview_query(&self) -> Option<PreviewQuery> {
        if let Some(model) = &self.model {
            return model
                .reason
                .is_empty()
                .then_some(PreviewQuery::Model(model.id));
        }
        let item = self.component.as_ref()?;
        if item.kind.is_some() || item.category.is_some() {
            return None;
        }
        item.key
            .as_ref()
            .filter(|key| !key.is_empty())
            .map(|key| PreviewQuery::Component(key.clone()))
    }

    fn reload_preview(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.drawing = None;
        self.preview = Preview {
            busy: self.preview_query().is_some(),
            ..Preview::default()
        };
    }

    fn clear(&mut self, effects: &mut Effects) {
        self.component = None;
        self.family = None;
        self.model = None;
        effects.tool = Some("select".into());
        self.reload_preview();
    }

    fn apply(&mut self, command: BrowserCommand, effects: &mut Effects) {
        match command {
            BrowserCommand::Count(count) => self.count = count,
            BrowserCommand::ResetGroup => effects.group = Some(String::new()),
            BrowserCommand::PlaceComponent => {
                if let Some(entry) = &self.component
                    && let Some(key) = &entry.key
                {
                    effects.place_component = Some((key.clone(), entry.name.clone()));
                }
            }
            BrowserCommand::PlaceModel => {
                if let Some(model) = &self.model {
                    effects.place_model = Some((model.id, model.name.clone()));
                }
            }
            BrowserCommand::Choose {
                component,
                family,
                tool,
            } => {
                self.model = None;
                self.component = Some(*component);
                self.family = family.map(|item| *item);
                effects.tool = Some(tool);
                self.reload_preview();
            }
            BrowserCommand::Variant(id) => {
                effects.tool = Some("select".into());
                self.component = self
                    .family
                    .as_ref()
                    .and_then(|family| family.variants.iter().find(|item| item.id == id))
                    .cloned();
                self.reload_preview();
            }
            BrowserCommand::Model(id) => {
                self.clear(effects);
                self.model = self
                    .page
                    .entries
                    .iter()
                    .find(|entry| entry.id == id)
                    .cloned();
                self.reload_preview();
            }
            BrowserCommand::Search(text) => {
                self.clear(effects);
                effects.reset = Some(0);
                self.text = text;
                self.refresh();
            }
            BrowserCommand::Group(group) => {
                self.clear(effects);
                effects.reset = Some(0);
                effects.group = Some(group);
            }
            BrowserCommand::Category(category) => {
                self.clear(effects);
                effects.reset = Some(0);
                self.text.clear();
                effects.group = Some(category);
            }
        }
    }

    fn snapshot(&self, effects: Effects) -> BrowserResponse<'_> {
        let config = &self.config;
        let saved = config.all() || config.group.starts_with("library:");
        let basic = self
            .component
            .as_ref()
            .and_then(|item| self.definitions.part(item));
        BrowserResponse {
            effects,
            count: self.count,
            total: self.count + self.page.total + config.saved_total,
            search: self.search.as_ref(),
            preview_query: self.preview_query(),
            revision: self.revision,
            basic,
            metadata: self.metadata(),
            native: config.native_document
                && self
                    .component
                    .as_ref()
                    .and_then(|item| item.native_kind.as_ref())
                    .is_some_and(|kind| !kind.is_empty()),
            view: BrowserSnapshot {
                categories: config.categories(),
                text: &self.text,
                model: self.model.as_ref(),
                models: &self.page.entries,
                component: self.component.as_ref(),
                family: self.family.as_ref(),
                preview: &self.preview,
                model_total: self.page.total,
                pending: self.loading || (saved && config.saved_pending),
                error: &self.error,
            },
        }
    }
}
