//! Apply the first changed parameter to the first live matching directive.
//! `FUN_01532880` selects the change. `FUN_016cd2c0` does not create missing cards.
use super::{
    ParameterChange, ParameterDirective, SimulationParameterSnapshot, prepare_parameter_update,
};
use crate::{
    netlist_editor::{ParameterDialogCommit, ParameterDirectiveWrite},
    netlist_viewer::NetlistDocument,
    spice_commands::{parse_number, transient},
};
use std::ops::Range;
use tiara_format_spice::{
    options,
    source::{self, Record},
};

struct Edit {
    bytes: Range<usize>,
    replacement: String,
}

impl Edit {
    const fn insert(at: usize, replacement: String) -> Self {
        Self {
            bytes: at..at,
            replacement,
        }
    }

    fn relocate(&self, position: usize) -> usize {
        if position <= self.bytes.start {
            position
        } else if position >= self.bytes.end {
            position - self.bytes.len() + self.replacement.len()
        } else {
            position.min(self.bytes.start + self.replacement.len())
        }
    }

    fn selection(&self, prior: &Range<usize>) -> Range<usize> {
        // An insertion immediately before a selected comment belongs to
        // the directive. Keep the comment selected without the new field.
        // A caret or a selection ending here stays before the insertion.
        let start = if self.bytes.is_empty() && prior.start == self.bytes.start && !prior.is_empty()
        {
            prior.start + self.replacement.len()
        } else {
            self.relocate(prior.start)
        };
        start..self.relocate(prior.end)
    }
}

const fn keyword(d: ParameterDirective) -> Option<&'static str> {
    use ParameterDirective as D;
    Some(match d {
        D::Tnom => "TNOM",
        D::Abstol => "ABSTOL",
        D::Vntol => "VNTOL",
        D::Reltol => "RELTOL",
        D::Pivrel => "PIVREL",
        D::Pivtol => "PIVTOL",
        D::Itl1 => "ITL1",
        D::Itl2 => "ITL2",
        D::Itl4 => "ITL4",
        D::Chgtol => "CHGTOL",
        D::Tran => return None,
        D::Gmin => "GMIN",
        D::Trtol => "TRTOL",
    })
}

// Do not treat subcircuit definitions, embedded control scripts, or model
// library sections as live top-level simulation commands.
fn first_card<'a, 's>(
    records: &'a [Record<'s>],
    name: &str,
) -> Result<Option<&'a Record<'s>>, String> {
    let mut groups = Vec::new();
    for card in records {
        let head = card.head.text;
        if groups.last() == Some(&".ENDC") && !head.eq_ignore_ascii_case(".ENDC") {
            continue;
        }
        if head.eq_ignore_ascii_case(".END") {
            break;
        }
        if groups.is_empty() && head.eq_ignore_ascii_case(name) {
            return Ok(Some(card));
        }
        if head.starts_with('.') {
            match head.to_ascii_uppercase().as_str() {
                ".SUBCKT" => groups.push(".ENDS"),
                ".CONTROL" => groups.push(".ENDC"),
                ".LIB" if card.fields.len() == 1 => groups.push(".ENDL"),
                ".IF" => groups.push(".ENDIF"),
                ".ENDS" | ".ENDC" | ".ENDL" | ".ENDIF"
                    if !groups.pop().is_some_and(|s| head.eq_ignore_ascii_case(s)) =>
                {
                    return Err(format!("Unmatched {head} before {name}."));
                }
                _ => {}
            }
        }
    }
    if let Some(end) = groups.last() {
        return Err(format!("Expected {end} before editing {name}."));
    }
    Ok(None)
}

fn number(value: f64) -> String {
    if value == 0. || (1e-3..1e6).contains(&value.abs()) {
        value.to_string()
    } else {
        format!("{value:e}")
    }
}

fn option_edit(card: &Record<'_>, key: &str, value: f64) -> Result<Option<Edit>, String> {
    let entries = options::parse(card).map_err(|why| format!(".OPTIONS {key}: {}", why.message))?;
    let Some(entry) = entries
        .iter()
        .find(|e| e.name.text.eq_ignore_ascii_case(key))
    else {
        return Ok(Some(Edit::insert(
            card.bytes().end,
            format!(" {key}={}", number(value)),
        )));
    };
    let token = entry
        .value
        .as_ref()
        .ok_or_else(|| format!(".OPTIONS {key} needs a numeric assignment."))?;
    let old = parse_number(token.text).map_err(|e| format!(".OPTIONS {key}: {e}"))?;
    Ok((old.to_bits() != value.to_bits()).then(|| Edit {
        bytes: token.bytes.clone(),
        replacement: number(value),
    }))
}

// In the Netlist Editor the authored card owns stop time, display start and
// startup. Preserve them even when they differ from the schematic's settings.
fn transient_edit(
    text: &str,
    card: &Record<'_>,
    max: f64,
    default_max: f64,
) -> Result<Option<Edit>, String> {
    let args: Vec<_> = card.fields.iter().map(|t| t.text).collect();
    let run = transient::decode(&args, parse_number)?;
    if max <= 0. {
        return Err("Transient maximum step must be positive.".into());
    }
    let reset = max.to_bits() == default_max.to_bits();
    if let Some(old) = run.step_ceiling {
        let mut bytes = card.fields[3].bytes.clone();
        if reset {
            // If this token occupied an entire continuation, remove its '+'
            // as well, retaining the line ending and any trailing comment.
            let prefix = &text[..bytes.start];
            let line = prefix.rsplit(['\r', '\n']).next().unwrap_or_default();
            if line.trim_ascii() == "+"
                && card
                    .fields
                    .get(4)
                    .is_none_or(|t| text[bytes.end..t.bytes.start].contains(['\r', '\n']))
            {
                bytes.start -= line.trim_ascii_start().len();
            }
            return Ok(Some(Edit {
                bytes,
                replacement: String::new(),
            }));
        }
        return Ok((max.to_bits() != old.to_bits()).then(|| Edit {
            bytes,
            replacement: number(max),
        }));
    }
    if reset {
        return Ok(None);
    }
    let n = card.fields.len() - usize::from(run.startup_requested);
    let at = card.fields[n - 1].bytes.end;
    let start = if n == 2 { " 0" } else { "" };
    Ok(Some(Edit::insert(at, format!("{start} {}", number(max)))))
}

fn rewrite(
    document: &mut NetlistDocument,
    change: ParameterChange,
    default_max: f64,
) -> Result<Option<ParameterDirectiveWrite>, String> {
    let key = keyword(change.directive);
    let name = if key.is_some() { ".OPTIONS" } else { ".TRAN" };
    if document.text.trim().is_empty() {
        return Ok(None);
    }
    let source = source::scan(&document.text).map_err(|e| e.message.to_string())?;
    let Some(card) = first_card(&source.records, name)? else {
        return Ok(None);
    };
    let edit = if let Some(option) = key {
        option_edit(card, option, change.value)?
    } else {
        transient_edit(&document.text, card, change.value, default_max)?
    };
    let Some(edit) = edit else {
        return Ok(None);
    };
    let selection = edit.selection(&document.selection);
    let mode = document.selection_mode;
    let mut text = document.text.clone();
    text.replace_range(edit.bytes, &edit.replacement);
    let updated = source::scan(&text).map_err(|e| e.message.to_string())?;
    let target = first_card(&updated.records, name)?.ok_or("The edited directive is missing.")?;
    if source.records.len() != updated.records.len() {
        return Err("The edit would change surrounding SPICE statements.".into());
    }
    let written = ParameterDirectiveWrite {
        directive: change.directive,
        text: text[target.bytes()].to_string(),
    };
    document.record_editor_text(text);
    document.set_selection(selection, mode);
    Ok(Some(written))
}

/// Accept the full parameter block and make at most one undoable source edit.
/// The returned snapshot becomes the next baseline. Cancellation returns None.
///
/// # Errors
/// A read-only editor, invalid values or ambiguous source cannot be committed.
/// The source and its undo history remain unchanged on failure.
pub fn commit_parameter_update(
    document: &mut NetlistDocument,
    previous: &SimulationParameterSnapshot,
    defaults: &SimulationParameterSnapshot,
    accepted: Option<SimulationParameterSnapshot>,
) -> Result<Option<ParameterDialogCommit>, String> {
    let Some(update) = prepare_parameter_update(previous, defaults, accepted) else {
        return Ok(None);
    };
    if document.read_only {
        return Err("This netlist is read-only.".into());
    }
    if update.snapshot.values.iter().any(|x| !x.is_finite()) {
        return Err("Analysis parameters must be finite.".into());
    }
    let first_changed_directive = match update.first_changed {
        None => None,
        Some(change) => rewrite(document, change, defaults.values[22])?,
    };
    Ok(Some(ParameterDialogCommit {
        snapshot: update.snapshot,
        first_changed_directive,
    }))
}
