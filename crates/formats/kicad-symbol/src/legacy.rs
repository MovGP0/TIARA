//! Stream Eeschema 2.x DEF blocks into modern, editable `KiCad` definitions.
//!
//! Retain only the current symbol, the duplicate-name index and a shared
//! expansion budget. Never look up a library, footprint or datasheet path.
use crate::{apply_definition, codec, dcm::Documentation, empty_symbol, finish};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Read};
use tiara_format_ports::Import;
use tiara_kicad_sexpr::{MAX_BYTES, MAX_CHILD_BYTES, parse};
use tiara_parts::Component;

mod drawing;
mod fields;
#[cfg(test)]
mod tests;

use fields::{Field, mm, quote, words};

const VERSION: u32 = 20_241_209;
const MAX_LINE: usize = 64 * 1024;
type Result<T> = std::result::Result<T, String>;
type Emit<'a> = dyn FnMut(Component, &str, u32) -> Result<()> + 'a;

/// Collect a legacy library from bytes. Prefer [`visit`] for large libraries.
#[derive(Default)]
pub struct LegacySymbols<'a> {
    docs: Option<&'a Documentation>,
}

impl<'a> LegacySymbols<'a> {
    #[must_use]
    pub const fn new(docs: &'a Documentation) -> Self {
        Self { docs: Some(docs) }
    }
}

impl Import<Vec<Component>> for LegacySymbols<'_> {
    type Error = std::io::Error;

    fn import(&self, bytes: &[u8]) -> std::io::Result<Vec<Component>> {
        let empty = Documentation::default();
        let mut parts = Vec::new();
        visit(bytes, self.docs.unwrap_or(&empty), &mut |part, _, _| {
            parts.push(part);
            Ok(())
        })
        .map_err(tiara_kicad_sexpr::invalid)?;
        Ok(parts)
    }
}

struct Symbol {
    name: String,
    prefix: String,
    units: u16,
    locked: bool,
    hide_value: bool,
    settings: String,
    fields: BTreeMap<u16, Field>,
    aliases: Vec<String>,
    filters: Vec<String>,
    drawings: BTreeMap<(u16, u16), String>,
    remaining: usize,
}

fn hide(token: &str) -> Result<&'static str> {
    match token {
        "Y" => Ok(""),
        "N" => Ok(" (hide yes)"),
        _ => Err("expected Y or N for pin label visibility".into()),
    }
}

fn name_ok(name: &str) -> Result<()> {
    if name.is_empty() || name.len() > 1024 || name.contains(':') || name.contains(char::is_control)
    {
        return Err(format!("invalid KiCad symbol name {name:?}"));
    }
    Ok(())
}

// Some legacy DEF names use the historical filename escapes. Decode once,
// then quote again for the destination grammar. Reject library separators.
fn unescape(raw: &str) -> String {
    let mut name = raw.to_owned();
    for (token, value) in [
        ("dblquote", "\""),
        ("quote", "'"),
        ("lt", "<"),
        ("gt", ">"),
        ("backslash", "\\"),
        ("slash", "/"),
        ("bar", "|"),
        ("comma", ","),
        ("colon", ":"),
        ("space", " "),
        ("dollar", "$"),
        ("tab", "\t"),
        ("return", "\n"),
        ("brace", "{"),
    ] {
        let needle = format!("{{{token}}}");
        if name.contains(&needle) {
            name = name.replace(&needle, value);
        }
    }
    name
}

impl Symbol {
    fn new(line: &str, minor: u8) -> Result<Self> {
        let tokens: Vec<_> = line.split_ascii_whitespace().collect();
        let [
            "DEF",
            raw,
            prefix,
            _,
            offset,
            numbers,
            names,
            count,
            lock,
            kind @ ..,
        ] = &tokens[..]
        else {
            return Err("invalid DEF record".into());
        };
        let name = unescape(raw.strip_prefix('~').unwrap_or(raw));
        name_ok(&name)?;
        let units = count
            .parse::<u16>()
            .ok()
            .filter(|n| (1..=1024).contains(n))
            .ok_or("invalid unit count")?;
        let locked = match *lock {
            "L" => true,
            "F" | "0" => false,
            _ if minor <= 2 && lock.parse::<u16>().is_ok() => false,
            _ => return Err("invalid DEF unit lock".into()),
        };
        let flags = match kind {
            ["P"] => "(power) (in_bom yes) (on_board yes)",
            [] | ["N"] => "(in_bom yes) (on_board yes)",
            _ => return Err("invalid DEF power flag".into()),
        };
        let mut settings = format!(
            " {flags} (pin_names (offset {}){})",
            mm(offset)?,
            hide(names)?
        );
        if !hide(numbers)?.is_empty() {
            settings.push_str(" (pin_numbers (hide yes))");
        }
        Ok(Self {
            name,
            prefix: (*prefix).into(),
            units,
            locked,
            hide_value: raw.starts_with('~'),
            settings,
            fields: BTreeMap::new(),
            aliases: vec![],
            filters: vec![],
            drawings: BTreeMap::new(),
            remaining: MAX_CHILD_BYTES,
        })
    }

    fn header(&mut self, line: &str) -> Result<()> {
        let mut tokens = line.split_ascii_whitespace();
        match tokens.next() {
            Some("ALIAS") => {
                if tokens.clone().next().is_none() {
                    return Err("empty ALIAS record".into());
                }
                for name in tokens {
                    name_ok(name)?;
                    if self.aliases.len() >= 4096 {
                        return Err("too many aliases".into());
                    }
                    self.aliases.push(name.into());
                }
            }
            Some("Ti") => (), // Obsolete modification timestamp.
            Some(key) if key.starts_with('F') => self.field(line)?,
            _ => return Err("expected field, alias, $FPLIST or DRAW".into()),
        }
        Ok(())
    }

    fn definition(&self, name: &str, docs: &Documentation, derived: bool) -> Result<String> {
        let mut output = format!("(symbol {}", quote(name));
        if derived {
            output.push_str(" (extends ");
            output.push_str(&quote(&self.name));
            output.push(')');
        } else {
            output.push_str(&self.settings);
        }
        self.properties(&mut output, name, docs, derived)?;
        if !derived {
            for (&(unit, style), body) in &self.drawings {
                output.push_str(" (symbol ");
                output.push_str(&quote(&format!("{name}_{unit}_{style}")));
                output.push_str(body);
                output.push(')');
            }
        }
        output.push(')');
        if output.len() > MAX_CHILD_BYTES {
            return Err("converted symbol exceeds 8 MiB".into());
        }
        Ok(output)
    }

    fn send(
        mut self,
        state: &mut Library,
        docs: &Documentation,
        emit: &mut Emit<'_>,
    ) -> Result<()> {
        // Keep declared unit count even for a unit with only shared graphics.
        for unit in 1..=self.units {
            if !self.drawings.contains_key(&(unit, 0)) {
                self.drawings.entry((unit, 1)).or_default();
            }
        }
        let base = self.definition(&self.name, docs, false)?;
        let tree = parse(base.as_bytes(), "symbol").map_err(|e| e.to_string())?;
        let parent = codec::definition(&tree).map_err(|e| e.to_string())?;
        for name in std::iter::once(&self.name).chain(&self.aliases) {
            if state.seen.len() >= 250_000 || !state.seen.insert(name.clone()) {
                return Err(format!(
                    "duplicate symbol or symbol count limit exceeded: {name}"
                ));
            }
            let mut part = empty_symbol(name);
            apply_definition(&mut part, &parent, &mut state.budget).map_err(|e| e.to_string())?;
            let alias;
            let source = if name == &self.name {
                &base
            } else {
                alias = self.definition(name, docs, true)?;
                let raw = parse(alias.as_bytes(), "symbol").map_err(|e| e.to_string())?;
                let child = codec::definition(&raw).map_err(|e| e.to_string())?;
                apply_definition(&mut part, &child, &mut state.budget)
                    .map_err(|e| e.to_string())?;
                &alias
            };
            let component = finish(part, &mut state.budget).map_err(|e| e.to_string())?;
            emit(component, source, VERSION)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Library,
    Header,
    Definition,
    Filters,
    Draw,
    Drawn,
    End,
}

struct Library {
    minor: u8,
    seen: BTreeSet<String>,
    budget: usize,
    section: Section,
    symbol: Option<Symbol>,
}

impl Library {
    fn line(&mut self, line: &str) -> Result<Option<Symbol>> {
        if line == "#End Library" && self.section == Section::Library {
            self.section = Section::End;
        }
        if line.is_empty() || line.starts_with('#') {
            return Ok(None);
        }
        if let Some(symbol) = &mut self.symbol {
            symbol.remaining = symbol
                .remaining
                .checked_sub(line.len() + 32)
                .ok_or("oversized DEF block")?;
        }
        match (self.section, line) {
            (Section::Library, "$HEADER") if self.seen.is_empty() => self.section = Section::Header,
            (Section::Header, "$ENDHEADER") => self.section = Section::Library,
            (Section::Header, _) if line.starts_with("TimeStamp ") => (),
            (Section::Library, _) => {
                self.symbol = Some(Symbol::new(line, self.minor)?);
                self.section = Section::Definition;
            }
            (Section::Definition, "$FPLIST") => self.section = Section::Filters,
            (Section::Filters, "$ENDFPLIST") => self.section = Section::Definition,
            (Section::Definition, "DRAW") => self.section = Section::Draw,
            (Section::Draw, "ENDDRAW") => self.section = Section::Drawn,
            (Section::Drawn, "ENDDEF") => {
                self.section = Section::Library;
                return Ok(self.symbol.take());
            }
            _ => {
                let symbol = self.symbol.as_mut().ok_or("unexpected library data")?;
                match self.section {
                    Section::Definition => symbol.header(line)?,
                    Section::Filters
                        if !line.starts_with('$')
                            && !line.contains(char::is_whitespace)
                            && symbol.filters.len() < 4096 =>
                    {
                        symbol.filters.push(line.into());
                    }
                    Section::Draw => symbol.draw(line)?,
                    _ => return Err("unexpected or incomplete symbol section".into()),
                }
            }
        }
        Ok(None)
    }
}

fn header(line: &str) -> Result<u8> {
    let mut tokens = line.trim_start_matches('\u{feff}').split_ascii_whitespace();
    if !matches!(tokens.next(), Some("EESchema-LIBRARY" | "EESchema-LIB"))
        || tokens.next() != Some("Version")
    {
        return Err(
            "Expected a KiCad EESchema-LIBRARY header, SPICE .lib files are not symbol libraries"
                .into(),
        );
    }
    tokens
        .next()
        .and_then(|v| v.strip_prefix("2."))
        .and_then(|n| n.parse::<u8>().ok())
        .filter(|n| *n <= 4)
        .ok_or_else(|| "Unsupported KiCad EESchema library version (expected 2.0–2.4)".into())
}

/// Convert one legacy `KiCad` library in file order, emitting bases before aliases.
///
/// # Errors
/// Invalid data, unsupported features and callback failures stop the import.
/// Callers should discard previously emitted entries if an error is returned.
pub fn visit<R: BufRead>(mut reader: R, docs: &Documentation, emit: &mut Emit<'_>) -> Result<()> {
    let mut library = Library {
        minor: 0,
        seen: BTreeSet::new(),
        budget: crate::EXPANSION_LIMIT,
        section: Section::Library,
        symbol: None,
    };
    let mut remaining = MAX_BYTES;
    let mut buf = Vec::new();
    for at in 1.. {
        buf.clear();
        let n = reader
            .by_ref()
            .take(MAX_LINE as u64 + 1)
            .read_until(b'\n', &mut buf)
            .map_err(|e| e.to_string())?;
        if n > MAX_LINE || buf.contains(&0) {
            return Err(format!("KiCad .lib line {at}: oversized line or NUL"));
        }
        remaining = remaining
            .checked_sub(n)
            .ok_or("KiCad .lib exceeds 64 MiB")?;
        let line = std::str::from_utf8(&buf)
            .map_err(|_| format!("KiCad .lib line {at}: expected UTF-8"))?
            .trim_ascii();
        if at == 1 {
            library.minor = header(line)?;
        } else if n == 0 {
            break;
        } else if let Some(symbol) = library
            .line(line)
            .map_err(|e| format!("KiCad .lib line {at}: {e}"))?
        {
            symbol
                .send(&mut library, docs, emit)
                .map_err(|e| format!("KiCad .lib line {at}: {e}"))?;
        }
    }
    if !matches!(library.section, Section::Library | Section::End) {
        return Err("KiCad .lib ended before its section terminator or ENDDEF".into());
    }
    if library.seen.is_empty() {
        return Err("No symbols in KiCad .lib".into());
    }
    Ok(())
}
