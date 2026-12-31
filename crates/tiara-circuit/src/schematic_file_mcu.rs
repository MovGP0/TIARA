//! The MCU macro in a 0x023a component has two verified layouts. The
//! program starts after the embedded DDB symbol and common ownership fields.
//! This layer treats the program as opaque. The MCU codec validates its
//! language, source rows, generated artifacts and flowchart fields.
use super::{
    Document, Error, Id, MACRO_RECORD_TAG, NativeRecord, Part, component_label,
    native_macro::Instance, properties,
};
use crate::symbol_library::drawing_from_device;
use properties::short_string;
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Program {
    revision: u16,
    instance: Arc<[u8]>,
    processor: String,
    payload: Arc<[u8]>,
}

/// Snapshot of the native MCU at one schematic part ID. A later write
/// requires both the original identity and the same program bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeMcu {
    owner: Id,
    program: Arc<Program>,
}

impl NativeMcu {
    /// Revision of the embedded 0x0111 MCU descriptor, independent of the TSC version.
    #[must_use]
    pub fn revision(&self) -> u16 {
        self.program.revision
    }

    #[must_use]
    pub fn processor(&self) -> &str {
        &self.program.processor
    }

    /// The bounded MCU program, excluding symbol, lock, and component properties.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.program.payload
    }

    pub(crate) fn updated(&self, bytes: &[u8]) -> Arc<Program> {
        Arc::new(Program {
            payload: Arc::from(bytes),
            ..(*self.program).clone()
        })
    }
}

impl Part {
    pub(crate) fn mcu_program(&self) -> Option<&Program> {
        self.native_macro.as_ref()?.mcu.as_deref()
    }
}

impl Document {
    /// Resolve only a verified, private native MCU instance.
    ///
    /// # Errors
    /// Rejects missing or duplicate instance keys, locked parts and unknown wrappers.
    pub fn native_mcu(&self, id: Id) -> Result<NativeMcu, String> {
        let part = self
            .parts()
            .iter()
            .find(|p| p.id == id)
            .filter(|p| {
                self.native_component_class(id) == Some(MACRO_RECORD_TAG)
                    && self.native_source().is_some()
                    && self.macro_body(id).is_none()
                    && !p.hidden
                    && !p.locked
                    && p.native_macro_drawing().is_some()
            })
            .ok_or("Select an unlocked native MCU.")?;
        let program = part
            .native_macro
            .as_ref()
            .and_then(|m| m.mcu.clone())
            .ok_or("This macro has no supported private MCU program.")?;
        if self.parts().iter().any(|other| {
            other.id != id
                && other
                    .mcu_program()
                    .is_some_and(|p| p.instance == program.instance)
        }) {
            return Err("Ambiguous native MCU instance key.".into());
        }
        Ok(NativeMcu { owner: id, program })
    }
}

// Versions 0x42 and 0x44 with no mappings, parameter rows, swaps or additional
// property strings have a 52-byte tail. Validate its variable-length fields
// with the regular property reader rather than inspecting program bytes.
const TAIL: usize = 52;

pub(super) fn read(version: u16, body: &[u8]) -> Option<Instance> {
    if !matches!(body, [0..=3, 0..=1, ..]) {
        return None;
    }
    let (key, _) = short_string(body.get(6..)?)?;
    let (package, rest) = properties::prefix(version, body)?;
    let (revision, fields) = match version {
        0x42 => (0x34, rest.strip_prefix(&[0x11, 1, 0x34, 0])?),
        0x44 => (0x3b, rest.strip_prefix(&[0x11, 1, 0x3b, 0])?),
        _ => return None,
    };
    let (processor, fields) = short_string(fields)?;
    let (shape, fields) = short_string(fields)?;
    let (description, fields) = short_string(fields)?;
    let (target, fields) = short_string(fields)?;
    if key.is_empty()
        || key.contains(&0)
        || processor.is_empty()
        || !processor.iter().all(u8::is_ascii_alphanumeric)
        || target != processor
        || !description.is_empty()
    {
        return None;
    }
    let name = std::str::from_utf8(processor).ok()?.to_owned();
    // The later macro stores the counted source kind before the drawing.
    let fields = if revision == 0x3b {
        fields.strip_prefix(b"\x09\0\0\0Flowchart")?
    } else {
        fields.strip_prefix(&[0; 4])?
    };
    let bytes = fields.strip_prefix(&[1, 3, 1, 1])?;
    let (device, used) = crate::ddb_device::read_device_prefix(bytes, 0x101, 0).ok()?;
    if device.kind != 3 || device.name.as_bytes() != shape || device.canonical_element().is_none() {
        return None;
    }
    let drawing = drawing_from_device(&device);
    let (lock, dates) = short_string(bytes.get(used..)?)?;
    if !lock.is_empty() || dates.get(16) != Some(&0) || drawing.pins.is_empty() {
        return None;
    }
    let edited = dates.get(8..16)?.try_into().ok()?;
    let date_offset = body.len() - dates.len() + 8;
    let data = dates.get(17..)?;
    let (payload, tail) = data.split_at_checked(data.len().checked_sub(TAIL)?)?;
    let (inactive, package) = properties::macro_tail(version, package, tail)?;
    if inactive || payload.is_empty() {
        return None;
    }
    Some(Instance {
        mcu: Some(Arc::new(Program {
            revision,
            instance: Arc::from(key),
            processor: name.clone(),
            payload: Arc::from(payload),
        })),
        drawing,
        package: package.map(Arc::new),
        names: None,
        spice: false,
        name,
        shared: false,
        locked: false,
        edited,
        date_offset,
    })
}

pub(super) fn write(record: &mut NativeRecord, part: &Part) -> Result<(), Error> {
    let Some(program) = part.mcu_program() else {
        return Ok(());
    };
    let (_, start) =
        component_label(record.version, &record.data).ok_or(Error::NativeWriteUnsupported)?;
    let old = read(record.version, &record.data[start..])
        .and_then(|m| m.mcu)
        .ok_or(Error::NativeWriteUnsupported)?;
    if record.tag != MACRO_RECORD_TAG
        || old.revision != program.revision
        || old.instance != program.instance
        || old.processor != program.processor
    {
        return Err(Error::NativeWriteUnsupported);
    }
    if old.payload != program.payload {
        let end = record.data.len() - TAIL;
        record.data.splice(
            end - old.payload.len()..end,
            program.payload.iter().copied(),
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "schematic_file_mcu_tests.rs"]
mod tests;
