//! Only nominal component values reach the student's diagram. A separate
//! short-lived copy carries the assigned faults for DC measurement.
use super::{
    BTreeMap, Command, Document, Editor, Kind, Prepared, Run, STALE, Sheet, Snapshot, Workspace,
};
use serde::Deserialize;
use std::{fmt::Write, sync::Arc, time::Instant};
use tiara_circuit::schematic_document::{Point, WireKind, exam::Fault};
use tiara_core::{
    lesson::{
        Task,
        session::{Action, class::Display},
    },
    spice_netlist::{self, MeterBinding},
};
use tiara_simulation::{
    dc_solver,
    instrument::{CircuitId, NodalPoint, dc_nodal_currents},
};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Wiring {
    AddMeter {
        kind: Meter,
        at: Point,
    },
    AddWire {
        from: Point,
        to: Point,
    },
    Remove {
        id: u32,
    },
    #[serde(rename = "restoreWiring")]
    Restore,
}

#[derive(Deserialize)]
pub enum Meter {
    Voltmeter,
    Ammeter,
}

impl Command {
    pub(crate) const fn is_repair(&self) -> bool {
        matches!(
            self,
            Self::Wiring(_) | Self::Student(Action::Faults { .. } | Action::Replace { .. })
        )
    }
}

struct Version {
    faults: Vec<Fault>,
    readings: String,
}

struct Bench {
    original: Arc<Document>,
    versions: BTreeMap<u32, Version>,
}

pub(super) struct Circuit {
    sheet: Arc<Snapshot>,
    bench: Option<Bench>,
}

fn project(document: Document) -> Editor {
    let mut editor = Editor {
        sheet: Sheet::holding(document),
        ..Editor::default()
    };
    editor.refresh_symbol_projection();
    editor
}

impl Circuit {
    pub(super) fn new(document: &Document, task: &Task) -> Result<Self, String> {
        let Kind::Troubleshooting {
            faults_enabled,
            locked,
            ..
        } = task.kind
        else {
            return Ok(Self {
                sheet: Arc::new(project(document.exam_preview(task.version)?).snapshot()),
                bench: None,
            });
        };
        let original = Arc::new(document.exam_preview(0)?);
        let editor = project((*original).clone());
        let netlist = editor.netlist();
        let preflight = |doc: &Document| {
            readings(doc, &netlist)
                .map_err(|why| format!("{} requires a solvable DC circuit. {why}", task.name))
        };
        let nominal = if !faults_enabled || !locked {
            Some(preflight(&original)?)
        } else {
            None
        };
        let mut versions = BTreeMap::new();
        for number in task.eligible_versions(document)? {
            let faults = document.exam().version(number).ok_or(STALE)?.faults.clone();
            let faulted = preflight(&document.exam_preview(number)?)?;
            let readings = if faults_enabled {
                faulted
            } else {
                nominal.clone().ok_or(STALE)?
            };
            versions.insert(number, Version { faults, readings });
        }
        Ok(Self {
            sheet: Arc::new(editor.snapshot()),
            bench: Some(Bench { original, versions }),
        })
    }
}

pub(super) struct Completed {
    wiring: Arc<Document>,
    sheet: Arc<Snapshot>,
    measurements: String,
}

// The owner and revision are checked again on return from the solver.
pub struct Job {
    key: (usize, usize),
    document_id: String,
    wiring: Arc<Document>,
    faults: Vec<Fault>,
    change: Command,
}

pub struct Repair {
    key: (usize, usize),
    action: Option<Action>,
    circuit: Completed,
}

impl Run {
    pub(super) fn projection(&self, index: usize) -> (Arc<Snapshot>, Option<String>) {
        if let Some(edit) = self.edits.get(&(self.group.active_index(), index)) {
            return (Arc::clone(&edit.sheet), Some(edit.measurements.clone()));
        }
        let circuit = &self.circuits[index];
        let readings = circuit
            .bench
            .as_ref()
            .and_then(|b| b.versions.get(&self.group.task_version(index)?))
            .map(|v| v.readings.clone());
        (Arc::clone(&circuit.sheet), readings)
    }

    fn job(&self, change: Command) -> Result<Job, String> {
        let Display::Student { view, .. } = self.group.display(Instant::now()) else {
            return Err(STALE.into());
        };
        let key = (self.group.active_index(), view.current);
        let template = &self.circuits[view.current];
        let bench = template
            .bench
            .as_ref()
            .ok_or("Select a troubleshooting task.")?;
        let state = match &change {
            Command::Student(action) => self.group.preview_repair(action)?,
            Command::Wiring(_) => view
                .troubleshooting
                .filter(|s| s.editing)
                .ok_or("Circuit editing is disabled for this task.")?,
            _ => return Err(STALE.into()),
        };
        let version = self.group.task_version(view.current).ok_or(STALE)?;
        let assigned = bench.versions.get(&version).ok_or(STALE)?;
        let faults = assigned
            .faults
            .iter()
            .filter(|f| state.enabled && !state.replacements.contains(&f.id))
            .cloned()
            .collect();
        let wiring = if !matches!(change, Command::Wiring(Wiring::Restore))
            && let Some(edit) = self.edits.get(&key)
        {
            &edit.wiring
        } else {
            &bench.original
        };
        Ok(Job {
            key,
            wiring: Arc::clone(wiring),
            document_id: template.sheet.document_id.clone(),
            faults,
            change,
        })
    }

    pub(super) fn accept_repair(&mut self, change: Repair) -> Result<(), String> {
        let Display::Student { view, .. } = self.group.display(Instant::now()) else {
            return Err(STALE.into());
        };
        if change.key != (self.group.active_index(), view.current) {
            return Err(STALE.into());
        }
        if let Some(action) = change.action {
            self.group.student(action, Instant::now())?;
        }
        self.edits.insert(change.key, change.circuit);
        Ok(())
    }
}

impl Workspace {
    pub(crate) fn lesson_repair(
        &self,
        owner: &str,
        token: Option<&str>,
        action: Command,
    ) -> Result<Job, String> {
        self.check_lesson_owner(owner)?;
        let room = self.active().lesson.as_ref().ok_or(STALE)?;
        room.authorize(token, &action)?;
        room.run.as_ref().ok_or(STALE)?.job(action)
    }
}

impl Job {
    pub(crate) fn solve(self) -> Result<Prepared, String> {
        let mut editor = Editor {
            sheet: Sheet::holding(Arc::unwrap_or_clone(self.wiring)),
            ..Editor::default()
        };
        let action = match self.change {
            Command::Student(action) => Some(action),
            Command::Wiring(edit) => {
                edit.apply(&mut editor)?;
                None
            }
            _ => return Err(STALE.into()),
        };
        let wiring = Arc::new(editor.sheet.document().clone());
        editor.sheet = Sheet::holding((*wiring).clone());
        editor.refresh_symbol_projection();
        let mut snapshot = editor.snapshot();
        snapshot.document_id = self.document_id;
        let netlist = editor.netlist();
        for fault in self.faults {
            let id = Editor::find_id(&editor.sheet, fault.id)?;
            editor.sheet.set_value(id, fault.value);
        }
        // An open wire is an ordinary intermediate state. Never return stale
        // samples or a diagnostic containing a hidden component value.
        let measurements = readings(editor.sheet.document(), &netlist).unwrap_or_else(|_| {
            "DC measurements unavailable. Check the wiring and meter connections.".to_owned()
        });
        let circuit = Completed {
            wiring,
            sheet: Arc::new(snapshot),
            measurements,
        };
        Ok(Prepared::Repaired(Box::new(Repair {
            key: self.key,
            action,
            circuit,
        })))
    }
}

impl Wiring {
    fn apply(self, editor: &mut Editor) -> Result<(), String> {
        let sheet = &mut editor.sheet;
        match self {
            Self::AddMeter { kind, at } => {
                let name = match kind {
                    Meter::Voltmeter => "Voltmeter",
                    Meter::Ammeter => "Ammeter",
                };
                Editor::place_fallback(sheet, &mut editor.symbols, false, name, at)?;
            }
            Self::AddWire { from, to } => {
                if from == to {
                    return Err("Choose two distinct wire endpoints.".into());
                }
                // Replay recorded lessons with their original row-first bends.
                for (a, b) in tiara_circuit::wire_routing::route(from, to, true) {
                    sheet.draw_wire(a, b, WireKind::Wire);
                }
            }
            Self::Remove { id } => {
                let target = Editor::find_id(sheet, id)?;
                let doc = sheet.document();
                if !doc
                    .wires()
                    .iter()
                    .any(|w| w.id == target && w.kind == WireKind::Wire)
                    && !doc.parts().iter().any(|p| {
                        p.id == target
                            && !p.hidden
                            && !p.locked
                            && matches!(p.kind.as_str(), "Voltmeter" | "Ammeter")
                    })
                {
                    return Err("Select a wire or an unlocked meter.".into());
                }
                sheet.select(target, false);
                sheet.delete_selection();
            }
            Self::Restore => {}
        }
        sheet.clear_selection();
        Ok(())
    }
}

fn readings(document: &Document, nominal: &str) -> Result<String, String> {
    let deck = spice_netlist::of(document, "Training circuit");
    if !deck.wanting.is_empty() {
        return Err(deck.wanting.join("\n"));
    }
    let table = dc_solver::operating_point(&deck).map_err(|why| why.to_string())?;
    let currents = dc_nodal_currents(&deck, &table, false)?;
    let point = NodalPoint::new(CircuitId(0), &table.columns, &table.rows, &currents)?;
    let mut text = String::new();
    for part in document
        .parts()
        .iter()
        .filter(|p| !p.hidden && matches!(p.kind.as_str(), "Voltmeter" | "Ammeter"))
    {
        let reading = match spice_netlist::meter_at(document, part.id) {
            Some(Ok(MeterBinding::Voltage(v))) => point
                .voltage(&v.node, &v.reference)
                .ok()
                .map(|(v, _)| (v, "V")),
            Some(Ok(MeterBinding::Current { branch, .. })) => {
                point.current(&branch).ok().map(|(i, _)| (i, "A"))
            }
            _ => None,
        };
        if let Some((value, unit)) = reading {
            let _ = writeln!(text, "{}  {value:.6} {unit}", part.label);
        } else {
            let _ = writeln!(text, "{}  Check connections", part.label);
        }
    }
    text.push_str("DC operating point\n");
    for (column, value) in table.columns.iter().zip(&table.rows[0]) {
        let _ = writeln!(text, "{column:<16} {value:.6}");
    }
    let _ = write!(text, "\nNominal connections\n{nominal}");
    Ok(text)
}
