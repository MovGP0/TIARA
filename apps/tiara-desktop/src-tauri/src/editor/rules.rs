use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::{Document, Id};
use tiara_core::analysis_options::ErcOptions;
use tiara_core::electrical_rules::{ElectricalRulesSettings, PresentationOptions};
use tiara_core::user_settings::UserSettings;

use super::{Editor, Snapshot};

static NEXT_CHECK: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RulesOptions {
    pub automatic: bool,
    pub show_warnings: bool,
    pub recurse: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesRow {
    pub message: String,
    pub kind: String,
    pub ids: Vec<u32>,
    pub path: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesReport {
    pub session: String,
    pub summary: String,
    pub rows: Vec<RulesRow>,
    pub options: RulesOptions,
    pub show_window: bool,
    pub has_issues: bool,
}

#[derive(Debug)]
pub(super) struct RulesState {
    settings: ErcOptions,
    preferences: UserSettings,
    pub options: RulesOptions,
    pub report: Option<RulesReport>,
    source: Option<Document>,
    previous_issues: bool,
    classes: Option<BTreeMap<String, String>>,
}

impl Default for RulesState {
    fn default() -> Self {
        Self::new(UserSettings::in_memory())
    }
}

impl RulesState {
    pub fn new(preferences: UserSettings) -> Self {
        let enabled = |key| preferences.get(key) == Some("true");
        Self {
            settings: ElectricalRulesSettings::built_in_defaults().rules,
            options: RulesOptions {
                automatic: enabled("ERC.Automatic"),
                show_warnings: enabled("ERC.ShowWarnings"),
                recurse: enabled("ERC.MultiLevel"),
            },
            preferences,
            report: None,
            source: None,
            previous_issues: false,
            classes: None,
        }
    }

    pub fn clear_report(&mut self) {
        self.report = None;
        self.source = None;
        self.previous_issues = false;
    }

    fn change(&mut self, options: RulesOptions) {
        self.options = options;
        for (key, value) in [
            ("ERC.Automatic", options.automatic),
            ("ERC.ShowWarnings", options.show_warnings),
            ("ERC.MultiLevel", options.recurse),
        ] {
            self.preferences
                .set(key, if value { "true" } else { "false" });
        }
        if let Some(report) = &mut self.report {
            report.options = options;
        }
    }

    fn run(
        &mut self,
        project: Document,
        active: &Document,
        path: &[Id],
        manual: bool,
    ) -> RulesReport {
        let classes = self.classes.get_or_insert_with(|| {
            let Some(root) = std::env::var_os("TIARA_TINA_HOME") else {
                return BTreeMap::new();
            };
            tiara_circuit::component_registry::Registry::read(
                &tiara_circuit::component_registry::file_in(std::path::Path::new(&root)),
            )
            .groups()
            .iter()
            .flat_map(|group| &group.entries)
            .flat_map(|entry| {
                [
                    (entry.id.clone(), entry.handler.clone()),
                    (entry.caption(), entry.handler.clone()),
                ]
            })
            .collect()
        });
        let mut rows = Vec::new();
        collect_rows(
            active,
            &path.iter().map(|id| id.number()).collect::<Vec<_>>(),
            "",
            self.options,
            &self.settings,
            classes,
            &mut rows,
        );
        let errors = rows.iter().filter(|row| row.kind == "error").count();
        let warnings = rows.iter().filter(|row| row.kind == "warning").count();
        let incomplete = rows.iter().filter(|row| row.kind == "coverage").count();
        let has_issues = errors != 0 || warnings != 0 || incomplete != 0;
        // The recovered packed result includes an initialization status. It is
        // not a severity mask for this document adapter. Use the owned rows so
        // a successful initialization cannot open an empty automatic report.
        let show_window = manual
            || errors != 0
            || incomplete != 0
            || (self.options.show_warnings && (has_issues || self.previous_issues));
        self.previous_issues = has_issues;
        let report = RulesReport {
            session: NEXT_CHECK.fetch_add(1, Ordering::Relaxed).to_string(),
            summary: format!(
                "Electrical rules check: {errors} errors, {warnings} warnings, {incomplete} incomplete pin classifications"
            ),
            has_issues,
            rows,
            options: self.options,
            show_window,
        };
        self.report = Some(report.clone());
        self.source = Some(project);
        report
    }

    fn selected_row(
        &self,
        session: &str,
        index: usize,
        project: &Document,
    ) -> Result<RulesRow, String> {
        let report = self
            .report
            .as_ref()
            .filter(|report| report.session == session)
            .ok_or("This rules-check result is no longer current.")?;
        if !self
            .source
            .as_ref()
            .is_some_and(|source| source.same_contents(project))
        {
            return Err("The circuit changed. Re-check it before selecting a finding.".into());
        }
        let row = report
            .rows
            .get(index)
            .filter(|row| !row.ids.is_empty())
            .ok_or("This result has no schematic target.")?;
        Ok(row.clone())
    }
}

fn collect_rows(
    document: &Document,
    path: &[u32],
    prefix: &str,
    options: RulesOptions,
    rules: &ErcOptions,
    classes: &BTreeMap<String, String>,
    rows: &mut Vec<RulesRow>,
) {
    let settings = ElectricalRulesSettings {
        rules: rules.clone(),
        presentation: PresentationOptions::default(),
    };
    let report = tiara_core::rules_check::check_with_classes(document, &settings, &|kind| {
        classes.get(kind).cloned()
    });
    for row in report.rows {
        rows.push(RulesRow {
            message: format!("{prefix}{}", row.message),
            kind: row.metadata.unwrap_or_else(|| "status".into()),
            ids: row
                .targets
                .iter()
                .filter_map(|target| u32::try_from(target.object.0).ok())
                .collect(),
            path: path.to_vec(),
        });
    }
    for (id, pin) in tiara_circuit::netlist::loose_pins(document)
        .into_iter()
        .filter(|_| rules.warn_unconnected_pins)
    {
        let name = document
            .parts()
            .iter()
            .find(|part| part.id == id)
            .map_or("Component", |part| {
                if part.label.is_empty() {
                    &part.kind
                } else {
                    &part.label
                }
            });
        rows.push(RulesRow {
            message: format!("{prefix}{name} pin {pin} is joined to nothing"),
            kind: "warning".into(),
            ids: vec![id.number()],
            path: path.to_vec(),
        });
    }
    if options.recurse {
        for part in document.parts().iter().filter(|part| !part.hidden) {
            if let Some(body) = document.macro_body(part.id) {
                let mut child = path.to_vec();
                child.push(part.id.number());
                collect_rows(
                    body,
                    &child,
                    &format!("{prefix}{} / ", part.label),
                    options,
                    rules,
                    classes,
                    rows,
                );
            }
        }
    }
}

impl Editor {
    pub fn configure_rules(&mut self, preferences: UserSettings) {
        let settings = self.rules.settings.clone();
        self.rules = RulesState::new(preferences);
        self.rules.settings = settings;
    }

    /// Applies global ERC preferences without editing the schematic or history.
    pub fn configure_analysis_erc(&mut self, settings: ErcOptions) {
        if self.rules.settings != settings {
            self.rules.settings = settings;
            self.rules.clear_report();
            self.refresh_automatic_rules();
        }
    }

    #[must_use]
    pub fn check_rules(&mut self) -> RulesReport {
        self.rules.run(
            self.sheet.project_document(),
            self.sheet.document(),
            &self.sheet.macro_path(),
            true,
        )
    }

    pub fn change_rules_options(&mut self, options: RulesOptions) {
        self.rules.change(options);
    }

    pub const fn close_rules(&mut self) {
        if let Some(report) = &mut self.rules.report {
            report.show_window = false;
        }
    }

    pub(super) fn refresh_automatic_rules(&mut self) {
        if tiara_core::electrical_rules::should_run_automatic_check(
            0,
            0,
            false,
            self.rules.options.automatic,
            false,
        ) {
            self.rules.run(
                self.sheet.project_document(),
                self.sheet.document(),
                &self.sheet.macro_path(),
                false,
            );
        }
    }

    /// Selects only targets owned by a current, unchanged rules-check report.
    /// # Errors
    /// Refuses stale reports, missing rows, and unavailable macro targets.
    pub fn select_rules_result(&mut self, session: &str, index: usize) -> Result<Snapshot, String> {
        let row = self
            .rules
            .selected_row(session, index, &self.sheet.project_document())?;
        let mut candidate = self.sheet.clone();
        while candidate.inside_macro() {
            candidate.leave_macro();
        }
        for ancestor in row.path {
            let id = Self::find_id(&candidate, ancestor)?;
            if candidate.document().macro_body(id).is_none() {
                return Err("The result macro is no longer available.".into());
            }
            candidate.select(id, false);
            if !candidate.enter_macro() {
                return Err("The result macro cannot be opened.".into());
            }
        }
        let targets = row
            .ids
            .into_iter()
            .map(|id| Self::find_id(&candidate, id))
            .collect::<Result<Vec<_>, _>>()?;
        candidate.clear_selection();
        for target in targets {
            candidate.select(target, true);
        }
        self.sheet = candidate;
        self.refresh_scope_symbols();
        Ok(self.snapshot())
    }
}
