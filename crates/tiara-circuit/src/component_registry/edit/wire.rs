//! Keep the original text of each line. Changed records retain untouched
//! columns, unknown data, group annotations and their original line ending.

use super::{Document, Item, Row};
use tiara_format_tcr as tcr;

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_LINES: usize = 100_000;
const MAX_LINE_BYTES: usize = 8192;

#[derive(Clone, Debug)]
pub(super) struct Line {
    raw: String,
    ending: &'static str,
    pub row: Option<Row>,
}

impl Document {
    /// Open an ASCII or Latin-1 registry. Empty input creates a new registry.
    ///
    /// # Errors
    /// Reports invalid text, unsupported group records or oversized input.
    pub fn open(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES {
            return Err("The component registry exceeds 4 MiB.".into());
        }
        if (!bytes.is_ascii() && std::str::from_utf8(bytes).is_ok())
            || bytes
                .iter()
                .any(|b| matches!(b, 0..=8 | 11..=12 | 14..=31 | 127..=159))
        {
            return Err("Choose an ASCII or Latin-1 component registry.".into());
        }
        let mut lines = Vec::new();
        let mut next_id = 1;
        for line in bytes.split_inclusive(|&b| b == b'\n') {
            let (body, ending) = line.strip_suffix(b"\r\n").map_or_else(
                || {
                    line.strip_suffix(b"\n")
                        .map_or((line, ""), |raw| (raw, "\n"))
                },
                |raw| (raw, "\r\n"),
            );
            if body.contains(&b'\r')
                || line.strip_suffix(b"\n").unwrap_or(line).len() > MAX_LINE_BYTES
                || lines.len() == MAX_LINES
            {
                return Err(
                    "The registry needs LF or CRLF endings, up to 100000 lines of 8192 bytes each."
                        .into(),
                );
            }
            let raw: String = body.iter().copied().map(char::from).collect();
            let row = parse(&raw)?.map(|item| {
                let id = next_id;
                next_id += 1;
                Row { id, item }
            });
            lines.push(Line { raw, ending, row });
        }
        let ending = lines.first().map_or(
            "\r\n",
            |line| if line.ending == "\n" { "\n" } else { "\r\n" },
        );
        Ok(Self {
            lines,
            next_id,
            ending,
            terminated: bytes.is_empty() || bytes.ends_with(b"\n"),
        })
    }

    /// Encode the working copy without touching any registry on disk.
    ///
    /// # Errors
    /// Rejects records that cannot be represented by the component bar reader.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        if self.lines.len() > MAX_LINES {
            return Err("The registry exceeds 100000 lines.".into());
        }
        let mut bytes = Vec::new();
        for (index, line) in self.lines.iter().enumerate() {
            let start = bytes.len();
            for c in line.raw.chars() {
                bytes.push(u8::try_from(c).map_err(|_| "TCR requires Latin-1 text.")?);
            }
            if self.terminated || index + 1 < self.lines.len() {
                let ending = if line.ending.is_empty() {
                    self.ending
                } else {
                    line.ending
                };
                bytes.extend_from_slice(ending.as_bytes());
            }
            if bytes[start..]
                .strip_suffix(b"\n")
                .unwrap_or_else(|| &bytes[start..])
                .len()
                > MAX_LINE_BYTES
            {
                return Err("A registry line exceeds 8192 bytes.".into());
            }
            if bytes.len() > MAX_BYTES {
                return Err("The component registry exceeds 4 MiB.".into());
            }
        }
        if !bytes.is_ascii() && std::str::from_utf8(&bytes).is_ok() {
            return Err(
                "This Latin-1 text would be indistinguishable from UTF-8. Choose a different name."
                    .into(),
            );
        }
        Ok(bytes)
    }
}

fn parse(line: &str) -> Result<Option<Item>, String> {
    match tcr::Row::installed(line) {
        tcr::Row::Header(header) if matches!(header.marker, '!' | '$') => Ok(Some(Item::Group {
            name: header.id,
            visible: header.marker == '!',
            icon: header.icon.unwrap_or_default(),
        })),
        tcr::Row::Button(button) => Ok(Some(Item::Component {
            name: button.id,
            code: button.code,
            handler: button.handler,
            source: button.source,
            icon: button.icon,
            path: button.path.unwrap_or_default(),
        })),
        tcr::Row::Include(name) => Ok(Some(Item::Include { name })),
        tcr::Row::Other(_) if !line.trim_start().starts_with(['[', '%']) => Ok(None),
        _ => Err("Unsupported registry group marker or malformed include.".into()),
    }
}

impl Line {
    pub(super) const fn group(&self) -> bool {
        matches!(
            self.row,
            Some(Row {
                item: Item::Group { .. },
                ..
            })
        )
    }

    pub(super) const fn boundary(&self) -> bool {
        matches!(
            self.row,
            Some(Row {
                item: Item::Group { .. } | Item::Include { .. },
                ..
            })
        )
    }

    pub(super) fn write(
        id: usize,
        item: Item,
        template: Option<&Self>,
        ending: &'static str,
    ) -> Result<Self, String> {
        let old = template.map_or("", |line| line.raw.as_str());
        let raw = match &item {
            Item::Group {
                name,
                visible,
                icon,
            } => header(old, name, *visible, icon),
            Item::Component {
                name,
                code,
                handler,
                source,
                icon,
                path,
            } => {
                let values: [&str; 6] = [
                    name,
                    &code.to_string(),
                    handler,
                    source,
                    &icon.to_string(),
                    path,
                ];
                button(old, &values)
            }
            Item::Include { .. } => return Err(super::LOCKED.into()),
        };
        if parse(&raw)?.as_ref() != Some(&item) {
            return Err(
                "This edit cannot be represented without changing other registry fields.".into(),
            );
        }
        Ok(Self {
            raw,
            ending: template.map_or(ending, |line| line.ending),
            row: Some(Row { id, item }),
        })
    }
}

fn header(old: &str, name: &str, visible: bool, icon: &str) -> String {
    let marker = if visible { '!' } else { '$' };
    let (indent, tail) = old
        .split_once('[')
        .and_then(|(indent, rest)| rest.split_once(']').map(|(_, tail)| (indent, tail)))
        .unwrap_or_default();
    let mut raw = format!("{indent}[{marker}{name}]");
    if let Some((before, rest)) = tail.split_once('{')
        && let Some((_, after)) = rest.split_once('}')
    {
        raw.push_str(before);
        raw.push('{');
        raw.push_str(icon);
        raw.push('}');
        raw.push_str(after);
    } else {
        if !icon.is_empty() {
            raw.push_str(":{");
            raw.push_str(icon);
            raw.push('}');
        }
        raw.push_str(tail);
    }
    raw
}

fn button(old: &str, values: &[&str; 6]) -> String {
    let mut fields: Vec<_> = old.split(',').map(str::to_owned).collect();
    let count = if values[5].is_empty() && fields.len() < 6 {
        5
    } else {
        6
    };
    if fields.len() < count {
        fields.resize(count, String::new());
    }
    for (index, field) in fields.iter_mut().take(count).enumerate() {
        let value = values[index];
        let current = field.trim();
        if current == value
            || (matches!(index, 1 | 4)
                && current
                    .parse::<i64>()
                    .is_ok_and(|number| number.to_string() == value))
        {
            continue;
        }
        let start = field.len() - field.trim_start().len();
        field.replace_range(start..start + current.len(), value);
    }
    fields.join(",")
}
