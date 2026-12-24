//! Select declarations for temporary simulator decks without interpreting
//! model parameters or parsing unrelated vendor subcircuits.

use crate::{body::Call, codec};
use std::collections::{BTreeMap, BTreeSet};
use std::io;

struct Declaration {
    name: String,
    cards: Vec<String>,
}

#[derive(Default)]
struct Library {
    declarations: Vec<Declaration>,
    names: BTreeMap<String, Vec<usize>>,
}

impl Library {
    // Index boundaries only. Even the formal parameters of an unreferenced
    // subcircuit may use a dialect the simulator cannot parse.
    fn index(&mut self, source: &str) -> io::Result<bool> {
        let mut depth = 0_usize;
        let mut standalone = true;
        let mut ended = false;
        codec::visit(source.trim_start_matches('\u{feff}'), |card| {
            let mut fields = card.text.split_whitespace();
            let keyword = fields.next().unwrap_or_default();
            let opens = keyword.eq_ignore_ascii_case(".subckt");
            let closes = keyword.eq_ignore_ascii_case(".ends");
            if ended {
                standalone = false;
            } else if depth > 0 {
                if let Some(declaration) = self.declarations.last_mut() {
                    declaration.cards.push(card.text);
                }
                if opens {
                    depth += 1;
                } else if closes {
                    depth -= 1;
                }
            } else if opens || keyword.eq_ignore_ascii_case(".model") {
                let name = fields.next().unwrap_or_default().to_ascii_uppercase();
                self.names
                    .entry(name.clone())
                    .or_default()
                    .push(self.declarations.len());
                self.declarations.push(Declaration {
                    name,
                    cards: vec![card.text],
                });
                depth = usize::from(opens);
            } else if card.text.eq_ignore_ascii_case(".end") {
                ended = true;
            } else {
                // Global parameters, sections and relative includes can change
                // the meaning of every declaration. Leave such files intact.
                standalone = false;
            }
            Ok(())
        })?;
        Ok(standalone && depth == 0)
    }

    fn dependencies(&self, declaration: &Declaration) -> io::Result<Option<Vec<String>>> {
        let mut needed = Vec::new();
        let mut local = BTreeSet::new();
        for card in declaration.cards.iter().skip(1) {
            let mut fields = card.split_whitespace();
            match fields
                .next()
                .unwrap_or_default()
                .to_ascii_uppercase()
                .as_str()
            {
                ".MODEL" => {
                    if let Some(name) = fields.next() {
                        local.insert(name.to_ascii_uppercase());
                    }
                }
                ".SUBCKT" | ".INCLUDE" | ".INC" | ".LIB" => return Ok(None),
                _ => {}
            }
        }
        for card in &declaration.cards {
            let fields: Vec<_> = card.split_whitespace().collect();
            let instance = fields[0];
            let failure = |why: &str| {
                io::Error::other(format!(
                    "SPICE declaration {} ({instance}): {why}",
                    declaration.name
                ))
            };
            let terminal = |index: usize| {
                fields
                    .get(index)
                    .copied()
                    .ok_or_else(|| failure("missing model name"))
            };
            let model = match instance.as_bytes()[0].to_ascii_uppercase() {
                b'X' => Call::parse(card).map_err(failure)?.model,
                b'D' => terminal(3)?,
                b'J' | b'Z' | b'W' => terminal(4)?,
                b'M' | b'S' | b'O' => terminal(5)?,
                b'Q' | b'R' | b'C' | b'L' => {
                    // Optional substrate on Q, optional models on passives.
                    let start = if instance.starts_with(['Q', 'q']) {
                        4
                    } else {
                        3
                    };
                    for field in fields.iter().skip(start).take(2) {
                        let key = field.to_ascii_uppercase();
                        if self.names.contains_key(&key) && !local.contains(&key) {
                            needed.push(key);
                        }
                    }
                    continue;
                }
                b'.' if instance.eq_ignore_ascii_case(".model") => {
                    let Some(kind) = fields.get(2) else { continue };
                    if !kind
                        .get(..4)
                        .is_some_and(|s| s.eq_ignore_ascii_case("ako:"))
                    {
                        continue;
                    }
                    if kind.len() == 4 {
                        terminal(3)?
                    } else {
                        &kind[4..]
                    }
                }
                b'.' if instance.eq_ignore_ascii_case(".ends") => {
                    if fields
                        .get(1)
                        .is_some_and(|s| !s.eq_ignore_ascii_case(&declaration.name))
                    {
                        return Err(failure("mismatched .ENDS"));
                    }
                    continue;
                }
                b'.' | b'V' | b'I' | b'E' | b'F' | b'G' | b'H' | b'B' | b'K' | b'T' => continue,
                // Unknown devices may refer to other declarations.
                _ => return Ok(None),
            };
            let key = model.to_ascii_uppercase();
            if !local.contains(&key) {
                needed.push(key);
            }
        }
        Ok(Some(needed))
    }

    fn require(
        &self,
        name: &str,
        active: &mut BTreeSet<usize>,
        used: &mut BTreeSet<usize>,
    ) -> io::Result<bool> {
        let Some(matches) = self.names.get(name) else {
            return Err(io::Error::other(format!(
                "Missing required SPICE declaration {name}."
            )));
        };
        let &[id] = matches.as_slice() else {
            return Err(io::Error::other(format!(
                "Ambiguous required SPICE declaration {name}."
            )));
        };
        if used.contains(&id) {
            return Ok(true);
        }
        if active.len() >= 128 || !active.insert(id) {
            return Err(io::Error::other(format!(
                "Recursive or too deeply nested SPICE declaration {name}."
            )));
        }
        let Some(dependencies) = self.dependencies(&self.declarations[id])? else {
            return Ok(false);
        };
        for dependency in dependencies {
            if !self.require(&dependency, active, used)? {
                return Ok(false);
            }
        }
        active.remove(&id);
        used.insert(id);
        Ok(true)
    }
}

/// Return required logical cards once in library order. None means the
/// simulator must process the original includes in their own context.
///
/// # Errors
/// Refuse encrypted input and invalid, missing, ambiguous or cyclic dependencies.
pub fn select<'a>(
    sources: impl IntoIterator<Item = &'a str>,
    roots: impl IntoIterator<Item = &'a str>,
) -> io::Result<Option<Vec<String>>> {
    let mut library = Library::default();
    for source in sources {
        if source.len() > crate::MAX_BYTES || !library.index(source)? {
            return Ok(None);
        }
    }
    let mut used = BTreeSet::new();
    for root in roots {
        if !library.require(&root.to_ascii_uppercase(), &mut BTreeSet::new(), &mut used)? {
            return Ok(None);
        }
    }
    Ok(Some(
        library
            .declarations
            .into_iter()
            .enumerate()
            .filter(|(id, _)| used.contains(id))
            .flat_map(|(_, declaration)| declaration.cards)
            .collect(),
    ))
}
