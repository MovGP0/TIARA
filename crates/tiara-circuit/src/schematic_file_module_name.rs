//! Native Module Name. The Properties control (`FUN_0125c270`) selects the
//! trimmed prefix, while the component stores the owner in the same string.
use tiara_formats::windows_1252::{ansi_byte, ansi_char};

use super::{Error, NativeRecord, properties, stock};
use crate::package::PackageSelection;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub(crate) name: String,
    suffix: String,
    unit: Option<u32>,
    pub(crate) swapped: bool,
}

impl Module {
    pub(super) fn stock(tag: u16) -> Self {
        let saved = stock::footprint(tag).unwrap_or_default();
        let (prefix, suffix) = split(saved).unwrap_or_default();
        let placeholder = prefix == "TIARA" || prefix.starts_with("TIARA_");
        Self {
            name: if placeholder {
                String::new()
            } else {
                prefix.into()
            },
            suffix: stock::passive_owner(tag)
                .map_or_else(|| suffix.into(), |owner| format!(" ({owner})")),
            unit: Some(1),
            swapped: false,
        }
    }

    pub(crate) fn assigned(selection: &PackageSelection) -> Self {
        Self {
            name: selection.id.footprint.clone(),
            suffix: format!(" ({})", selection.id.component),
            unit: Some(selection.id.unit),
            swapped: !selection.permutations.is_empty(),
        }
    }

    pub(super) fn read(
        tag: u16,
        version: u16,
        body: &[u8],
        bytes: &[u8],
        unit: u32,
        swapped: bool,
    ) -> Option<Self> {
        let text: String = bytes.iter().copied().map(ansi_char).collect();
        if text.chars().any(char::is_control)
            || !text.chars().filter_map(ansi_byte).eq(bytes.iter().copied())
        {
            return None;
        }
        let (name, suffix) = split(&text)?;
        if version == stock::VERSION
            && stock::footprint(tag) == Some(text.as_str())
            && stock::is_owned(tag, version, body)
            && unit == 1
            && !swapped
        {
            return Some(Self::stock(tag));
        }
        Some(Self {
            name: name.into(),
            suffix: suffix.into(),
            unit: (version >= 0x34).then_some(unit),
            swapped,
        })
    }

    pub(crate) fn edited(&self, name: &str) -> Result<(Self, Option<PackageSelection>), String> {
        if self.swapped {
            return Err("Cannot change a module with saved pad swaps.".into());
        }
        if name.trim() != name
            || name.contains(['(', ')'])
            || name
                .chars()
                .any(|ch| ch.is_control() || ansi_byte(ch).is_none())
        {
            return Err("Enter the module name without parentheses or surrounding spaces, using printable Windows-1252 characters.".into());
        }
        if name.is_empty() && !self.suffix.is_empty() {
            return Err("Enter NOPCB for a component without a PCB footprint.".into());
        }
        let limit = 254_usize.saturating_sub(self.suffix.chars().count());
        if name.chars().count() > limit {
            return Err(format!(
                "Module Name exceeds {limit} bytes with this component's suffix."
            ));
        }
        let updated = Self {
            name: name.to_owned(),
            ..self.clone()
        };
        let selection = self
            .unit
            .and_then(|unit| properties::selection(&updated.text(), unit, &[]));
        Ok((updated, selection))
    }

    fn text(&self) -> String {
        format!("{}{}", self.name, self.suffix)
    }

    pub(super) fn write(
        &self,
        record: &mut NativeRecord,
        start: usize,
        end: usize,
        part: &super::Part,
        name: &str,
    ) -> Result<(), Error> {
        let (updated, selection) = self
            .edited(name)
            .map_err(|_| Error::NativeWriteUnsupported)?;
        if selection.as_ref() != part.native_package_selection() {
            return Err(Error::NativeWriteUnsupported);
        }
        let mut bytes: Vec<u8> = updated
            .text()
            .chars()
            .map(ansi_byte)
            .collect::<Option<_>>()
            .ok_or(Error::NativeWriteUnsupported)?;
        bytes.push(0);
        let length = u8::try_from(bytes.len()).map_err(|_| Error::NativeWriteUnsupported)?;
        record
            .data
            .splice(start..end, std::iter::once(length).chain(bytes));
        Ok(())
    }
}

fn split(text: &str) -> Option<(&str, &str)> {
    let Some((prefix, remaining)) = text.split_once('(') else {
        return (!text.contains(')')).then_some((text.trim(), ""));
    };
    let owner = remaining.trim_end().strip_suffix(')')?;
    if owner.trim().is_empty() || owner.contains(['(', ')']) || prefix.contains(')') {
        return None;
    }
    Some((prefix.trim(), &text[prefix.trim_end().len()..]))
}
