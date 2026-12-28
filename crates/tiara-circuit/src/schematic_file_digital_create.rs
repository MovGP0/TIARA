//! Newly authored, schematic-only native digital parts.
use super::digital::{self, Device, GateModel, HighLowSwitch};
use super::{
    Error, NativeRecord, Part, Point, Rotation, Sheet, component_kind, encode_obss_string,
    orientation, replace_component_label, reverse_quarter_turn, stock, write_native_point,
};
use crate::schematic_document::Id;
use crate::symbol_library::SymbolLibrary;

const fn tag(device: &Device) -> Result<u16, Error> {
    match device {
        Device::Gate(GateModel::Sn7408) => Ok(digital::AND),
        Device::Gate(GateModel::Sn7432) => Ok(digital::OR),
        Device::Gate(GateModel::Sn7486) => Ok(digital::XOR),
        Device::DigitalLow => Ok(digital::DIGITAL_LOW),
        Device::HighLowSwitch(_) => Ok(digital::HIGH_LOW_SWITCH),
        Device::LogicIndicator2 { .. } => Ok(digital::LOGIC_INDICATOR_2),
        _ => Err(Error::NativeWriteUnsupported),
    }
}

pub fn place(
    sheet: &mut Sheet,
    symbols: &mut SymbolLibrary,
    device: Device,
    label: &str,
    at: Point,
) -> Result<Id, Error> {
    let class = tag(&device)?;
    let kind = component_kind(class, label);
    let drawing = symbols
        .native_drawing(class)
        .filter(|s| !s.pins.is_empty())
        .ok_or_else(|| Error::NativeSymbolUnavailable(kind.clone()))?;
    let id = sheet.place_with_pins(kind, at, Rotation::None, false, label, drawing.pins.clone());
    sheet.load_native_identity(id, class, drawing.pins, true);
    if super::parameters::tag_supported(class) {
        sheet.load_bom_parameters(id, <[String; 4]>::default());
        sheet.load_module(id, super::module_name::Module::stock(class));
    }
    sheet.load_native_digital(id, Ok(device));
    Ok(id)
}

pub(super) fn record(part: &Part, device: &Device) -> Result<NativeRecord, Error> {
    let tag = tag(device)?;
    if !part.value.is_empty()
        || (part.native_package_selection().is_some() && part.native_module_name().is_none())
    {
        return Err(Error::NativeWriteUnsupported);
    }
    let version = stock::VERSION;
    let mut data = vec![0; 13];
    write_native_point(&mut data, 0, part.at)?;
    replace_component_label(version, &mut data, &part.label)?;
    let direction =
        reverse_quarter_turn(orientation(part) & 3).ok_or(Error::NativeWriteUnsupported)?;
    let gate = matches!(device, Device::Gate(_));
    data.extend([
        direction,
        u8::from(part.mirrored),
        if gate { 3 } else { 1 },
        0,
        0,
        0,
    ]);
    data.extend(encode_obss_string(&format!(
        "T_TIARA_{:016X}",
        part.id.number()
    )));
    data.extend(encode_obss_string(""));
    stock::append_component_metadata(&mut data, if gate { 0 } else { u8::MAX });
    data.push(1); // Property state before the device fields.
    match device {
        Device::Gate(model) => {
            data.extend(encode_obss_string(
                model.part_number().ok_or(Error::NativeWriteUnsupported)?,
            ));
            data.extend(encode_obss_string("TTL"));
        }
        Device::DigitalLow => {
            stock::append_number(&mut data, 0, None);
            data.extend([0, 1, 0]);
        }
        Device::HighLowSwitch(HighLowSwitch { high, .. }) => {
            data.push(u8::from(!high));
            for level in [5, 0] {
                data.push(0);
                stock::append_number(&mut data, level, None);
            }
            data.extend([0, 1, 0]);
        }
        Device::LogicIndicator2 { option } => {
            data.extend([u8::from(*option), 0, 0, 0, 0, 0, 1, 0]);
        }
        _ => return Err(Error::NativeWriteUnsupported),
    }
    let result = NativeRecord { tag, version, data };
    if digital::decode(&result).as_ref() != Ok(device) {
        return Err(Error::NativeWriteUnsupported);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_file::{self as file, digital::devices};

    #[test]
    fn digital_records_round_trip_and_switch_edit_is_undoable()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut sheet = Sheet::holding(file::new_document()?);
        let mut symbols = SymbolLibrary::default();
        for (x, device) in [
            (5, Device::Gate(GateModel::Sn7408)),
            (15, Device::Gate(GateModel::Sn7432)),
            (25, Device::Gate(GateModel::Sn7486)),
            (30, Device::DigitalLow),
            (35, Device::LogicIndicator2 { option: false }),
        ] {
            place(
                &mut sheet,
                &mut symbols,
                device,
                &format!("U{x}"),
                Point::new(x, 6),
            )?;
            file::validate_write(&sheet)?;
        }
        let id = place(
            &mut sheet,
            &mut symbols,
            Device::HighLowSwitch(HighLowSwitch {
                high: true,
                high_volts: 5.,
                low_volts: 0.,
            }),
            "S1",
            Point::new(45, 6),
        )?;
        let original = file::encode(sheet.document())?;
        let reopened = file::decode(&original)?;
        assert_eq!(devices(&reopened)?, devices(sheet.document())?);
        let mut loaded = Sheet::holding(reopened);
        loaded.set_switch_state(id, "S1".into(), false)?;
        let changed = file::encode(loaded.document())?;

        assert_eq!(
            file::decode_container(&original)?
                .records
                .iter()
                .zip(file::decode_container(&changed)?.records)
                .filter(|(a, b)| a.data != b.data)
                .count(),
            1
        );
        assert_eq!(
            file::decode(&changed)?
                .parts()
                .last()
                .and_then(Part::native_switch_high),
            Some(false)
        );
        loaded.select(id, false);
        loaded.capture_selection()?;
        let clip = file::encode_clipboard(loaded.clipboard())?;
        let mut target = Sheet::holding(file::new_document()?);
        target.set_clipboard(file::decode_clipboard(&clip, Some(&mut symbols))?);
        target.paste_selection_checked(Point::new(4, 4))?;
        let copied = file::decode(&file::encode(target.document())?)?;
        let switch = copied
            .parts()
            .iter()
            .find(|part| part.native_switch_high().is_some())
            .ok_or("missing switch")?;
        assert_eq!(
            devices(&copied)?[&switch.id],
            Device::HighLowSwitch(HighLowSwitch {
                high: false,
                high_volts: 5.,
                low_volts: 0.
            })
        );
        loaded.undo();
        assert_eq!(file::encode(loaded.document())?, original);
        Ok(())
    }
}
