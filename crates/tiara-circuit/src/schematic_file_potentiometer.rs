//! Native three-terminal potentiometers. `FUN_01a10d70` dispatches code
//! 0x24 to `FUN_01a04110`, which exports resistance and wiper percentage.
use super::properties::{NominalValue, SavedScalar, scalar_offset};
use crate::global_parameters::Bindings;

pub const TAG: u16 = 0x0225;
const LAYOUT: &str = "the native potentiometer properties are incomplete or unsupported";

#[derive(Clone, Debug)]
pub struct Model {
    resistance: SavedScalar,
    position: SavedScalar,
}

impl Model {
    pub(crate) fn values(&self, value: &str, bindings: &Bindings) -> Result<(f64, f64), String> {
        Ok((
            self.resistance.value_with(value, bindings)?,
            self.position.resolve(bindings)?,
        ))
    }
}

pub(super) fn nominal_offset(tag: u16, version: u16, body: &[u8]) -> Option<usize> {
    if tag != TAG || !matches!(version, 0x36 | 0x39 | 0x42 | 0x44..=0x47) {
        return None;
    }
    scalar_offset(version, body)
}

pub(super) fn read(version: u16, body: &[u8]) -> Result<Model, &'static str> {
    let at = nominal_offset(TAG, version, body).ok_or(LAYOUT)?;
    let fields = body.get(at.checked_sub(1).ok_or(LAYOUT)?..).ok_or(LAYOUT)?;
    properties(version, fields).ok_or(LAYOUT)
}

fn properties(version: u16, bytes: &[u8]) -> Option<Model> {
    fn field(version: u16, bytes: &[u8]) -> Option<(SavedScalar, &[u8])> {
        let (&state, body) = bytes.split_first()?;
        if state > 1 {
            return None;
        }
        let (value, _, rest) = NominalValue::read_scalar(version, body, false)?;
        Some((SavedScalar::from_property(&value), rest))
    }
    let (resistance, tail) = field(version, bytes)?;
    let (_, tail) = tiara_format_tlr::Tolerance::read_prefix(tail).ok()?;
    let (auxiliary, tail) = field(version, tail)?;
    if auxiliary.value(&auxiliary.editable_text()).ok()?.to_bits() != 1.0_f64.to_bits() {
        return None;
    }
    let (position, tail) = field(version, tail)?;
    // Only the observed ordinary linear track is supported. Preserve
    // other settings on disk but do not simulate them as a linear pot.
    let mut remaining = tail.strip_prefix(&[0, 0])?;
    for expected in [0.0_f64, 0.0, 0.0, 0.0, 100.0] {
        let (property, rest) = field(version, remaining)?;
        if remaining[0] != 0
            || property.value(&property.editable_text()).ok()?.to_bits() != expected.to_bits()
        {
            return None;
        }
        remaining = rest;
    }
    if remaining != [0, 0] {
        return None;
    }
    Some(Model {
        resistance,
        position,
    })
}

#[cfg(test)]
mod tests {
    use super::{Bindings, properties};

    #[test]
    fn native_track_reads_position_separately_and_refuses_unknown_settings() -> Result<(), String> {
        for version in [0x42, 0x46] {
            let field = |state: u8, value: f64| {
                let mut bytes = vec![state];
                bytes.extend(value.to_le_bytes());
                if version >= 0x44 {
                    bytes.extend([0, 0]);
                }
                bytes
            };
            let mut data = field(1, 2000.0);
            data.extend([0; 5]); // Uniform, zero tolerance.
            data.extend(field(0, 1.0));
            data.extend(field(1, 35.0));
            data.extend([0; 2]);
            for value in [0.0, 0.0, 0.0, 0.0, 100.0] {
                data.extend(field(0, value));
            }
            data.extend([0; 2]);
            let model = properties(version, &data).ok_or("missing potentiometer")?;
            let bindings = Bindings::default();
            assert_eq!(model.values("2000", &bindings)?, (2000.0, 35.0));
            assert_eq!(model.values("1k", &bindings)?, (1000.0, 35.0));
            for len in 0..data.len() {
                assert!(properties(version, &data[..len]).is_none());
            }
            data.pop();
            data.push(1);
            assert!(properties(version, &data).is_none());
        }
        Ok(())
    }
}
