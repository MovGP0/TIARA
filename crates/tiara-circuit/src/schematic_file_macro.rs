//! An embedded macro owns its symbol and package independently of its body.
//! Only known wrapper revisions with a fully consumed property tail qualify.
use super::properties::short_string;
use super::{
    Document, FLAGGED_MACRO_PIN_TAG, Id, MACRO_PIN_TAG, MACRO_RECORD_TAG, Part, latin1, properties,
    read_u16, read_u32,
};
use crate::{
    ddb_device::Figure,
    package::PackageSelection,
    symbol_library::{SymbolDrawing, drawing_from_device},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Debug, Clone)]
pub struct Instance {
    pub(crate) drawing: SymbolDrawing,
    pub(crate) package: Option<Arc<PackageSelection>>,
    pub(super) names: Option<Vec<String>>,
    pub(super) spice: bool,
    pub(crate) mcu: Option<Arc<super::mcu::Program>>,
    pub(crate) name: String,
    pub(crate) shared: bool,
    pub(crate) locked: bool,
    pub(crate) edited: [u8; 8],
    pub(super) date_offset: usize,
}

pub(super) struct Wrapper<'a> {
    package: &'a [u8],
    spice: bool,
    tag: u16,
    revision: u16,
    payload: &'a [u8],
}

pub(super) fn wrapper(version: u16, body: &[u8]) -> Option<Wrapper<'_>> {
    if !(0x34..=0x47).contains(&version) || !matches!(body, [0..=3, 0..=1, ..]) {
        return None;
    }
    let (package, rest) = properties::prefix(version, body)?;
    let tag = read_u16(rest, 0)?;
    let revision = read_u16(rest, 2)?;
    let spice = match (tag, revision) {
        (0x108, 0x15..=0x17) => false,
        (0x111, 0x34) if version == 0x42 => false,
        (0x111, 0x3b) if version == 0x44 => false,
        (0x109, 0x14..=0x21) => true,
        _ => return None,
    };
    Some(Wrapper {
        package,
        spice,
        tag,
        revision,
        payload: rest.get(4..)?,
    })
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && !name.contains(char::is_control)
        && !name.contains(char::REPLACEMENT_CHARACTER)
}

fn unique<'a>(names: impl Iterator<Item = &'a str>) -> bool {
    let mut keys = BTreeSet::new();
    // A decoder can have input A and output a on the very same symbol.
    names
        .into_iter()
        .all(|name| valid_name(name) && keys.insert(name))
}

fn valid_drawing(drawing: &SymbolDrawing) -> bool {
    let mut points = BTreeSet::new();
    !drawing.pins.is_empty()
        && unique(drawing.pins.iter().map(|p| p.name.as_str()))
        && drawing.figures.iter().all(|f| match f {
            Figure::Pin { at, .. } => at.x % 8 == 0 && at.y % 8 == 0 && points.insert((at.x, at.y)),
            Figure::Unknown { kind: 100 } => false,
            _ => true,
        })
}

fn counted(data: &[u8], width: usize) -> Option<(&[u8], &[u8])> {
    let size = usize::try_from(read_u32(data, 0)?)
        .ok()?
        .checked_mul(width)?;
    data.get(4..)?.split_at_checked(size)
}

fn skip_model_table(mut data: &[u8], revision: u16) -> Option<&[u8]> {
    let count = read_u32(data, 0)?;
    data = data.get(4..)?;
    for _ in 0..count {
        data = if revision >= 0x19 {
            counted(data, 1)?.1
        } else {
            short_string(data)?.1
        };
        data = data.get(4..)?;
    }
    data.get(usize::from(revision >= 0x15)..)
}

fn names(mut data: &[u8]) -> Option<(Vec<String>, &[u8])> {
    let count = read_u32(data, 0)?;
    data = data.get(4..)?;
    let mut rows = Vec::new();
    for _ in 0..count {
        let (name, rest) = short_string(data)?;
        if read_u32(rest, 0)? != 0 {
            return None;
        }
        rows.push(latin1(name));
        data = rest.get(4..)?;
    }
    Some((rows, data))
}

// The two lists have corresponding rows, but neither list necessarily
// follows DDB drawing order. Never substitute a drawing index for a pad.
fn spice_tail<'a>(
    data: &'a [u8],
    revision: u16,
    drawing: &SymbolDrawing,
) -> Option<(Option<Vec<String>>, &'a [u8])> {
    let (&model, mut data) = data.split_first()?;
    if model != 0 {
        data = skip_model_table(data, revision)?;
    }
    let (&mapped, data) = short_string(data)?.1.split_first()?;
    let (pins, data) = names(data)?;
    let (aliases, mut data) = names(data)?;
    if revision >= 0x16 {
        data = short_string(data)?.1;
    }
    if revision >= 0x20 {
        data = data.get(8..)?;
    }
    let mapped = if mapped == 1
        && pins.len() == drawing.pins.len()
        && aliases.len() == pins.len()
        && unique(pins.iter().map(String::as_str))
        && unique(aliases.iter().map(String::as_str))
    {
        let mut map = pins.into_iter().zip(aliases).collect::<BTreeMap<_, _>>();
        drawing.pins.iter().map(|p| map.remove(&p.name)).collect()
    } else {
        None
    };
    Some((mapped, data))
}

pub(super) fn read(version: u16, body: &[u8], nested: Option<&Document>) -> Option<Instance> {
    let Wrapper {
        package,
        tag,
        revision,
        spice,
        payload,
    } = wrapper(version, body)?;
    if tag == 0x111 {
        return if nested.is_none() {
            super::mcu::read(version, body)
        } else {
            None
        };
    }
    let name = latin1(short_string(payload)?.0);
    let (device, declared, after) = crate::macro_symbol::prefix(payload, tag, revision, 0)?;
    let drawing = drawing_from_device(&device);
    // FUN_01769700 writes the lock field, lock date, edit date and sharing flag.
    let (lock, after) = short_string(after)?;
    let edited = after.get(8..16)?.try_into().ok()?;
    let date_offset = body.len() - after.len() + 8;
    let shared = after.get(16) == Some(&1);
    let mut data = after.get(17..)?;
    if revision >= if spice { 0x21 } else { 0x17 } {
        data = counted(data, 2)?.1;
    }
    let (names, tail) = if spice {
        if nested.is_some() {
            return None;
        }
        spice_tail(data, revision, &drawing)?
    } else {
        let (bytes, rest) = counted(data, 1)?;
        if nested.and_then(Document::native_source).unwrap_or_default() != bytes {
            return None;
        }
        let names = nested
            .and_then(|doc| matching_ports(&drawing, doc).ok())
            .map(|_| drawing.pins.iter().map(|p| p.name.clone()).collect());
        (names, rest.get(usize::from(!bytes.is_empty())..)?)
    };
    let (inactive, package) = properties::macro_tail(version, package, tail)?;
    let names = names.filter(|_| !declared && !inactive && valid_drawing(&drawing));
    Some(Instance {
        drawing,
        mcu: None,
        package: package.map(Arc::new),
        names,
        spice,
        name,
        shared,
        locked: !lock.is_empty(),
        edited,
        date_offset,
    })
}

impl Part {
    /// The embedded shape, before applying this instance's mirror and rotation.
    #[must_use]
    pub fn native_macro_drawing(&self) -> Option<&SymbolDrawing> {
        let drawing = &self.native_macro.as_ref()?.drawing;
        (drawing.pins == self.pins).then_some(drawing)
    }

    /// Verified catalogue terminals in drawing order, independent of physical slot numbers.
    #[must_use]
    pub fn native_macro_package_names(&self) -> Option<&[String]> {
        let instance = self.native_macro.as_ref()?;
        self.native_macro_drawing()?;
        if !self.has_verified_grid_origin()
            || self.native_package_selection() != instance.package.as_deref()
        {
            return None;
        }
        instance.names.as_deref()
    }

    #[must_use]
    pub fn native_macro_is_spice(&self) -> bool {
        self.native_macro.as_ref().is_some_and(|m| m.spice)
    }
}

fn matching_ports(drawing: &SymbolDrawing, body: &Document) -> Result<Vec<Id>, &'static str> {
    let mut by_name = BTreeMap::new();
    for part in body.parts() {
        match body.native_component_class(part.id) {
            Some(FLAGGED_MACRO_PIN_TAG) => return Err("Flagged Macro Pin is unsupported."),
            Some(MACRO_PIN_TAG) => {}
            _ => continue,
        }
        if part.hidden
            || part.pins.len() != 1
            || !part.has_verified_grid_origin()
            || by_name.insert(part.label.as_str(), part.id).is_some()
        {
            return Err("Invalid or duplicate Macro Pin.");
        }
    }
    let ids = drawing
        .pins
        .iter()
        .filter_map(|p| by_name.remove(p.name.as_str()))
        .collect::<Vec<_>>();
    if ids.len() != drawing.pins.len() || !by_name.is_empty() {
        return Err("Macro Pin names do not match the drawing.");
    }
    Ok(ids)
}

pub fn ports(host: &Part, body: &Document) -> Result<Vec<Id>, &'static str> {
    if host.hidden || host.native_macro_is_spice() || host.native_macro_package_names().is_none() {
        return Err("Missing or ambiguous native macro terminal mapping.");
    }
    matching_ports(
        host.native_macro_drawing()
            .ok_or("Missing native symbol.")?,
        body,
    )
}

impl Document {
    /// Local inner Macro Pin IDs in the outer symbol's contact order.
    ///
    /// # Errors
    /// Refuses unverified, incomplete, duplicate, or stale declarations.
    pub fn native_macro_ports(&self, id: Id) -> Result<Vec<Id>, String> {
        let host = self
            .parts()
            .iter()
            .find(|p| p.id == id && self.native_component_class(id) == Some(MACRO_RECORD_TAG))
            .ok_or("Not a native schematic macro.")?;
        let body = self.macro_body(id).ok_or("Missing native macro body.")?;
        ports(host, body).map_err(str::to_owned)
    }
}
