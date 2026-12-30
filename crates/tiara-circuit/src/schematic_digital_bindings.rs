//! Digital behavior and the native on-grid contacts used by a timing sheet.
//! An unavailable model must remain unavailable after the sheet is reopened.
use super::{Arc, BTreeMap, Document, NativeOrigin, Part, Point, digital};
use crate::stock_components::{JUMPER_TAG, TEST_POINT_TAG, kind_for_native_tag};

#[derive(Debug, Clone, PartialEq)]
pub struct DigitalBinding {
    /// An exact native placement can participate in pin-only nets. A rounded
    /// position is still useful for drawing, but cannot prove a connection.
    pub grid: Option<Point>,
    pub model: DigitalModel,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DigitalModel {
    Device(digital::Device),
    Unavailable,
    Contact,
}

fn contact(class: u16, part: &Part) -> bool {
    class == JUMPER_TAG
        || (kind_for_native_tag(class) == Some(part.kind.as_str())
            && (class == TEST_POINT_TAG || matches!(part.kind.as_str(), "GND" | "Output")))
}

impl Part {
    /// A draft clipboard only carries data already validated by the circuit.
    /// A native class by itself cannot create a timing model or a contact.
    pub(super) fn retains_timing(&self, class: u16) -> bool {
        (self.native_digital.is_some() && digital::known_class(class))
            || (self.has_verified_grid_origin() && contact(class, self))
    }
}

impl Document {
    /// A native timing sheet may include non-driving terminals such as
    /// ground, probes and jumpers. Only retain contacts used by timing.
    #[must_use]
    pub fn has_digital_models(&self) -> bool {
        self.parts.iter().any(|part| part.native_digital.is_some())
    }

    /// Return the model and exact contact position, when available.
    #[must_use]
    pub fn digital_binding(&self, part: &Part) -> Option<(u16, DigitalBinding)> {
        let class = self.native_component_class(part.id)?;
        let grid = part.has_verified_grid_origin().then_some(part.at);
        let model = match &part.native_digital {
            Some(Ok(device)) => DigitalModel::Device(device.as_ref().clone()),
            Some(Err(_)) => DigitalModel::Unavailable,
            None if digital::known_class(class) => DigitalModel::Unavailable,
            None if grid.is_some() && contact(class, part) => DigitalModel::Contact,
            None => return None,
        };
        Some((class, DigitalBinding { grid, model }))
    }

    /// Apply a complete set of class-bound digital models to a draft.
    ///
    /// # Errors
    /// Rejects inconsistent paths, model classes, schedules or contact positions.
    pub fn with_digital_bindings(
        self,
        bindings: BTreeMap<Vec<u32>, (u16, DigitalBinding)>,
    ) -> Result<Self, &'static str> {
        let restored = self.with_bindings(bindings, |part, class, binding| {
            if part.native_digital.is_some() || binding.grid.is_some_and(|point| point != part.at) {
                return Err("Stale digital placement.");
            }
            match binding.model {
                DigitalModel::Device(device) => {
                    digital::validate_for(class, &device)?;
                    if class == digital::SN74190
                        && !crate::symbol_library::native_fallback(class)
                            .is_some_and(|symbol| symbol.pins == part.pins)
                    {
                        return Err("Unexpected SN74190 terminal layout.");
                    }
                    part.native_digital = Some(Ok(Arc::new(device)));
                }
                DigitalModel::Unavailable if digital::known_class(class) => {
                    part.native_digital =
                        Some(Err("native digital model unavailable in this draft"));
                }
                DigitalModel::Contact if binding.grid.is_some() && contact(class, part) => {}
                _ => return Err("Unexpected digital binding for part."),
            }
            if binding.grid.is_some() {
                part.native_origin = NativeOrigin::GridPoint;
            }
            Ok(())
        })?;
        restored.check_digital_scopes()?;
        Ok(restored)
    }

    fn check_digital_scopes(&self) -> Result<(), &'static str> {
        let timing = self.has_digital_models();
        for part in &self.parts {
            if let Some(class) = self.native_component_class(part.id) {
                if timing && digital::known_class(class) && part.native_digital.is_none() {
                    return Err("Incomplete native digital models.");
                }
                if !timing && part.has_verified_grid_origin() && contact(class, part) {
                    return Err("Contact does not belong to a digital sheet.");
                }
            }
            if let Some(body) = self.macro_body(part.id) {
                body.check_digital_scopes()?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_document::{Rotation, Sheet};
    use digital::{Clock, Device, GateModel, PulseLevel, PulseSequence};

    fn restored(
        class: u16,
        model: DigitalModel,
        grid: Option<Point>,
    ) -> Result<Document, &'static str> {
        let mut sheet = Sheet::default();
        let kind = match class {
            0x0203 => "GND",
            0x05ed => "PSG",
            _ => "U",
        };
        let id = sheet.load_part(kind, Point::new(0, 0), Rotation::None, false, "U1", "");
        sheet.load_native_identity(id, class, Vec::new(), false);
        sheet
            .project_document()
            .with_digital_bindings(BTreeMap::from([(
                vec![id.number()],
                (class, DigitalBinding { grid, model }),
            )]))
    }

    #[test]
    fn digital_bindings_check_models_and_keep_off_grid_devices_ineligible()
    -> Result<(), &'static str> {
        let gate = DigitalModel::Device(Device::Gate(GateModel::Sn7400));
        let origin = Some(Point::new(0, 0));
        let doc = restored(0x05ee, gate.clone(), origin)?;
        assert_eq!(digital::devices(&doc).map_err(|_| "missing gate")?.len(), 1);
        assert!(restored(0x05eb, gate.clone(), origin).is_err());
        assert!(restored(0x05ee, gate.clone(), Some(Point::new(1, 0))).is_err());
        let off_grid = restored(0x05ee, gate, None)?;
        assert!(digital::devices(&off_grid).is_err_and(|e| e.contains("off-grid")));
        let unavailable = restored(0x05ee, DigitalModel::Unavailable, origin)?;
        assert!(digital::devices(&unavailable).is_err_and(|e| e.contains("unavailable")));
        assert!(restored(0x0203, DigitalModel::Contact, origin).is_err());
        Ok(())
    }

    #[test]
    fn saved_drive_schedules_use_native_validation() {
        let origin = Some(Point::new(0, 0));
        let pulse = |repeat_from| {
            DigitalModel::Device(Device::Pulse(PulseSequence {
                rows: vec![(0.0, PulseLevel::Low), (1.0, PulseLevel::HighImpedance)],
                repeat_from,
            }))
        };
        assert!(restored(0x05ed, pulse(1), origin).is_ok());
        assert!(restored(0x05ed, pulse(2), origin).is_err());
        assert!(restored(0x05ff, pulse(1), origin).is_err());
        let clock = |duty| {
            DigitalModel::Device(Device::Clock(Clock {
                frequency_hz: 100.0,
                duty,
                odd: PulseLevel::High,
                even: PulseLevel::Low,
                start_seconds: 0.0,
                stop_seconds: 1.0,
                before: PulseLevel::Low,
                after: PulseLevel::DontCare,
            }))
        };
        assert!(restored(0x05ff, clock(0.5), origin).is_ok());
        for duty in [0.0, 1.0, f64::NAN] {
            assert!(restored(0x05ff, clock(duty), origin).is_err());
        }
    }

    #[test]
    fn only_a_verified_terminal_pair_creates_a_pin_only_net() -> Result<(), &'static str> {
        use crate::schematic_document::Pin;
        let mut sheet = Sheet::default();
        let zero = Point::new(0, 0);
        let gate = sheet.place("U", zero);
        let ground = sheet.place("GND", zero);
        sheet.load_native_identity(
            gate,
            0x05ea,
            vec![Pin::new("A", zero), Pin::new("Y", Point::new(3, 0))],
            false,
        );
        sheet.load_native_identity(ground, 0x0203, vec![Pin::new("1", zero)], false);
        let circuit = sheet.project_document();
        let first = (
            0x05ea,
            DigitalBinding {
                grid: Some(zero),
                model: DigitalModel::Device(Device::Gate(GateModel::Sn7404)),
            },
        );
        let mut bindings = BTreeMap::from([(vec![gate.number()], first)]);
        let partial = circuit.clone().with_digital_bindings(bindings.clone())?;
        assert!(crate::netlist::nets(&partial).is_empty());
        bindings.insert(
            vec![ground.number()],
            (
                0x0203,
                DigitalBinding {
                    grid: Some(zero),
                    model: DigitalModel::Contact,
                },
            ),
        );
        let connected = circuit.with_digital_bindings(bindings)?;
        let nets = crate::netlist::nets(&connected);
        assert_eq!(nets.len(), 1);
        assert!(nets[0].terminal_only());
        assert_eq!(nets[0].parts, [gate, ground]);
        Ok(())
    }
}
