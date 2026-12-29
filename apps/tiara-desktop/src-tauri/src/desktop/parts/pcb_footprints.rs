//! PCB Design snapshots only the FPL entries requested by this board. A raw
//! record index is meaningful only together with its file and source tier.
use super::{Asset, BTreeMap, BTreeSet, Footprint, Path, Serialize, Store};
use std::sync::Arc;
use tiara_circuit::pcb::{Board, Component};
use tiara_core::pcb_design::{FplSource, Layout, fpl_footprint};
use tiara_format_kicad_footprint::{
    FootprintMapper, codec::FootprintRecord, geometry::board_graphics,
};
use tiara_format_ports::ImportMapper;
use tiara_parts::FootprintGraphic;

mod files;
#[cfg(all(test, feature = "ipc-tests"))]
mod tests;

type Model = Result<Arc<Footprint>, String>;

pub(in crate::desktop) struct Module {
    pub footprint: Footprint,
    pub graphics: Vec<FootprintGraphic>,
}

impl Module {
    pub(in crate::desktop) fn read(bytes: &[u8]) -> std::io::Result<Self> {
        let root = tiara_kicad_sexpr::parse(bytes, "footprint")?;
        Ok(Self {
            footprint: FootprintMapper.to_model(&FootprintRecord::read(&root)?)?,
            graphics: board_graphics(&root)?,
        })
    }
}

#[derive(Clone)]
struct Record {
    source: FplSource,
    model: Model,
}

#[derive(Serialize)]
pub(in crate::desktop) struct Choice {
    id: usize,
    label: String,
}

pub(in crate::desktop) struct Assignment {
    selected: Model,
    graphics: Vec<FootprintGraphic>,
    source: Option<FplSource>,
    module: Option<String>,
    records: Vec<Record>,
    issue: Option<String>,
}

pub(in crate::desktop) fn label(source: &FplSource) -> String {
    let tier = match source.origin.as_str() {
        "installation" => "Installation",
        "catalog" => "User catalog",
        _ => "Session",
    };
    format!("{tier} · {} · record {}", source.library, source.record)
}

impl Assignment {
    pub(in crate::desktop) fn footprint(&self) -> Result<&Footprint, &String> {
        self.selected.as_deref()
    }

    pub(in crate::desktop) const fn source(&self) -> Option<&FplSource> {
        self.source.as_ref()
    }

    pub(in crate::desktop) fn source_label(&self) -> Option<String> {
        self.source().map(label).or_else(|| self.module.clone())
    }

    pub(in crate::desktop) fn issue(&self) -> Option<String> {
        self.issue.clone()
    }

    pub(in crate::desktop) fn choices(&self) -> Vec<Choice> {
        let choices: Vec<_> = self
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| r.model.is_ok())
            .map(|(id, r)| Choice {
                id,
                label: label(&r.source),
            })
            .collect();
        if self.source.is_some() && choices.len() == 1 {
            Vec::new()
        } else {
            choices
        }
    }

    pub(in crate::desktop) fn graphics(&self) -> &[FootprintGraphic] {
        &self.graphics
    }

    pub(in crate::desktop) fn use_module(&mut self, model: Module, file: &Path) {
        self.selected = Ok(Arc::new(model.footprint));
        self.graphics = model.graphics;
        self.source = None;
        self.module = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        self.issue = None;
    }

    pub(in crate::desktop) fn select(&mut self, id: usize) -> Result<(), String> {
        let record = self.records.get(id).ok_or("Unknown FPL record.")?;
        let model = record.model.clone()?;
        self.selected = Ok(model);
        self.graphics.clear();
        self.source = Some(record.source.clone());
        self.module = None;
        self.issue = None;
        Ok(())
    }

    fn new(
        name: &str,
        fallback: Result<Module, String>,
        records: Vec<Record>,
        problem: Option<String>,
    ) -> Self {
        let (selected, graphics) = match fallback {
            Ok(module) => (Ok(Arc::new(module.footprint)), module.graphics),
            Err(error) => (Err(error), Vec::new()),
        };
        let mut result = Self {
            selected,
            graphics,
            source: None,
            module: None,
            records,
            issue: None,
        };
        // An unreadable file could hide another record with the same name.
        // Leave verified alternatives available for explicit selection.
        let error = if let Some(problem) = problem {
            problem
        } else if let Some(first) = result.records.first() {
            if result
                .records
                .get(1)
                .is_some_and(|next| next.source.origin == first.source.origin)
            {
                format!("Multiple FPL records match {name}. Choose a footprint record.")
            } else if let Err(why) = &first.model {
                format!("{}: {why}", label(&first.source))
            } else {
                result.selected = first.model.clone();
                result.graphics.clear();
                result.source = Some(first.source.clone());
                return result;
            }
        } else {
            return result;
        };
        result.selected = Err(error.clone());
        result.issue = Some(error);
        result
    }
}

// A library-qualified KiCad name must never be filled by a bare FPL match.
fn reference(name: &str) -> Option<(&str, &str)> {
    match name.split_once(':') {
        Some((library, leaf)) if library.to_ascii_lowercase().ends_with(".fpl") => {
            Some((library, leaf))
        }
        Some(_) => None,
        None => Some(("", name)),
    }
}

type Index = BTreeMap<String, Vec<Record>>;

pub(in crate::desktop) fn resolve<'a>(
    board: &Board,
    roots: impl Iterator<Item = (&'static str, &'a Path)>,
    store: &Store,
) -> Result<BTreeMap<String, Assignment>, String> {
    let mut groups = BTreeMap::<&str, Vec<&Component>>::new();
    for part in &board.parts {
        groups.entry(&part.footprint).or_default().push(part);
    }
    let mut index: Index = groups
        .keys()
        .filter_map(|name| reference(name))
        .map(|(_, leaf)| (leaf.to_ascii_lowercase(), Vec::new()))
        .collect();
    let mut scan = files::Scan::default();
    if !index.is_empty() {
        for (origin, root) in roots {
            scan.directory(origin, root, &mut index);
        }
        let session = store.get()?;
        let mut loaded = BTreeMap::new();
        for item in &session.items {
            let Some(record) = item.record else { continue };
            let Some(entries) = index.get_mut(&item.name.to_ascii_lowercase()) else {
                continue;
            };
            if *loaded
                .entry((&item.root, &item.library))
                .or_insert_with(|| scan.loaded(&item.root, &item.library))
            {
                continue;
            }
            let model = match &item.asset {
                Asset::Footprint(f) => fpl_footprint(f.clone()).map(Arc::new),
                Asset::UnavailableFootprint(info) => Err(info.reason.clone()),
                _ => continue,
            };
            entries.push(Record {
                source: FplSource {
                    library: item.library.clone(),
                    record,
                    origin: "session".into(),
                },
                model,
            });
        }
    }
    let mut assignments = BTreeMap::new();
    for (name, parts) in groups {
        let fallback = store.board_footprint(name);
        let mut records = Vec::new();
        let problem = if let Some((library, leaf)) = reference(name) {
            for entry in &index[&leaf.to_ascii_lowercase()] {
                if library.is_empty() || entry.source.library.eq_ignore_ascii_case(library) {
                    let mut record = entry.clone();
                    record.model = checked(&parts, leaf, record.model);
                    records.push(record);
                }
            }
            scan.problem(library, records.first())
        } else {
            None
        };
        assignments.insert(
            name.to_owned(),
            Assignment::new(name, fallback, records, problem),
        );
    }
    Ok(assignments)
}

fn checked(parts: &[&Component], leaf: &str, model: Model) -> Model {
    let mut model = model?;
    if model.name != leaf {
        if !model.name.eq_ignore_ascii_case(leaf) {
            return Err("FPL footprint name differs from the requested package.".into());
        }
        leaf.clone_into(&mut Arc::make_mut(&mut model).name);
    }
    // Run the same pad and layer checks as Start before advertising a choice.
    // The full board handoff will additionally verify every net.
    let mut seen = BTreeSet::new();
    for part in parts {
        if seen.insert(&part.pads) {
            let sample = Board {
                parts: vec![(*part).clone()],
                nets: Vec::new(),
            };
            Layout::from_board(&sample, 100., 100., |_| Ok((*model).clone()))?;
        }
    }
    Ok(model)
}
