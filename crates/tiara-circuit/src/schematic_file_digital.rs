//! Native digital devices verified against TINA example circuits, the
//! component registry and SPICE decks. Record classes select the device, even after a
//! user changes the part's visible caption.

pub use crate::pulse_level::PulseLevel;
use std::collections::BTreeMap;

use super::{Error, NativeRecord, component_label, properties, read_obss_string, read_u32};
use crate::schematic_document::{Document, Id};
use crate::symbol_library::{D_FLIP_FLOP_TAG, JK_FLIP_FLOP_TAG, LATCH_TAG};

const INVERTER: u16 = 0x05ea;
pub(crate) const AND: u16 = 0x05eb;
pub(crate) const OR: u16 = 0x05ec;
pub(super) const PULSE: u16 = 0x05ed;
const NAND2: u16 = 0x05ee;
const NOR2: u16 = 0x05f2;
const AND3: u16 = 0x05f3;
const NAND3: u16 = 0x05f4;
const NAND4: u16 = 0x05f9;
pub(crate) const XOR: u16 = 0x05fa;
const AND4: u16 = 0x0aee;
const CLOCK: u16 = 0x05ff;
pub const DIGITAL_SUPPLY: u16 = 0x0660;
pub const LOGIC_INDICATOR: u16 = 0x0661;
pub const LOGIC_INDICATOR_2: u16 = 0x0662;
pub const SINGLE_PULSE: u16 = 0x06b1;
pub const SINGLE_CLOCK: u16 = 0x06b2;
pub const HIGH_LOW_SWITCH: u16 = 0x2b01;
pub const DIGITAL_HIGH: u16 = 0x2b03;

pub(super) const fn has_gate_header(tag: u16, version: u16) -> bool {
    matches!(version, 0x42 | 0x44 | 0x46 | 0x47)
        && matches!(
            tag,
            INVERTER | AND | OR | NAND2 | NOR2 | AND3 | NAND3 | NAND4 | XOR | AND4
        )
}

#[must_use]
pub const fn single_terminal(tag: u16) -> bool {
    matches!(
        tag,
        DIGITAL_SUPPLY
            | LOGIC_INDICATOR
            | LOGIC_INDICATOR_2
            | SINGLE_PULSE
            | SINGLE_CLOCK
            | DIGITAL_HIGH
            | HIGH_LOW_SWITCH
    )
}

// Registry identities from compregy.tcr. The registered class determines
// the symbol independently of the specific TTL or CMOS model.
// The pulse symbol's pin 1 is its reference and pin 2 is the driven net.
pub(crate) const fn symbol_code(tag: u16) -> Option<u16> {
    match tag {
        INVERTER => Some(1001),
        AND => Some(1002),
        OR => Some(1003),
        PULSE => Some(1004),
        NAND2 => Some(1005),
        LATCH_TAG => Some(1007),
        NOR2 => Some(1009),
        AND3 => Some(1010),
        NAND3 => Some(1011),
        JK_FLIP_FLOP_TAG => Some(1014),
        D_FLIP_FLOP_TAG => Some(1015),
        NAND4 => Some(1016),
        XOR => Some(1017),
        AND4 => Some(2285),
        CLOCK => Some(1022),
        DIGITAL_SUPPLY => Some(1119),
        LOGIC_INDICATOR => Some(1120),
        LOGIC_INDICATOR_2 => Some(1121),
        SINGLE_PULSE => Some(1200),
        SINGLE_CLOCK => Some(1201),
        HIGH_LOW_SWITCH => Some(10496),
        DIGITAL_HIGH => Some(10498),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateModel {
    Sn7400,
    Sn74ls00,
    Sn7402,
    Sn7404,
    Sn7408,
    Sn7410,
    Sn7411,
    Sn7420,
    Sn7432,
    Sn7486,
    Cmos4082,
    Sn74hc00,
    Sn74hc02,
    Sn74hc04,
    Sn74hc08,
    Sn74hc10,
    Sn74hc11,
    Sn74hc20,
    Sn74hc21,
    Sn74hc32,
    Sn74hc86,
    Sn74ls04,
    Sn74ls08,
    Sn7421,
}

/// Retain the original TTL model path for existing callers.
pub use GateModel as TtlGate;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DFlipFlop {
    Sn7474,
    Sn74ls74,
    Sn74hc74,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Device {
    Gate(GateModel),
    DFlipFlop(DFlipFlop),
    Sn74100,
    Sn74ls112,
    Pulse(PulseSequence),
    ReferencedPulse(PulseSequence, SourceReference),
    Clock(Clock),
    ReferencedClock(Clock, SourceReference),
    DigitalHigh,
    HighLowSwitch(HighLowSwitch),
    /// Preserve the voltage even though digital timing treats TDVS as high.
    DigitalSupply {
        volts: f64,
    },
    LogicIndicator,
    /// The second symbol stores an option bit. Both settings sample
    /// the same terminal. Preserve it without inferring a display mode.
    LogicIndicator2 {
        option: bool,
    },
}

/// One-terminal switch. Only the selected level drives digital timing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighLowSwitch {
    pub high: bool,
    pub high_volts: f64,
    pub low_volts: f64,
}

impl HighLowSwitch {
    fn validate(self) -> Result<(), &'static str> {
        if self.high_volts.is_finite()
            && self.low_volts.is_finite()
            && self.high_volts > self.low_volts
        {
            Ok(())
        } else {
            Err("invalid high-low switch voltages")
        }
    }

    fn read(version: u16, data: &[u8]) -> Result<Self, &'static str> {
        // FUN_019994b0 dispatches 10496 to FUN_01cfff60. It sets the
        // internal pulse source to 1 minus property 1, selecting property
        // 2 for high and property 3 for low. FUN_015fd630 agrees.
        let [state @ (0 | 1), values @ ..] = data else {
            return Err("invalid high-low switch state");
        };
        let (high_volts, rest) = switch_voltage(version, values)?;
        let (low_volts, tail) = switch_voltage(version, rest)?;
        if !tail.is_empty() {
            return Err("unsupported high-low switch properties");
        }
        let switch = Self {
            high: *state == 0,
            high_volts,
            low_volts,
        };
        switch.validate()?;
        Ok(switch)
    }
}

fn switch_voltage(version: u16, data: &[u8]) -> Result<(f64, &[u8]), &'static str> {
    let data = data
        .strip_prefix(&[0])
        .ok_or("unsupported switch voltage mode")?;
    let (value, _, tail) = properties::NominalValue::read_scalar(version, data, false)
        .ok_or("missing switch voltage")?;
    if properties::numeric_value(&value.display_text()) != Some(value.number) {
        return Err("unsupported high-low switch voltage expression");
    }
    Ok((value.number, tail))
}

/// Preserve the exact spelling from a one-pin source. The name is not
/// a second signal terminal in the digital timing model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceReference(&'static str);

impl SourceReference {
    const NAMES: [&str; 3] = ["GND", "Gnd", "DGND"];

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES.into_iter().find(|&s| s == name).map(Self)
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0
    }
}

impl Device {
    #[must_use]
    pub const fn reference(&self) -> Option<SourceReference> {
        match self {
            Self::ReferencedPulse(_, name) | Self::ReferencedClock(_, name) => Some(*name),
            _ => None,
        }
    }

    #[must_use]
    pub const fn pulse(sequence: PulseSequence, reference: Option<SourceReference>) -> Self {
        match reference {
            None => Self::Pulse(sequence),
            Some(name) => Self::ReferencedPulse(sequence, name),
        }
    }

    #[must_use]
    pub const fn clock(clock: Clock, reference: Option<SourceReference>) -> Self {
        match reference {
            None => Self::Clock(clock),
            Some(name) => Self::ReferencedClock(clock, name),
        }
    }
}

/// The first phase lasts for the duty fraction of each period.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    pub frequency_hz: f64,
    pub duty: f64,
    pub odd: PulseLevel,
    pub even: PulseLevel,
    pub start_seconds: f64,
    pub stop_seconds: f64,
    pub before: PulseLevel,
    pub after: PulseLevel,
}

// FUN_01539b90 collects properties 0..8 for FUN_01539f10. The digital
// schedule uses the first eight. Rise time and high voltage are analog
// properties but still part of the native record.
fn clock(version: u16, data: &[u8]) -> Result<Clock, &'static str> {
    const BAD: &str = "invalid digital clock properties";
    fn scalar(version: u16, data: &mut &[u8]) -> Result<f64, &'static str> {
        let (value, _, rest) =
            properties::NominalValue::read_scalar(version, data, false).ok_or(BAD)?;
        if !value.number.is_finite() {
            return Err(BAD);
        }
        if properties::numeric_value(&value.display_text()).is_none() {
            return Err("unsupported digital clock expression");
        }
        *data = rest;
        Ok(value.number)
    }
    fn level(data: &mut &[u8]) -> Result<PulseLevel, &'static str> {
        let (code, rest) = data.split_first().ok_or(BAD)?;
        *data = rest;
        PulseLevel::try_from(*code).map_err(|_| "unknown digital clock state")
    }
    fn field(data: &[u8]) -> Result<&[u8], &'static str> {
        data.strip_prefix(&[0])
            .ok_or("unsupported digital clock property flag")
    }
    let mut tail = data;
    let frequency_hz = scalar(version, &mut tail)?;
    tail = field(tail)?;
    let duty = scalar(version, &mut tail)?;
    tail = field(tail)?;
    let odd = level(&mut tail)?;
    tail = field(tail)?;
    let even = level(&mut tail)?;
    tail = field(tail)?;
    let start_seconds = scalar(version, &mut tail)?;
    tail = field(tail)?;
    let stop_seconds = scalar(version, &mut tail)?;
    tail = field(tail)?;
    let before = level(&mut tail)?;
    tail = field(tail)?;
    let after = level(&mut tail)?;
    tail = field(tail)?;
    let rise = scalar(version, &mut tail)?;
    tail = field(tail)?;
    let high = scalar(version, &mut tail)?;
    if !tail.is_empty() || rise < 0.0 || high <= 0.0 {
        return Err(BAD);
    }
    let clock = Clock {
        frequency_hz,
        duty,
        odd,
        even,
        start_seconds,
        stop_seconds,
        before,
        after,
    };
    clock.validate()?;
    Ok(clock)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PulseSequence {
    pub rows: Vec<(f64, PulseLevel)>,
    /// One-based point index. Zero disables repetition.
    pub repeat_from: u32,
}

/// Read only the digital records attached to live components of this document.
///
/// # Errors
/// Returns the component and the reason if the saved model, electrical
/// position or pulse sequence cannot be used without guessing.
pub fn devices(document: &Document) -> Result<BTreeMap<Id, Device>, String> {
    let mut devices = BTreeMap::new();
    for part in document.parts().iter().filter(|part| !part.hidden) {
        let Some(model) = &part.native_digital else {
            continue;
        };
        let name = if part.label.is_empty() {
            format!("{} #{}", part.kind, part.id.number())
        } else {
            part.label.clone()
        };
        if !part.has_verified_grid_origin() {
            return Err(format!("{name} has an off-grid native origin"));
        }
        let device = model.as_ref().map_err(|why| format!("{name}: {why}"))?;
        devices.insert(part.id, device.as_ref().clone());
    }
    Ok(devices)
}

pub(super) const fn has_single_terminal_header(tag: u16, version: u16) -> bool {
    match tag {
        DIGITAL_SUPPLY => matches!(version, 0x42 | 0x44 | 0x45),
        HIGH_LOW_SWITCH => matches!(version, 0x41 | 0x42 | 0x44..=0x47),
        DIGITAL_HIGH => matches!(version, 0x39 | 0x41 | 0x42 | 0x44..=0x47),
        SINGLE_PULSE => matches!(version, 0x41..=0x47),
        SINGLE_CLOCK => matches!(version, 0x41..=0x46),
        LOGIC_INDICATOR => matches!(version, 0x42 | 0x44 | 0x46),
        LOGIC_INDICATOR_2 => matches!(version, 0x42 | 0x44..=0x47),
        _ => false,
    }
}

pub(super) fn write_switch(record: &mut NativeRecord, high: bool) -> Result<(), Error> {
    if !matches!(decode(record), Ok(Device::HighLowSwitch(_))) {
        return Err(Error::NativeWriteUnsupported);
    }
    let offset = data_start(record).map_err(|_| Error::NativeWriteUnsupported)?;
    record.data[offset] = u8::from(!high);
    Ok(())
}

fn data_start(record: &NativeRecord) -> Result<usize, &'static str> {
    let supported = match record.tag {
        D_FLIP_FLOP_TAG => matches!(record.version, 0x42 | 0x44 | 0x46 | 0x47),
        LATCH_TAG => matches!(record.version, 0x42 | 0x44 | 0x46),
        tag if single_terminal(tag) => has_single_terminal_header(tag, record.version),
        tag if has_gate_header(tag, record.version) => true,
        _ => matches!(record.version, 0x42 | 0x44),
    };
    if !supported {
        return Err("unsupported digital property revision");
    }
    let (_, start) = component_label(record.version, &record.data).ok_or("missing caption")?;
    let header = &record.data[start..];
    let offset = properties::scalar_offset(record.version, header)
        .ok_or("invalid digital property header")?;
    if single_terminal(record.tag) && !matches!(header, [0..=3, 0..=1, ..]) {
        return Err("invalid single-terminal digital orientation");
    }
    if properties::inactive(record.version, header) {
        return Err("deactivated digital component");
    }
    Ok(start + offset)
}

// After the core properties, one-pin records have a flag and a counted
// NUL-terminated string. Only the pulse and clock have verified named forms.
fn source_data(
    record: &NativeRecord,
    start: usize,
) -> Result<(&[u8], Option<SourceReference>), &'static str> {
    let data = &record.data[start..];
    if !single_terminal(record.tag) {
        return Ok((data, None));
    }
    if let Some(core) = data.strip_suffix(&[0, 1, 0]) {
        return Ok((core, None));
    }
    if matches!(record.tag, SINGLE_PULSE | SINGLE_CLOCK) {
        for name in SourceReference::NAMES {
            if let Some(text) = data
                .strip_suffix(&[0])
                .and_then(|b| b.strip_suffix(name.as_bytes()))
                && let [core @ .., 0, count] = text
                && usize::from(*count) == name.len() + 1
            {
                return Ok((core, Some(SourceReference(name))));
            }
        }
    }
    Err("unsupported single-terminal digital mode")
}

pub(super) fn decode(record: &NativeRecord) -> Result<Device, &'static str> {
    let (data, reference) = source_data(record, data_start(record)?)?;
    if matches!(record.tag, LOGIC_INDICATOR | LOGIC_INDICATOR_2) {
        let [option @ (0 | 1), 0, 0, 0, 0] = data else {
            return Err("unsupported logic indicator properties");
        };
        return Ok(if record.tag == LOGIC_INDICATOR {
            Device::LogicIndicator
        } else {
            Device::LogicIndicator2 {
                option: *option != 0,
            }
        });
    }
    if record.tag == HIGH_LOW_SWITCH {
        return HighLowSwitch::read(record.version, data).map(Device::HighLowSwitch);
    }
    if record.tag == DIGITAL_SUPPLY {
        let (volts, _, tail) = properties::NominalValue::read_scalar(record.version, data, false)
            .ok_or("invalid digital supply voltage")?;
        if !tail.is_empty()
            || !volts.number.is_finite()
            || volts.number <= 0.0
            || properties::numeric_value(&volts.display_text()) != Some(volts.number)
        {
            return Err("unsupported digital supply voltage");
        }
        return Ok(Device::DigitalSupply {
            volts: volts.number,
        });
    }
    if record.tag == DIGITAL_HIGH {
        let (volts, _, tail) = properties::NominalValue::read_scalar(record.version, data, false)
            .ok_or("invalid digital high source")?;
        if !tail.is_empty()
            || !volts.number.is_finite()
            || volts.number <= 0.0
            || properties::numeric_value(&volts.display_text()) != Some(volts.number)
        {
            return Err("unsupported digital high source");
        }
        return Ok(Device::DigitalHigh);
    }
    if matches!(record.tag, CLOCK | SINGLE_CLOCK) {
        return clock(record.version, data).map(|clock| Device::clock(clock, reference));
    }
    if matches!(record.tag, PULSE | SINGLE_PULSE) {
        return pulse(record.version, data).map(|table| Device::pulse(table.sequence, reference));
    }
    let mut at = 0;
    let mut string = || read_obss_string(data, &mut at).map_err(|_| "invalid gate model name");
    let model = string()?;
    let family = string()?;
    if record.tag == LATCH_TAG {
        return match (model.as_str(), family.as_str()) {
            ("SN74100", "TTL") => Ok(Device::Sn74100),
            _ => Err("unsupported digital latch model"),
        };
    }
    if record.tag == JK_FLIP_FLOP_TAG {
        return match (model.as_str(), family.as_str()) {
            ("SN74LS112", "LS") => Ok(Device::Sn74ls112),
            _ => Err("unsupported digital JK flip-flop model"),
        };
    }
    if record.tag == D_FLIP_FLOP_TAG {
        return match (model.as_str(), family.as_str()) {
            ("SN7474", "TTL") => Ok(Device::DFlipFlop(DFlipFlop::Sn7474)),
            ("SN74HC74", "High Speed CMOS") => Ok(Device::DFlipFlop(DFlipFlop::Sn74hc74)),
            ("SN74LS74", "LS") => Ok(Device::DFlipFlop(DFlipFlop::Sn74ls74)),
            _ => Err("unsupported digital D flip-flop model"),
        };
    }
    GATES
        .iter()
        .find(|(tag, name, technology, _)| {
            *tag == record.tag && *name == model && *technology == family
        })
        .map(|(_, _, _, gate)| Device::Gate(*gate))
        .ok_or("unsupported digital gate model")
}

// The same class and part-number table validates native records and imports.
const GATES: [(u16, &str, &str, GateModel); 24] = [
    (NAND2, "SN74HC00", "High Speed CMOS", GateModel::Sn74hc00),
    (NOR2, "SN74HC02", "High Speed CMOS", GateModel::Sn74hc02),
    (INVERTER, "SN74HC04", "High Speed CMOS", GateModel::Sn74hc04),
    (AND, "SN74HC08", "High Speed CMOS", GateModel::Sn74hc08),
    (NAND3, "SN74HC10", "High Speed CMOS", GateModel::Sn74hc10),
    (AND3, "SN74HC11", "High Speed CMOS", GateModel::Sn74hc11),
    (NAND4, "SN74HC20", "High Speed CMOS", GateModel::Sn74hc20),
    (AND4, "SN74HC21", "High Speed CMOS", GateModel::Sn74hc21),
    (OR, "SN74HC32", "High Speed CMOS", GateModel::Sn74hc32),
    (XOR, "SN74HC86", "High Speed CMOS", GateModel::Sn74hc86),
    (INVERTER, "SN74LS04", "LS", GateModel::Sn74ls04),
    (AND, "SN74LS08", "LS", GateModel::Sn74ls08),
    (AND4, "SN7421", "TTL", GateModel::Sn7421),
    (NAND2, "SN74LS00", "LS", GateModel::Sn74ls00),
    (NAND2, "SN7400", "TTL", GateModel::Sn7400),
    (NOR2, "SN7402", "TTL", GateModel::Sn7402),
    (INVERTER, "SN7404", "TTL", GateModel::Sn7404),
    (AND, "SN7408", "TTL", GateModel::Sn7408),
    (NAND3, "SN7410", "TTL", GateModel::Sn7410),
    (AND3, "SN7411", "TTL", GateModel::Sn7411),
    (NAND4, "SN7420", "TTL", GateModel::Sn7420),
    (XOR, "SN7486", "TTL", GateModel::Sn7486),
    (AND4, "4082", "CMOS", GateModel::Cmos4082),
    (OR, "SN7432", "TTL", GateModel::Sn7432),
];

impl GateModel {
    #[must_use]
    pub fn part_number(self) -> Option<&'static str> {
        GATES
            .iter()
            .find(|(_, _, _, gate)| *gate == self)
            .map(|(_, name, _, _)| *name)
    }

    #[must_use]
    pub fn from_part_number(number: &str) -> Option<Self> {
        GATES
            .iter()
            .find(|(_, name, _, _)| *name == number)
            .map(|(_, _, _, gate)| *gate)
    }
}

pub(crate) fn validate_for(tag: u16, device: &Device) -> Result<(), &'static str> {
    match device {
        Device::Gate(model)
            if GATES
                .iter()
                .any(|(class, _, _, gate)| *class == tag && model == gate) =>
        {
            Ok(())
        }
        Device::Sn74100 if tag == LATCH_TAG => Ok(()),
        Device::Sn74ls112 if tag == JK_FLIP_FLOP_TAG => Ok(()),
        Device::DFlipFlop(_) if tag == D_FLIP_FLOP_TAG => Ok(()),
        Device::Pulse(sequence) | Device::ReferencedPulse(sequence, _)
            if tag == SINGLE_PULSE || (tag == PULSE && device.reference().is_none()) =>
        {
            validate_sequence(sequence)
        }
        Device::Clock(clock) | Device::ReferencedClock(clock, _)
            if tag == SINGLE_CLOCK || (tag == CLOCK && device.reference().is_none()) =>
        {
            clock.validate()
        }
        Device::DigitalHigh if tag == DIGITAL_HIGH => Ok(()),
        Device::HighLowSwitch(switch) if tag == HIGH_LOW_SWITCH => switch.validate(),
        Device::DigitalSupply { volts }
            if tag == DIGITAL_SUPPLY && volts.is_finite() && *volts > 0.0 =>
        {
            Ok(())
        }
        Device::LogicIndicator if tag == LOGIC_INDICATOR => Ok(()),
        Device::LogicIndicator2 { .. } if tag == LOGIC_INDICATOR_2 => Ok(()),
        _ => Err("Digital model does not match the native component class."),
    }
}

impl Clock {
    fn validate(&self) -> Result<(), &'static str> {
        if [
            self.frequency_hz,
            self.duty,
            self.start_seconds,
            self.stop_seconds,
        ]
        .iter()
        .all(|n| n.is_finite())
            && self.frequency_hz > 0.0
            && self.duty > 0.0
            && self.duty < 1.0
            && self.start_seconds >= 0.0
            && self.stop_seconds > self.start_seconds
        {
            Ok(())
        } else {
            Err("invalid digital clock properties")
        }
    }
}

pub(crate) fn validate_sequence(sequence: &PulseSequence) -> Result<(), &'static str> {
    let rows = &sequence.rows;
    if rows.first().is_none_or(|(time, _)| *time != 0.0) {
        return Err("The digital pulse sequence must start at zero.");
    }
    // ad7400 and ad7401 store two transitions at 10 ns. FUN_00de9350
    // samples all rows due at the same time in file order. Keep every
    // row for editing and let digital timing sample the final level.
    if rows.iter().any(|(time, _)| !time.is_finite())
        || rows.windows(2).any(|pair| pair[0].0 > pair[1].0)
    {
        return Err("Pulse times must be finite and in nondecreasing order.");
    }
    if let Some(index) = sequence.repeat_from.checked_sub(1) {
        // TC-0500 can start a repeating sequence with a default and a
        // real transition at zero. Further ties could change the cycle.
        if rows[1..].windows(2).any(|pair| pair[0].0 >= pair[1].0) {
            return Err("Repeating pulse times after the default must be strictly increasing.");
        }
        let start = rows
            .get(index as usize)
            .ok_or("Repeat from must refer to an existing row.")?;
        if start.0 >= rows[rows.len() - 1].0 {
            return Err("Repeat from must precede the final time.");
        }
    }
    Ok(())
}

/// Only replace the repeat index, count and rows. The time base, mode, output flag and
/// voltage belong to the imported record, including after a caption edit.
pub(super) fn write_sequence(
    record: &mut NativeRecord,
    sequence: &PulseSequence,
) -> Result<(), Error> {
    if !matches!(record.tag, PULSE | SINGLE_PULSE) {
        return Err(Error::NativeWriteUnsupported);
    }
    let start = data_start(record).map_err(|_| Error::NativeWriteUnsupported)?;
    let (data, _) = source_data(record, start).map_err(|_| Error::NativeWriteUnsupported)?;
    let original = pulse(record.version, data).map_err(|_| Error::NativeWriteUnsupported)?;
    if original.sequence == *sequence {
        return Ok(());
    }
    validate_sequence(sequence).map_err(|_| Error::NativeWriteUnsupported)?;
    let rows = &sequence.rows;
    let count = u32::try_from(rows.len()).map_err(|_| Error::NativeWriteUnsupported)?;
    let count_at = start + original.count_at;
    // FUN_01cf2fd0 stores the raw signed value in a normal TSC. Retain
    // negative legacy values across row edits until a repeat is requested.
    let mut bytes = if sequence.repeat_from == original.sequence.repeat_from {
        record.data[count_at - 4..count_at].to_vec()
    } else {
        sequence.repeat_from.to_le_bytes().to_vec()
    };
    bytes.extend(count.to_le_bytes());
    for (index, &(time, level)) in rows.iter().enumerate() {
        if index == 0 && sequence.repeat_from == 0 {
            // Keep the original placeholder unless playback needs a time origin.
            bytes.extend_from_slice(&record.data[count_at + 4..count_at + 12]);
        } else {
            bytes.extend(time.to_le_bytes());
        }
        bytes.push(level as u8);
    }
    record.data.splice(
        count_at - 4..count_at + 4 + original.sequence.rows.len() * 9,
        bytes,
    );
    Ok(())
}

#[derive(Debug)]
struct PulseTable {
    count_at: usize,
    sequence: PulseSequence,
}

// Both HALF_ADD versions contain an inline sequence between the time base
// and output voltage. In 0x44 each scalar includes a counted expression.
// FUN_01cf5c20 reads the mode and repeat index before the row count.
fn pulse(version: u16, data: &[u8]) -> Result<PulseTable, &'static str> {
    const BAD: &str = "invalid digital pulse sequence";
    let (base, _, tail) = properties::NominalValue::read_scalar(version, data, false).ok_or(BAD)?;
    if !base.number.is_finite() || base.number <= 0.0 {
        return Err(BAD);
    }
    // The byte before the sequence is a separate property. In
    // TC-01030300 it is 1 on ~G~ and 0 on A and B. FUN_01cf5c20
    // (property type 10) selects inline storage with the second byte.
    // FUN_00de94b0 evaluates property 2 from the stored rows in both cases.
    let [0 | 1, 1, inline @ ..] = tail else {
        return Err("unsupported digital pulse mode");
    };
    // FUN_00de9350, FUN_00de94b0 and the SPICE exporter FUN_01a07d70
    // all require a strictly positive signed value. The high bit in
    // TC-0500's 0x80000006 disables repetition, even with row 6 present.
    let (stored, table) = inline.split_first_chunk().ok_or(BAD)?;
    let repeat_from = u32::try_from(i32::from_le_bytes(*stored)).unwrap_or_default();
    let count_at = data.len() - table.len();
    let count = usize::try_from(read_u32(table, 0).ok_or(BAD)?).map_err(|_| BAD)?;
    let (rows, level) = table[4..]
        .split_at_checked(count.checked_mul(9).ok_or(BAD)?)
        .ok_or(BAD)?;
    let level = level
        .strip_prefix(&[0])
        .ok_or("unsupported pulse output mode")?;
    let (volts, _, extra) =
        properties::NominalValue::read_scalar(version, level, false).ok_or(BAD)?;
    if !extra.is_empty() || !volts.number.is_finite() || volts.number <= 0.0 || count == 0 {
        return Err(BAD);
    }
    let mut result = Vec::with_capacity(count);
    for row in rows.as_chunks::<9>().0 {
        let time = f64::from_le_bytes(row[..8].try_into().map_err(|_| BAD)?);
        let state = PulseLevel::try_from(row[8]).map_err(|_| "unknown digital pulse state")?;
        result.push((time, state));
    }
    // FUN_00de94b0 takes the initial level from row zero and reads times
    // starting at row one. Non-repeating sources in CNT4ASY and 7490 use
    // 1.0 in that unused slot. A repeat can make the time meaningful.
    if repeat_from == 0 && result[0].0.to_bits() == 1.0_f64.to_bits() {
        result[0].0 = 0.0;
    }
    let sequence = PulseSequence {
        rows: result,
        repeat_from,
    };
    validate_sequence(&sequence)?;
    Ok(PulseTable { count_at, sequence })
}

#[cfg(test)]
mod tests {
    use super::PulseLevel::{self, DontCare, High, HighImpedance, Low};
    use super::{Device, GateModel, PulseSequence, data_start, devices, pulse};
    use crate::{schematic_document::Sheet, schematic_file};
    use std::path::Path;

    fn single_run(rows: Vec<(f64, PulseLevel)>) -> Device {
        Device::Pulse(PulseSequence {
            rows,
            repeat_from: 0,
        })
    }

    fn half_adder() -> Vec<u8> {
        std::fs::read(Path::new(env!("TIARA_EXAMPLES")).join("HALF_ADD.TSC")).unwrap()
    }

    #[test]
    fn edited_sequence_only_changes_the_count_and_rows_in_its_record() {
        let source = half_adder();
        let before = schematic_file::decode_container(&source).unwrap();
        let mut sheet = Sheet::holding(schematic_file::decode(&source).unwrap());
        let id = sheet.part_called("PSG0").unwrap();
        let rows = vec![(0.0, High), (125e-6, Low), (250e-6, High), (375e-6, Low)];
        sheet
            .set_pulse_properties(id, "PSG0".into(), rows.clone())
            .unwrap();
        assert!(sheet.is_modified());
        assert_eq!(
            devices(sheet.document()).unwrap()[&id],
            single_run(rows.clone())
        );
        let (bytes, _) = schematic_file::checked::encode(sheet.document()).unwrap();
        let after = schematic_file::decode_container(&bytes).unwrap();
        assert_eq!(before.records.len(), after.records.len());
        let mut changed = 0;
        for (old, new) in before.records.iter().zip(&after.records) {
            if old == new {
                continue;
            }
            changed += 1;
            assert_eq!(old.tag, super::PULSE);
            assert_eq!((old.tag, old.version), (new.tag, new.version));
            let start = data_start(old).unwrap();
            assert_eq!(new.data[..start + 14], old.data[..start + 14]);
            assert_eq!(
                new.data[start + 18 + 9 * rows.len()..],
                old.data[start + 18 + 9 * 2..]
            );
        }
        assert_eq!(changed, 1);
        sheet.undo();
        assert!(!sheet.is_modified());
        assert_eq!(schematic_file::encode(sheet.document()).unwrap(), source);
        sheet.redo();
        assert_eq!(devices(sheet.document()).unwrap()[&id], single_run(rows));
        sheet
            .set_pulse_properties(id, "Clock B".into(), vec![(0.0, Low)])
            .unwrap();
        let (saved, _) = schematic_file::checked::encode(sheet.document()).unwrap();
        let reopened = schematic_file::decode(&saved).unwrap();
        let clock = reopened
            .parts()
            .iter()
            .find(|p| p.label == "Clock B")
            .unwrap();
        assert_eq!(clock.kind, "PSG");
        assert_eq!(clock.native_pulse(), Some([(0.0, Low)].as_slice()));
    }

    #[test]
    fn pulse_changes_keep_both_scalar_expressions_in_the_first_steps_example() {
        let path = Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/HALF_ADD.TSC");
        let source = std::fs::read(path).unwrap();
        let before = schematic_file::decode_container(&source).unwrap();
        let mut sheet = Sheet::holding(schematic_file::decode(&source).unwrap());
        let models = devices(sheet.document()).unwrap();
        assert_eq!(models.len(), 6);
        let id = sheet
            .document()
            .parts()
            .iter()
            .find(|part| part.native_pulse().is_some_and(|rows| rows.len() == 2))
            .unwrap()
            .id;
        let rows = vec![(0.0, Low), (0.0003, High), (0.0005, Low)];
        let label = sheet
            .document()
            .parts()
            .iter()
            .find(|p| p.id == id)
            .unwrap()
            .label
            .clone();
        sheet.set_pulse_properties(id, label, rows.clone()).unwrap();
        let (bytes, _) = schematic_file::checked::encode(sheet.document()).unwrap();
        let after = schematic_file::decode_container(&bytes).unwrap();
        assert_eq!(before.records.len(), after.records.len());
        let mut changes = 0;
        for (old, new) in before.records.iter().zip(&after.records) {
            if old == new {
                continue;
            }
            changes += 1;
            assert_eq!((old.tag, old.version), (super::PULSE, 0x44));
            let start = data_start(old).unwrap();
            let count_at = start + 8 + 5 + 6; // binary64, counted "1u", mode and repeat
            assert_eq!(new.data[..count_at], old.data[..count_at]);
            assert_eq!(new.data[count_at + 4 + 27..], old.data[count_at + 4 + 18..]);
            assert_eq!(super::decode(new).unwrap(), single_run(rows.clone()));
            for end in 0..old.data.len() {
                let mut truncated = old.clone();
                truncated.data.truncate(end);
                assert!(super::decode(&truncated).is_err());
            }
        }
        assert_eq!(changes, 1);
        sheet.undo();
        assert_eq!(schematic_file::encode(sheet.document()).unwrap(), source);
    }

    #[test]
    fn demultiplexer_enable_keeps_its_prefix_and_default_when_edited() {
        let path = Path::new(env!("TIARA_EXAMPLES"))
            .join("MEAS/Digital/Digital circuits/TC-01030300 Demultiplexer.TSC");
        let bytes = std::fs::read(path).unwrap();
        let mut sheet = Sheet::holding(schematic_file::decode(&bytes).unwrap());
        let id = sheet.part_called("#03,~G~").unwrap();
        assert_eq!(
            devices(sheet.document()).unwrap()[&id],
            single_run(vec![(0.0, Low), (0.4, High)])
        );
        assert_eq!(schematic_file::encode(sheet.document()).unwrap(), bytes);
        let rows = vec![(0.0, Low), (0.25, High), (0.5, Low)];
        sheet
            .set_pulse_properties(id, "#03,~G~".into(), rows.clone())
            .unwrap();
        let (saved, _) = schematic_file::checked::encode(sheet.document()).unwrap();
        let reopened = schematic_file::decode(&saved).unwrap();
        assert_eq!(devices(&reopened).unwrap()[&id], single_run(rows));
        let before = schematic_file::decode_container(&bytes).unwrap();
        let after = schematic_file::decode_container(&saved).unwrap();
        let mut changed = 0;
        for (old, new) in before.records.iter().zip(&after.records) {
            if old != new {
                changed += 1;
                assert_eq!(old.tag, super::PULSE);
                let start = data_start(old).unwrap();
                let count = start + pulse(old.version, &old.data[start..]).unwrap().count_at;
                assert_eq!(&old.data[count - 6..count - 4], &[1, 1]);
                assert_eq!(&old.data[..count], &new.data[..count]);
                assert_eq!(
                    &old.data[count + 4..count + 13],
                    &new.data[count + 4..count + 13]
                );
                let mut malformed = new.clone();
                malformed.data[count - 6] = 2;
                assert!(super::decode(&malformed).is_err());
            }
        }
        assert_eq!(changed, 1);
    }

    #[test]
    fn unsupported_pulse_mode_allows_only_a_caption_edit() {
        let mut container = schematic_file::decode_container(&half_adder()).unwrap();
        let record = container
            .records
            .iter_mut()
            .find(|r| r.tag == super::PULSE)
            .unwrap();
        let start = data_start(record).unwrap();
        record.data[start + 9] = 2;
        let tail = record.data[start..].to_vec();
        let bytes = schematic_file::encode_container(&container).unwrap();
        let mut sheet = Sheet::holding(schematic_file::decode(&bytes).unwrap());
        let source = sheet
            .document()
            .parts()
            .iter()
            .find(|p| p.native_pulse_error().is_some())
            .unwrap();
        assert_eq!(
            source.native_pulse_error(),
            Some("unsupported digital pulse mode")
        );
        assert!(source.native_pulse().is_none());
        let id = source.id;
        assert!(
            sheet
                .set_pulse_properties(id, "X".into(), vec![(0.0, High)])
                .is_err()
        );
        assert!(
            sheet
                .set_properties_with_parameters_in(
                    id,
                    "Drive".into(),
                    String::new(),
                    None,
                    None,
                    None
                )
                .unwrap()
        );
        let (saved, _) = schematic_file::checked::encode(sheet.document()).unwrap();
        let saved = schematic_file::decode_container(&saved).unwrap();
        let edited = saved
            .records
            .iter()
            .find(|r| r.tag == super::PULSE)
            .unwrap();
        assert_eq!(edited.data[data_start(edited).unwrap()..], tail);
    }

    #[test]
    fn default_time_placeholder_is_preserved_until_a_repeat_needs_an_origin() {
        for file in ["CNT4ASY.TSC", "Logic IC/7490.TSC"] {
            let path = Path::new(env!("TIARA_EXAMPLES")).to_path_buf().join(file);
            let bytes = std::fs::read(path).unwrap();
            let container = schematic_file::decode_container(&bytes).unwrap();
            let mut found = false;
            for record in container.records.iter().filter(|r| r.tag == super::PULSE) {
                let start = data_start(record).unwrap();
                let Ok(table) = pulse(record.version, &record.data[start..]) else {
                    continue;
                };
                let first = start + table.count_at + 4;
                if record.data[first..first + 8] != 1.0_f64.to_le_bytes() {
                    continue;
                }
                found = true;
                let mut sequence = table.sequence;
                assert_eq!(sequence.rows[0].0.to_bits(), 0.0_f64.to_bits());
                assert_eq!(sequence.repeat_from, 0);
                let mut edited = record.clone();
                sequence.rows[0].1 = PulseLevel::from(sequence.rows[0].1 == Low);
                super::write_sequence(&mut edited, &sequence).unwrap();
                let mut expected = record.data.clone();
                expected[first + 8] ^= 1;
                assert_eq!(edited.data, expected);
                if sequence.rows.len() == 1 {
                    sequence.rows.push((1e-6, Low));
                }
                sequence.repeat_from = 1;
                super::write_sequence(&mut edited, &sequence).unwrap();
                assert_eq!(edited.data[first..first + 8], 0.0_f64.to_le_bytes());
                assert_eq!(super::decode(&edited).unwrap(), Device::Pulse(sequence));
            }
            assert!(found, "missing default placeholder in {file}");
            let sheet = schematic_file::decode(&bytes).unwrap();
            assert_eq!(schematic_file::encode(&sheet).unwrap(), bytes);
        }
    }

    #[test]
    fn tc_0500_preserves_zero_time_points_and_signed_one_shot_indices() {
        let path = Path::new(env!("TIARA_EXAMPLES")).join("MEAS/TC-0500.TSC");
        let source = std::fs::read(path).unwrap();
        let document = schematic_file::decode(&source).unwrap();
        let clock = document
            .parts()
            .iter()
            .filter_map(crate::schematic_document::Part::native_pulse_sequence)
            .find(|sequence| sequence.repeat_from == 1)
            .unwrap();
        assert_eq!(clock.rows.len(), 9);
        assert_eq!(clock.rows[..2], [(0.0, Low), (0.0, Low)]);
        let once = document
            .parts()
            .iter()
            .filter_map(crate::schematic_document::Part::native_pulse_sequence)
            .find(|sequence| sequence.rows.len() == 17 && sequence.repeat_from == 0)
            .unwrap();
        assert_eq!(once.rows[..2], [(0.0, Low), (0.0, Low)]);
        assert_eq!(once.rows.last(), Some(&(1.5, High)));
        assert_eq!(schematic_file::encode(&document).unwrap(), source);

        let container = schematic_file::decode_container(&source).unwrap();
        let mut record = container
            .records
            .into_iter()
            .find(|r| {
                r.tag == super::PULSE
                    && r.data
                        .windows(4)
                        .any(|w| w == 0x8000_0006_u32.to_le_bytes())
            })
            .unwrap();
        let mut changed = once.clone();
        changed.rows[16].1 = HighImpedance;
        let start = data_start(&record).unwrap();
        let count = start
            + pulse(record.version, &record.data[start..])
                .unwrap()
                .count_at;
        let mut expected = record.data.clone();
        expected[count + 4 + 16 * 9 + 8] = HighImpedance as u8;
        super::write_sequence(&mut record, &changed).unwrap();
        assert_eq!(record.data, expected);
        changed.repeat_from = 6;
        super::write_sequence(&mut record, &changed).unwrap();
        expected[count - 4..count].copy_from_slice(&6_u32.to_le_bytes());
        assert_eq!(record.data, expected);
        assert_eq!(super::decode(&record).unwrap(), Device::Pulse(changed));
    }

    #[test]
    fn repeat_index_is_validated_and_saved_independently_of_times_and_levels() {
        for file in ["HALF_ADD.TSC", "1st Steps/HALF_ADD.TSC"] {
            let path = Path::new(env!("TIARA_EXAMPLES")).to_path_buf().join(file);
            let bytes = std::fs::read(path).unwrap();
            let mut sheet = Sheet::holding(schematic_file::decode(&bytes).unwrap());
            let source = sheet
                .document()
                .parts()
                .iter()
                .find(|p| p.native_pulse().is_some_and(|rows| rows.len() == 3))
                .unwrap();
            let (id, label) = (source.id, source.label.clone());
            let mut sequence = source.native_pulse_sequence().unwrap().clone();
            for repeat in [3, 4, u32::MAX] {
                sequence.repeat_from = repeat;
                assert!(
                    sheet
                        .set_pulse_sequence(id, "Wrong".into(), sequence.clone())
                        .is_err()
                );
                assert!(!sheet.can_undo());
            }
            sequence.repeat_from = 2;
            sheet
                .set_pulse_sequence(id, label.clone(), sequence.clone())
                .unwrap();
            assert!(sheet.is_modified());
            let (saved, _) = schematic_file::checked::encode(sheet.document()).unwrap();
            let reopened = schematic_file::decode(&saved).unwrap();
            assert_eq!(
                devices(&reopened).unwrap()[&id],
                Device::Pulse(sequence.clone())
            );
            let old = schematic_file::decode_container(&bytes).unwrap();
            let new = schematic_file::decode_container(&saved).unwrap();
            let mut differences = vec![];
            for (a, b) in old.records.iter().zip(&new.records) {
                assert_eq!(a.data.len(), b.data.len());
                differences.extend(
                    a.data
                        .iter()
                        .zip(&b.data)
                        .filter(|(x, y)| x != y)
                        .map(|(&x, &y)| (x, y)),
                );
            }
            assert_eq!(differences, [(0, 2)]);
            sheet.undo();
            assert!(!sheet.is_modified());
            sheet.redo();
            assert!(
                sheet
                    .set_pulse_properties(id, label.clone(), vec![(0.0, High)])
                    .is_err()
            );
            sequence.repeat_from = 0;
            sheet.set_pulse_sequence(id, label, sequence).unwrap();
            assert_eq!(schematic_file::encode(sheet.document()).unwrap(), bytes);
        }
    }

    #[test]
    fn zero_time_rows_are_editable_only_without_a_repeat_after_the_default() {
        let mut sheet = Sheet::holding(schematic_file::decode(&half_adder()).unwrap());
        let id = sheet.part_called("PSG0").unwrap();
        let mut sequence = PulseSequence {
            rows: vec![(0.0, Low), (0.0, High), (0.0, Low), (1e-6, High)],
            repeat_from: 1,
        };
        assert!(
            sheet
                .set_pulse_sequence(id, "Input".into(), sequence.clone())
                .is_err()
        );
        assert!(!sheet.can_undo());
        sequence.repeat_from = 0;
        sheet
            .set_pulse_sequence(id, "Input".into(), sequence.clone())
            .unwrap();
        let (saved, _) = schematic_file::checked::encode(sheet.document()).unwrap();
        let doc = schematic_file::decode(&saved).unwrap();
        assert_eq!(
            doc.parts()
                .iter()
                .find(|p| p.label == "Input")
                .unwrap()
                .native_pulse_sequence(),
            Some(&sequence)
        );
    }

    #[test]
    fn refused_and_unchanged_sequence_edits_keep_history_clean() {
        let mut sheet = Sheet::holding(schematic_file::decode(&half_adder()).unwrap());
        let id = sheet.part_called("PSG0").unwrap();
        for rows in [
            vec![],
            vec![(1.0, High)],
            vec![(0.0, High), (-1.0, Low)],
            vec![(0.0, High), (2.0, Low), (1.0, High)],
            vec![(0.0, Low), (f64::INFINITY, High)],
            vec![(0.0, High), (f64::NAN, Low)],
        ] {
            assert!(
                sheet
                    .set_pulse_properties(id, "Rename".into(), rows)
                    .is_err()
            );
        }
        let gate = sheet.document().parts()[0].id;
        assert!(
            sheet
                .set_pulse_properties(gate, "Wrong".into(), vec![(0.0, High)])
                .is_err()
        );
        sheet
            .set_pulse_properties(id, "PSG0".into(), vec![(0.0, Low), (400e-6, High)])
            .unwrap();
        assert!(!sheet.is_modified());
        assert!(!sheet.can_undo());
    }

    #[test]
    fn clock_fields_survive_both_scalar_revisions_and_reject_malformed_data() {
        let examples = Path::new(env!("TIARA_EXAMPLES")).join("MEAS");
        for (file, frequency_hz, after) in [
            ("TC-0500.TSC", 53.0, Low),
            ("TC-0510.TSC", 21.111_11, High),
            ("TC-0530.TSC", 103.0, Low),
            (
                "Digital/Digital circuits/TC-01030400 Flip-flop elements, D flip-flop.TSC",
                53.0,
                Low,
            ),
        ] {
            let bytes = std::fs::read(examples.join(file)).unwrap();
            let source = schematic_file::decode_container(&bytes).unwrap();
            let record = source
                .records
                .iter()
                .find(|r| r.tag == super::CLOCK)
                .unwrap();
            let expected = super::Clock {
                frequency_hz,
                duty: 0.5,
                odd: Low,
                even: High,
                start_seconds: 0.0,
                stop_seconds: 1e8,
                before: Low,
                after,
            };
            assert_eq!(super::decode(record), Ok(Device::Clock(expected)), "{file}");
            let data = &record.data[data_start(record).unwrap()..];
            for end in 0..data.len() {
                assert!(super::clock(record.version, &data[..end]).is_err());
            }
            if record.version == 0x42 {
                for (offset, number) in [
                    (0, 0.0_f64),
                    (9, 1.0),
                    (9, -0.5),
                    (22, -1.0),
                    (31, 0.0),
                    (44, f64::NAN),
                    (53, f64::INFINITY),
                ] {
                    let mut bad = data.to_vec();
                    bad[offset..offset + 8].copy_from_slice(&number.to_le_bytes());
                    assert!(super::clock(record.version, &bad).is_err());
                }
                for offset in [8, 18, 20, 40, 42] {
                    let mut bad = data.to_vec();
                    bad[offset] = 4;
                    assert!(super::clock(record.version, &bad).is_err());
                }
            }
            let document = schematic_file::decode(&bytes).unwrap();
            assert_eq!(schematic_file::encode(&document).unwrap(), bytes);
        }
    }

    #[test]
    fn native_jk_and_latch_storage_require_exact_class_number_and_family() {
        let base = Path::new(env!("TIARA_EXAMPLES")).join("MEAS/Digital/Digital circuits");
        for (file, count) in [
            ("TC-01030500 Flip-Flops.TSC", 2),
            ("TC-01030600 Asynchronous binary counter.TSC", 4),
            ("TC-01030600 Asynchronous counter.TSC", 4),
            ("TC-01030600 Asynchronous decade counter.TSC", 4),
            ("TC-01030700 Synchronous Counter.TSC", 4),
        ] {
            let bytes = std::fs::read(base.join(file)).unwrap();
            let source = schematic_file::decode_container(&bytes).unwrap();
            for (tag, device, count) in [
                (super::JK_FLIP_FLOP_TAG, Device::Sn74ls112, count),
                (
                    super::LATCH_TAG,
                    Device::Sn74100,
                    usize::from(file.starts_with("TC-01030500")),
                ),
            ] {
                let records = source.records.iter().filter(|r| r.tag == tag);
                assert_eq!(records.clone().count(), count);
                for record in records {
                    assert_eq!(super::decode(record).as_ref(), Ok(&device));
                    let at = data_start(record).unwrap();
                    for index in [at + 1, at + 2 + usize::from(record.data[at])] {
                        let mut bad = record.clone();
                        bad.data[index] = b'?';
                        assert!(super::decode(&bad).is_err());
                    }
                    let mut bad = record.clone();
                    bad.tag = super::D_FLIP_FLOP_TAG;
                    assert!(super::decode(&bad).is_err());
                }
            }
            let doc = schematic_file::decode(&bytes).unwrap();
            assert_eq!(schematic_file::encode(&doc).unwrap(), bytes);
        }
    }

    fn nested_records(
        file: &str,
        include: fn(u16, u16) -> bool,
    ) -> Vec<schematic_file::NativeRecord> {
        fn collect(
            records: Vec<schematic_file::NativeRecord>,
            include: fn(u16, u16) -> bool,
            result: &mut Vec<schematic_file::NativeRecord>,
        ) {
            for record in records {
                match record.tag {
                    tag if include(tag, record.version) => result.push(record),
                    schematic_file::MACRO_RECORD_TAG => {
                        if let Some(range) = schematic_file::embedded_range(&record.data).unwrap() {
                            let nested =
                                schematic_file::decode_embedded_container(&record.data[range])
                                    .unwrap();
                            collect(nested.records, include, result);
                        }
                    }
                    _ => {}
                }
            }
        }
        let bytes = std::fs::read(Path::new(env!("TIARA_EXAMPLES")).join(file)).unwrap();
        let source = schematic_file::decode_container(&bytes).unwrap();
        let mut result = Vec::new();
        collect(source.records, include, &mut result);
        let document = schematic_file::decode(&bytes).unwrap();
        assert_eq!(schematic_file::encode(&document).unwrap(), bytes);
        result
    }

    fn nested_storage(file: &str) -> Vec<schematic_file::NativeRecord> {
        nested_records(file, |tag, _| {
            matches!(tag, super::D_FLIP_FLOP_TAG | super::LATCH_TAG)
        })
    }

    #[test]
    fn native_gate_body_edits_only_change_direction_and_mirror_bytes() {
        use crate::schematic_document::Rotation;
        for (file, version, differing) in [
            ("SHFT4.TSC", 0x42, 1),
            (
                "MEAS/Digital/Digital circuits/TC-01030800 Serial or parallel-in shift register.TSC",
                0x44,
                12, // Eight AND gates and four OR gates.
            ),
            (
                "Infineon/Applications/Motor control and drives/Brushed DC motor/motor_brushed_IFX9201SG_ind.tsc",
                0x46,
                7,
            ),
            (
                "Infineon/Applications/Power supplies/Computing POL/IR38060_digital_12Vin_3.3Vo_1454KHz_6A_singleOut_intLDO_integrated_POL_TR_V3.TSC",
                0x46,
                7,
            ),
            (
                "Infineon/Applications/Power supplies/Computing POL/IR3846_digital_12Vin_0.6-5Vo_300-1500KHz_35A_singleOut_intLDO_integrated_POL_TR_V1.TSC",
                0x46,
                5,
            ),
            (
                "Infineon/Applications/Power supplies/Computing POL/TDA38812_Analog_12Vin_0.6-5Vo_600KHz-1000kHz_12A_singleOut_intLDO_integrated_POL.TSC",
                0x46,
                17,
            ),
            ("Design Tool/TLS4120.TSC", 0x47, 5),
        ] {
            let mut count = 0;
            for record in nested_records(file, super::has_gate_header) {
                let (_, start) = super::component_label(record.version, &record.data).unwrap();
                let direction = record.data[start];
                let mirror = record.data[start + 1] != 0;
                let caption = record.data[8];
                let rotation = Rotation::ALL[usize::from(direction)];
                let expected = match rotation {
                    Rotation::Quarter => Rotation::ThreeQuarters,
                    Rotation::ThreeQuarters => Rotation::Quarter,
                    other => other,
                };
                if (expected, mirror) == (Rotation::ALL[usize::from(caption & 3)], caption & 4 != 0)
                {
                    continue;
                }
                count += 1;
                assert_eq!(record.version, version);
                let mut sheet = Sheet::default();
                schematic_file::load_component_record(&mut sheet, &record, 0, None).unwrap();
                let mut part = sheet.document().parts()[0].clone();
                assert_eq!((part.rotation, part.mirrored), (expected, mirror));
                part.rotation = expected.right();
                part.mirrored = !mirror;
                let saved = schematic_file::encode_component_from_template(
                    &record,
                    &part,
                    sheet.document(),
                )
                .unwrap();
                let mut bytes = record.data;
                bytes[start] = (direction + 3) % 4;
                bytes[start + 1] = u8::from(!mirror);
                assert_eq!(saved.data, bytes, "{file}");
            }
            assert_eq!(count, differing, "{file}");
        }
    }

    #[test]
    fn newer_storage_models_keep_their_nested_class_family_and_active_state() {
        use super::DFlipFlop::{Sn74hc74, Sn7474};
        for (file, version, ttl, hc, latch) in [
            (
                "Infineon/Applications/Motor control and drives/Brushed DC motor/motor_brushed_IFX9201SG_ind.tsc",
                0x46,
                1,
                3,
                1,
            ),
            ("Semtech/TS30012-M00QFNR Steady.TSC", 0x47, 0, 9, 0),
            ("Design Tool/TLS4120.TSC", 0x47, 1, 23, 0),
        ] {
            let records = nested_storage(file);
            let mut actual = [0; 3];
            for record in &records {
                assert_eq!(record.version, version);
                let index = match super::decode(record).unwrap() {
                    Device::DFlipFlop(Sn7474) => 0,
                    Device::DFlipFlop(Sn74hc74) => 1,
                    Device::Sn74100 => 2,
                    other => panic!("{other:?}"),
                };
                actual[index] += 1;
                let start = data_start(record).unwrap();
                let family = start + 1 + usize::from(record.data[start]);
                for i in [start + 1, family + 1] {
                    let mut bad = record.clone();
                    bad.data[i] = b'?';
                    assert!(super::decode(&bad).is_err());
                }
                let mut wrong = record.clone();
                wrong.tag = super::NAND2;
                assert_eq!(super::decode(&wrong), Err("unsupported digital gate model"));
                for tag in [super::JK_FLIP_FLOP_TAG, super::CLOCK, super::PULSE] {
                    let mut bad = record.clone();
                    bad.tag = tag;
                    assert_eq!(
                        data_start(&bad),
                        Err("unsupported digital property revision")
                    );
                }
            }
            assert_eq!(actual, [ttl, hc, latch], "{file}");
        }
    }

    #[test]
    fn revision_47_rejects_deactivation_and_truncated_utf16_headers() {
        let records = nested_storage("Semtech/TS30012-M00QFNR Steady.TSC");
        let record = &records[0];
        let (_, body) = super::component_label(record.version, &record.data).unwrap();
        // The 0x47 extension is immediately before the final common flag.
        let flag = body + super::properties::scalar_offset(0x46, &record.data[body..]).unwrap() - 1;
        let start = data_start(record).unwrap();
        let units = super::read_u32(&record.data, flag + 1).unwrap() as usize;
        assert_eq!(flag + 5 + units * 2 + 1, start);
        let expected = Ok(Device::DFlipFlop(super::DFlipFlop::Sn74hc74));
        let mut text = record.clone();
        text.data
            .splice(flag + 1..start - 1, [2, 0, 0, 0, 0x3d, 0xd8, 0x00, 0xde]);
        assert_eq!(super::decode(&text), expected);
        for value in [1, 0x80, 0xff] {
            let mut inactive = text.clone();
            inactive.data[flag] = value;
            assert_eq!(
                super::decode(&inactive),
                Err("deactivated digital component")
            );
        }
        let at = data_start(&text).unwrap();
        let family = at + 1 + usize::from(text.data[at]);
        for len in 0..family + 1 + usize::from(text.data[family]) {
            let mut short = text.clone();
            short.data.truncate(len);
            assert!(super::decode(&short).is_err(), "{len}");
        }
        text.data[flag + 1..flag + 5].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(data_start(&text), Err("invalid digital property header"));
    }

    #[test]
    fn native_d_storage_requires_matching_part_family_and_class() {
        use super::{
            D_FLIP_FLOP_TAG,
            DFlipFlop::{Sn74hc74, Sn74ls74, Sn7474},
        };
        let base = Path::new(env!("TIARA_EXAMPLES"));
        for (file, model, count) in [
            ("SHFT4.TSC", Sn74ls74, 4),
            ("FPGA/counter/Binary_Counter.TSC", Sn7474, 4),
            ("Communication/PSK demodulator.tsc", Sn74hc74, 4),
            (
                "MEAS/Digital/Digital circuits/TC-01030500 Flip-Flops.TSC",
                Sn7474,
                1,
            ),
            (
                "MEAS/Digital/Digital circuits/TC-01030800 Shift Register.TSC",
                Sn74ls74,
                4,
            ),
            (
                "MEAS/Digital/Digital circuits/TC-01030800 Serial or parallel-in shift register.TSC",
                Sn74ls74,
                4,
            ),
        ] {
            let bytes = std::fs::read(base.join(file)).unwrap();
            let source = schematic_file::decode_container(&bytes).unwrap();
            let records = source.records.iter().filter(|r| r.tag == D_FLIP_FLOP_TAG);
            assert_eq!(records.clone().count(), count, "{file}");
            for record in records {
                assert_eq!(super::decode(record), Ok(Device::DFlipFlop(model)));
                let start = data_start(record).unwrap();
                for index in [start + 1, start + 2 + usize::from(record.data[start])] {
                    let mut bad = record.clone();
                    bad.data[index] = b'?';
                    assert!(super::decode(&bad).is_err());
                }
                let mut bad = record.clone();
                bad.tag = super::NAND2;
                assert!(super::decode(&bad).is_err());
            }
            let document = schematic_file::decode(&bytes).unwrap();
            assert_eq!(schematic_file::encode(&document).unwrap(), bytes);
        }
    }

    #[test]
    fn nested_gate_identity_requires_exact_class_number_and_technology() {
        use std::collections::BTreeMap;
        for (file, version, expected) in [
            (
                "Infineon/Applications/Power supplies/Computing POL/IR38060_digital_12Vin_1.0Vo_306KHz_6A_singleOut_intLDO_integrated_POL_AC_V2.TSC",
                0x46,
                [6, 5, 66, 49, 2, 14, 3, 2, 32, 1, 2, 4],
            ),
            (
                "Design Tool/TLS4120.TSC",
                0x47,
                [12, 2, 47, 40, 2, 14, 2, 3, 18, 4, 0, 0],
            ),
        ] {
            let mut numbers = BTreeMap::new();
            for record in nested_records(file, super::has_gate_header) {
                assert_eq!(record.version, version);
                let Device::Gate(model) = super::decode(&record).unwrap() else {
                    panic!()
                };
                let number = model.part_number().unwrap();
                *numbers.entry(number).or_insert(0) += 1;
                let start = data_start(&record).unwrap();
                let family = start + 1 + usize::from(record.data[start]);
                let end = family + 1 + usize::from(record.data[family]);
                let mut wrong = record.clone();
                wrong.tag = if record.tag == super::NAND2 {
                    super::NAND3
                } else {
                    super::NAND2
                };
                assert!(super::decode(&wrong).is_err());
                for technology in ["LS", "TTL", "High Speed CMOS", "High Speed CMOS "] {
                    let mut changed = record.clone();
                    changed.data.splice(
                        family..end,
                        std::iter::once(u8::try_from(technology.len()).unwrap())
                            .chain(technology.bytes()),
                    );
                    let matches = match technology {
                        "LS" => number.starts_with("SN74LS"),
                        "TTL" => number[4..].bytes().all(|b| b.is_ascii_digit()),
                        "High Speed CMOS" => number.starts_with("SN74HC"),
                        _ => false,
                    };
                    assert_eq!(
                        super::decode(&changed).is_ok(),
                        matches,
                        "{number} {technology}"
                    );
                }
                let mut short = record.clone();
                short.data.truncate(end - 1);
                assert!(super::decode(&short).is_err());
                if version == 0x47 {
                    let (_, body) = super::component_label(version, &record.data).unwrap();
                    let flag = body
                        + super::properties::scalar_offset(0x46, &record.data[body..]).unwrap()
                        - 1;
                    let mut inactive = record;
                    inactive.data[flag] = 1;
                    assert_eq!(
                        super::decode(&inactive),
                        Err("deactivated digital component")
                    );
                }
            }
            for (number, count) in [
                "SN74HC00", "SN74HC02", "SN74HC04", "SN74HC08", "SN74HC10", "SN74HC11", "SN74HC20",
                "SN74HC21", "SN74HC32", "SN74HC86", "SN74LS08", "SN7421",
            ]
            .into_iter()
            .zip(expected)
            {
                assert_eq!(
                    numbers.get(number).copied().unwrap_or_default(),
                    count,
                    "{file} {number}"
                );
            }
        }
        let records = nested_records("SHFT4.TSC", super::has_gate_header);
        assert_eq!(records.len(), 1);
        assert_eq!(
            super::decode(&records[0]),
            Ok(Device::Gate(GateModel::Sn74ls04))
        );
    }

    #[test]
    fn native_gate_models_require_the_class_name_and_family_to_agree() {
        let examples = Path::new(env!("TIARA_EXAMPLES")).join("MEAS");
        for (file, tag, model, number) in [
            (
                "Digital/Digital circuits/TC-01030000 Logic Gates.TSC",
                super::XOR,
                GateModel::Sn7486,
                1,
            ),
            (
                "Digital/Digital circuits/TC-01030100 2-bit Binary comparator.TSC",
                super::XOR,
                GateModel::Sn7486,
                2,
            ),
            (
                "Digital/Digital circuits/TC-01030200 Full adder.TSC",
                super::XOR,
                GateModel::Sn7486,
                4,
            ),
            (
                "Digital/Digital circuits/TC-01030300 Multiplexer.TSC",
                super::NAND4,
                GateModel::Sn7420,
                5,
            ),
            (
                "Digital/Digital circuits/TC-01030700 Synchronous Counter.TSC",
                super::AND4,
                GateModel::Cmos4082,
                1,
            ),
            (
                "Digital/Digital circuits/TC-01030500 Flip-Flops.TSC",
                super::NAND2,
                GateModel::Sn74ls00,
                2,
            ),
            ("TC-0500.TSC", super::NAND2, GateModel::Sn7400, 7),
            ("TC-0500.TSC", super::NAND3, GateModel::Sn7410, 3),
            ("TC-0530.TSC", super::AND3, GateModel::Sn7411, 2),
            (
                "Digital/Digital circuits/TC-01030300 Demultiplexer.TSC",
                super::NAND3,
                GateModel::Sn7410,
                4,
            ),
        ] {
            let bytes = std::fs::read(examples.join(file)).unwrap();
            let source = schematic_file::decode_container(&bytes).unwrap();
            let records = source.records.iter().filter(|r| r.tag == tag);
            assert_eq!(records.clone().count(), number);
            for record in records {
                assert_eq!(super::decode(record), Ok(Device::Gate(model)));
                let mut mismatch = record.clone();
                let start = data_start(record).unwrap();
                let family = start + 2 + usize::from(record.data[start]);
                mismatch.data[family] = b'?';
                assert!(super::decode(&mismatch).is_err());
                mismatch = record.clone();
                mismatch.tag = super::NOR2;
                assert!(super::decode(&mismatch).is_err());
                if model == GateModel::Sn7400 {
                    // SN7402 is specified in 74190.CIR. Construct a matching
                    // two-input record since the native NOR sample is CMOS.
                    let at = data_start(&mismatch).unwrap();
                    mismatch.data[at + 1..at + 7].copy_from_slice(b"SN7402");
                    assert_eq!(
                        super::decode(&mismatch),
                        Ok(Device::Gate(GateModel::Sn7402))
                    );
                    mismatch.data[at + 9..at + 12].copy_from_slice(b"LS ");
                    assert!(super::decode(&mismatch).is_err());
                }
            }
            let sheet = schematic_file::decode(&bytes).unwrap();
            assert_eq!(schematic_file::encode(&sheet).unwrap(), bytes);
        }
    }

    #[test]
    fn installed_gate_symbols_have_a_unique_output_and_test_points_have_one_pin() {
        let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
            return;
        };
        let mut library = crate::symbol_library::SymbolLibrary::at(Some(home.into()));
        for (tag, count) in [
            (super::NAND2, 3),
            (super::NOR2, 3),
            (super::AND3, 4),
            (super::NAND3, 4),
            (super::NAND4, 5),
            (super::XOR, 3),
            (super::AND4, 5),
            (crate::stock_components::TEST_POINT_TAG, 1),
        ] {
            let symbol = crate::symbol_library::stock_symbol_for_native_tag(tag).unwrap();
            let pins = library.pins_of(&symbol);
            assert_eq!(pins.len(), count, "{symbol:?}");
            if count > 1 {
                let facings = pins.iter().map(|pin| pin.facing).collect::<Vec<_>>();
                assert!(
                    crate::logic_gate::output_pin(&facings).is_some(),
                    "{symbol:?}"
                );
            }
        }
    }

    #[test]
    fn native_half_adder_recovers_sources_and_ttl_models_without_symbol_libraries() {
        let document =
            schematic_file::read(&Path::new(env!("TIARA_EXAMPLES")).join("HALF_ADD.TSC")).unwrap();
        let data = devices(&document).unwrap();
        assert_eq!(data.len(), 6);
        for (model, expected) in [
            (GateModel::Sn7404, 1),
            (GateModel::Sn7408, 2),
            (GateModel::Sn7432, 1),
        ] {
            assert_eq!(
                data.values()
                    .filter(|item| **item == Device::Gate(model))
                    .count(),
                expected
            );
        }
        let input = |name| {
            document
                .parts()
                .iter()
                .find(|p| p.label == name)
                .unwrap()
                .id
        };
        assert_eq!(
            data[&input("PSG0")],
            single_run(vec![(0.0, Low), (400e-6, High)])
        );
        assert_eq!(
            data[&input("PSG1")],
            single_run(vec![(0.0, Low), (200e-6, High), (600e-6, Low)])
        );
    }

    #[test]
    fn native_four_level_sequences_preserve_raw_codes_and_reject_unknown_states() {
        for file in ["HALF_ADD.TSC", "1st Steps/HALF_ADD.TSC"] {
            let path = Path::new(env!("TIARA_EXAMPLES")).to_path_buf().join(file);
            let mut container =
                schematic_file::decode_container(&std::fs::read(path).unwrap()).unwrap();
            let index = container
                .records
                .iter()
                .position(|record| record.tag == super::PULSE)
                .unwrap();
            let record = &mut container.records[index];
            let start = data_start(record).unwrap();
            let first = start
                + pulse(record.version, &record.data[start..])
                    .unwrap()
                    .count_at
                + 12;
            record.data[first] = 2;
            record.data[first + 9] = 3;
            let Device::Pulse(mut sequence) = super::decode(record).unwrap() else {
                panic!("missing pulse")
            };
            assert_eq!(sequence.rows[0].1, DontCare);
            assert_eq!(sequence.rows[1].1, HighImpedance);
            sequence.rows[0].1 = HighImpedance;
            sequence.rows[1].1 = DontCare;
            super::write_sequence(record, &sequence).unwrap();
            assert_eq!((record.data[first], record.data[first + 9]), (3, 2));
            assert_eq!(super::decode(record).unwrap(), Device::Pulse(sequence));
            record.data[first] = 0xfe;
            let bytes = schematic_file::encode_container(&container).unwrap();
            let document = schematic_file::decode(&bytes).unwrap();
            assert!(
                document
                    .parts()
                    .iter()
                    .any(|part| part.native_pulse_error() == Some("unknown digital pulse state"))
            );
            assert_eq!(schematic_file::encode(&document).unwrap(), bytes);
        }
    }

    #[test]
    fn invalid_pulse_tables_are_rejected_before_publication() {
        let mut table = 1e-6_f64.to_le_bytes().to_vec();
        table.extend([0, 1, 0, 0, 0, 0]);
        table.extend(2_u32.to_le_bytes());
        for (time, state) in [(0.0_f64, 0), (1.0, 1)] {
            table.extend(time.to_le_bytes());
            table.push(state);
        }
        table.push(0);
        table.extend(5.0_f64.to_le_bytes());
        assert_eq!(pulse(0x42, &table).unwrap().sequence.rows.len(), 2);
        for end in 0..table.len() {
            assert!(pulse(0x42, &table[..end]).is_err());
        }
        // Both flag values occur in revision 0x42, e.g. HALF_ADD and
        // HDL/VHDL/Fsm/74190 fsm. Only the next byte selects inline mode.
        table[8] = 1;
        assert_eq!(pulse(0x42, &table).unwrap().sequence.rows.len(), 2);
        for (offset, byte) in [(8, 2), (9, 0), (9, 2), (14, 255), (26, 4), (35, 255)] {
            let mut invalid = table.clone();
            invalid[offset] = byte;
            assert!(pulse(0x42, &invalid).is_err());
        }
        for invalid in [-1.0, f64::INFINITY, f64::NAN] {
            table[27..35].copy_from_slice(&invalid.to_le_bytes());
            assert!(pulse(0x42, &table).is_err());
        }
    }

    #[test]
    fn supply_voltage_requires_a_positive_literal_and_complete_suffix() {
        for (file, version, volts) in [
            ("HALFAVCC.TSC", 0x42, 12.0),
            ("BUS1.TSC", 0x42, 5.0),
            ("Multimedia/Garage Simulation.TSC", 0x44, 10.0),
            (
                "Microcontrollers/TI Tiva/tm4c boost converter.TSC",
                0x45,
                3.3,
            ),
        ] {
            let records = nested_records(file, |tag, _| tag == super::DIGITAL_SUPPLY);
            assert_eq!(records.len(), 1);
            let record = &records[0];
            assert_eq!(record.version, version);
            assert_eq!(super::decode(record), Ok(Device::DigitalSupply { volts }));
            let at = data_start(record).unwrap();
            for value in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
                let mut bad = record.clone();
                bad.data[at..at + 8].copy_from_slice(&value.to_le_bytes());
                assert!(super::decode(&bad).is_err());
            }
            if version != 0x42 {
                let mut mismatch = record.clone();
                mismatch.data[at + 10] = b'9';
                assert!(super::decode(&mismatch).is_err());
            }
            let mut short = record.clone();
            short.data.pop();
            assert!(super::decode(&short).is_err());
        }
    }

    #[test]
    fn fixed_high_accepts_only_verified_revisions_and_valid_scalars() {
        for (file, version, count) in [
            ("Texas Instruments/DAC/DAC8831_Settling_Time.TSC", 0x39, 1),
            ("Logic IC/4510.TSC", 0x41, 1),
            ("SHFT4.TSC", 0x42, 1),
            ("Multimedia/Piece Count.tsc", 0x44, 6),
            ("Multimedia/DISPKEY_com_an.TSC", 0x45, 2),
            ("FPGA/counter/Binary_Counter.TSC", 0x46, 1),
            ("Semtech/TS30012-M00QFNR AC.TSC", 0x47, 2),
        ] {
            let records = nested_records(file, |tag, _| tag == super::DIGITAL_HIGH);
            assert_eq!(records.len(), count, "{file}");
            for record in records {
                assert_eq!(record.version, version);
                assert_eq!(super::decode(&record), Ok(Device::DigitalHigh));
                let at = data_start(&record).unwrap();
                let (_, body) = super::component_label(record.version, &record.data).unwrap();
                for (offset, byte) in [(body, 4), (body + 1, 2), (record.data.len() - 1, 1)] {
                    let mut bad = record.clone();
                    bad.data[offset] = byte;
                    assert!(super::decode(&bad).is_err());
                }
                for volts in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
                    let mut bad = record.clone();
                    bad.data[at..at + 8].copy_from_slice(&volts.to_le_bytes());
                    assert!(super::decode(&bad).is_err());
                }
                if version >= 0x44 {
                    let mut bad = record.clone();
                    bad.data[at + 10] = b'8';
                    assert!(super::decode(&bad).is_err());
                }
                if version == 0x47 {
                    let flag = body
                        + super::properties::scalar_offset(0x46, &record.data[body..]).unwrap()
                        - 1;
                    let mut bad = record.clone();
                    bad.data[flag] = 1;
                    assert_eq!(super::decode(&bad), Err("deactivated digital component"));
                }
                let mut bad = record;
                bad.version = 0x43;
                assert_eq!(
                    super::decode(&bad),
                    Err("unsupported digital property revision")
                );
            }
        }
    }

    #[test]
    fn single_pin_stimuli_keep_their_property_envelope_across_row_edits() {
        for (file, version, pulses, clocks, indicators) in [
            ("Logic IC/4510.TSC", 0x41, 2, 1, 0),
            ("BUS1.TSC", 0x42, 1, 1, 0),
            ("ERCDEMO.TSC", 0x42, 0, 1, 1),
            ("HDL/Verilog/verilog_counter.TSC", 0x43, 1, 1, 0),
            ("Logic IC/4060.TSC", 0x44, 1, 1, 0),
            ("Multimedia/Piece Count.tsc", 0x44, 0, 2, 11),
            ("HDL/SystemC/32bit/sc_counter.TSC", 0x45, 1, 1, 0),
            ("FPGA/counter/Binary_Counter.TSC", 0x46, 1, 1, 5),
            ("Semtech/TS30012-M00QFNR AC.TSC", 0x47, 1, 0, 0),
        ] {
            let records = nested_records(file, |tag, _| {
                matches!(
                    tag,
                    super::SINGLE_PULSE | super::SINGLE_CLOCK | super::LOGIC_INDICATOR
                )
            });
            let mut counts = [0; 3];
            for record in records {
                assert_eq!(record.version, version);
                let mut damaged = record.clone();
                damaged.data.pop();
                assert!(super::decode(&damaged).is_err());
                match super::decode(&record).unwrap() {
                    Device::Pulse(_) => {
                        counts[0] += 1;
                        check_row_edit(&record);
                    }
                    Device::Clock(clock) => {
                        counts[1] += 1;
                        assert!(clock.frequency_hz > 0.0);
                    }
                    Device::LogicIndicator => counts[2] += 1,
                    other => panic!("{file}: {other:?}"),
                }
            }
            assert_eq!(counts, [pulses, clocks, indicators], "{file}");
        }
    }

    fn check_row_edit(record: &schematic_file::NativeRecord) {
        let start = data_start(record).unwrap();
        let (data, reference) = super::source_data(record, start).unwrap();
        let original = pulse(record.version, data).unwrap();
        let at = start + original.count_at;
        let end = at + 4 + original.sequence.rows.len() * 9;
        let mut edited = record.clone();
        let sequence = PulseSequence {
            rows: vec![(0.0, Low), (0.5, High), (1.0, Low)],
            repeat_from: 1,
        };
        super::write_sequence(&mut edited, &sequence).unwrap();
        assert_eq!(edited.data[..at - 4], record.data[..at - 4]);
        assert_eq!(
            edited.data[at + 4 + sequence.rows.len() * 9..],
            record.data[end..]
        );
        assert_eq!(
            super::decode(&edited),
            Ok(Device::pulse(sequence, reference))
        );
    }

    #[test]
    fn one_pin_references_are_counted_and_preserved_on_native_pulse_edits() {
        for (file, name, pulses, clocks) in [
            ("Communication/FM Demodulator.tsc", "GND", 1, 0),
            ("Design Tool/TLS4120.TSC", "Gnd", 1, 0),
            (
                "Infineon/Applications/Power supplies/Computing POL/IR38060_digital_12Vin_1.0Vo_306KHz_6A_singleOut_intLDO_integrated_POL_AC_V2.TSC",
                "GND",
                12,
                1,
            ),
            (
                "Infineon/Applications/Power supplies/Computing POL/IR3823A_EVAL_3823A_12Vin_1.2_600KHz_3A_singleOut_intLDO_integrated_POL_TR_V1.3.TSC",
                "DGND",
                7,
                0,
            ),
        ] {
            let records = nested_records(file, |tag, _| {
                matches!(tag, super::SINGLE_PULSE | super::SINGLE_CLOCK)
            });
            let mut counts = [0; 2];
            for record in records {
                let model = super::decode(&record).unwrap();
                let Some(reference) = model.reference() else {
                    continue;
                };
                assert_eq!(reference.name(), name);
                match model {
                    Device::ReferencedPulse(..) => {
                        check_row_edit(&record);
                        counts[0] += 1;
                    }
                    Device::ReferencedClock(..) => counts[1] += 1,
                    other => panic!("{other:?}"),
                }
                let end = record.data.len();
                let flag = end - name.len() - 3;
                for (offset, byte) in [(flag, 1), (flag + 1, 0), (flag + 2, b'?'), (end - 1, b'X')]
                {
                    let mut bad = record.clone();
                    bad.data[offset] = byte;
                    assert!(super::decode(&bad).is_err());
                }
            }
            assert_eq!(counts, [pulses, clocks], "{file}");
        }
    }

    #[test]
    fn editing_a_named_pulse_preserves_its_reference_across_undo_and_save() {
        let path = Path::new(env!("TIARA_EXAMPLES")).join("Communication/FM Demodulator.tsc");
        let bytes = std::fs::read(path).unwrap();
        let mut outer = Sheet::holding(schematic_file::decode(&bytes).unwrap());
        let (host, body) = outer
            .document()
            .parts()
            .iter()
            .find_map(|p| {
                let body = outer.document().macro_body(p.id)?;
                body.parts()
                    .iter()
                    .any(|part| part.native_pulse_sequence().is_some())
                    .then_some((p.id, body))
            })
            .unwrap();
        let mut sheet = Sheet::holding(body.clone());
        let id = sheet
            .document()
            .parts()
            .iter()
            .find(|p| p.native_pulse_sequence().is_some())
            .unwrap()
            .id;
        let sequence = PulseSequence {
            rows: vec![(0.0, High), (1e-6, Low), (2e-6, High)],
            repeat_from: 2,
        };
        sheet
            .set_pulse_sequence(id, "Input".into(), sequence.clone())
            .unwrap();
        let check = |doc: &crate::schematic_document::Document| {
            let part = doc.parts().iter().find(|p| p.id == id).unwrap();
            assert_eq!(part.native_pulse_sequence(), Some(&sequence));
            let (_, binding) = doc.digital_binding(part).unwrap();
            let crate::schematic_document::DigitalModel::Device(device) = binding.model else {
                panic!()
            };
            assert_eq!(device.reference().unwrap().name(), "GND");
        };
        check(sheet.document());
        assert!(outer.set_macro_body(host, sheet.project_document()));
        let (saved, _) = schematic_file::checked::encode(outer.document()).unwrap();
        check(
            schematic_file::decode(&saved)
                .unwrap()
                .macro_body(host)
                .unwrap(),
        );
        outer.undo();
        assert_eq!(schematic_file::encode(outer.document()).unwrap(), bytes);
        outer.redo();
        check(outer.document().macro_body(host).unwrap());
    }

    #[test]
    fn high_low_switch_state_is_inverted_and_voltage_expressions_must_agree() {
        for (name, version) in [
            ("Microcontrollers/Flowchart/3f_2221_comparedemo.TSC", 0x41),
            ("HDL/VHDL/ram.TSC", 0x42),
            ("Multimedia/Piece Count.tsc", 0x44),
            ("Microcontrollers/TI Sitara/sitara gpio int.TSC", 0x45),
            ("FPGA/Half_Adder.TSC", 0x46),
            ("Microcontrollers/ESP32/esp32c3_digitalread.TSC", 0x47),
        ] {
            let records = nested_records(name, |tag, _| tag == super::HIGH_LOW_SWITCH);
            assert!(!records.is_empty(), "{name}");
            for mut record in records {
                assert_eq!(record.version, version);
                let at = data_start(&record).unwrap();
                for (stored, high) in [(0, true), (1, false)] {
                    record.data[at] = stored;
                    assert_eq!(
                        super::decode(&record),
                        Ok(Device::HighLowSwitch(super::HighLowSwitch {
                            high,
                            high_volts: 5.0,
                            low_volts: 0.0
                        })),
                        "{name}"
                    );
                }
                let low = at + if version >= 0x44 { 14 } else { 10 };
                for index in [
                    at,
                    at + 1,
                    low,
                    record.data.len() - 3,
                    record.data.len() - 1,
                ] {
                    let mut bad = record.clone();
                    bad.data[index] = 2;
                    assert!(super::decode(&bad).is_err());
                }
                let mut changed = record.clone();
                changed.data[low + 1..low + 9].copy_from_slice(&1.0_f64.to_le_bytes());
                if version >= 0x44 {
                    assert!(super::decode(&changed).is_err());
                    changed.data[low + 11] = b'1';
                }
                assert_eq!(
                    super::decode(&changed),
                    Ok(Device::HighLowSwitch(super::HighLowSwitch {
                        high: false,
                        high_volts: 5.0,
                        low_volts: 1.0
                    }))
                );
                for number in [0.0, -1.0, f64::INFINITY, f64::NAN] {
                    let mut bad = record.clone();
                    bad.data[at + 2..at + 10].copy_from_slice(&number.to_le_bytes());
                    assert!(super::decode(&bad).is_err());
                }
                for end in at..record.data.len() {
                    let mut bad = record.clone();
                    bad.data.truncate(end);
                    assert!(super::decode(&bad).is_err());
                }
                record.version = 0x43;
                assert!(super::decode(&record).is_err());
            }
        }
    }

    #[test]
    fn alternate_indicator_accepts_verified_revisions_and_options_only() {
        for (name, version, options) in [
            ("CNT4ASY.TSC", 0x42, vec![false; 3]),
            ("HDL/VHDL/FlipFlops/vhd_dffpc.TSC", 0x44, vec![true]),
            (
                "HDL/SystemC/32bit/Half adder SystemC interactive.TSC",
                0x45,
                vec![false; 2],
            ),
            ("FPGA/Half_Adder.TSC", 0x46, vec![false, true]),
            (
                "Microcontrollers/ESP32/esp32c3_digitalread.TSC",
                0x47,
                vec![true],
            ),
        ] {
            let records = nested_records(name, |tag, _| tag == super::LOGIC_INDICATOR_2);
            assert_eq!(records.len(), options.len(), "{name}");
            for (record, option) in records.into_iter().zip(options) {
                assert_eq!(record.version, version);
                assert_eq!(
                    super::decode(&record),
                    Ok(Device::LogicIndicator2 { option })
                );
                let at = data_start(&record).unwrap();
                for offset in 0..8 {
                    let mut bad = record.clone();
                    bad.data[at + offset] = 2;
                    assert!(super::decode(&bad).is_err());
                }
                let mut bad = record;
                bad.version = 0x43;
                assert!(super::decode(&bad).is_err());
            }
        }
    }

    #[test]
    fn unverified_indicator_options_stay_unavailable() {
        let records = nested_records(
            "Multimedia/Hex Keypad and 7 Segment Display2 (MEM7DISP).TSC",
            |tag, _| tag == super::LOGIC_INDICATOR,
        );
        assert_eq!(records.len(), 4);
        for record in records {
            assert!(super::decode(&record).is_err());
        }
    }

    #[test]
    fn coincident_pulse_rows_survive_native_edits_and_undo() {
        for name in ["ad7400.TSC", "ad7401.TSC"] {
            let path = Path::new(env!("TIARA_EXAMPLES"))
                .join("AD DA Converters/Sigma Delta")
                .join(name);
            let bytes = std::fs::read(path).unwrap();
            let mut sheet = Sheet::holding(schematic_file::decode(&bytes).unwrap());
            let part = sheet
                .document()
                .parts()
                .iter()
                .find(|p| p.native_pulse_sequence().is_some())
                .unwrap();
            let id = part.id;
            let mut sequence = PulseSequence {
                rows: vec![(0.0, High), (1e-8, Low), (1e-8, High)],
                repeat_from: 0,
            };
            assert_eq!(part.native_pulse_sequence(), Some(&sequence));
            for (time, repeat_from) in [(9e-9, 0), (1e-8, 1)] {
                let mut invalid = sequence.clone();
                invalid.repeat_from = repeat_from;
                invalid.rows[2].0 = time;
                assert!(
                    sheet
                        .set_pulse_sequence(id, "Input".into(), invalid)
                        .is_err()
                );
            }
            sequence.rows[2].1 = HighImpedance;
            sheet
                .set_pulse_sequence(id, "Input".into(), sequence.clone())
                .unwrap();
            let (saved, _) = schematic_file::checked::encode(sheet.document()).unwrap();
            let reopened = schematic_file::decode(&saved).unwrap();
            assert_eq!(
                reopened
                    .parts()
                    .iter()
                    .find_map(|p| p.native_pulse_sequence()),
                Some(&sequence)
            );
            sheet.undo();
            assert_eq!(schematic_file::encode(sheet.document()).unwrap(), bytes);
        }
    }

    #[test]
    fn fpga_counter_validates_one_pin_sources_and_preserves_pulse_edits() {
        let path = Path::new(env!("TIARA_EXAMPLES")).join("FPGA/counter/Binary_Counter.TSC");
        let bytes = std::fs::read(path).unwrap();
        let container = schematic_file::decode_container(&bytes).unwrap();
        let rows = vec![(0.0, Low), (100.0 * 1e-9, High)];
        let mut counts = [0; 4];
        for record in container
            .records
            .iter()
            .filter(|r| super::single_terminal(r.tag))
        {
            let model = super::decode(record).unwrap();
            let index = match record.tag {
                super::SINGLE_CLOCK => {
                    let Device::Clock(clock) = model else {
                        panic!()
                    };
                    assert_eq!((clock.frequency_hz, clock.duty), (1.0, 0.5));
                    assert_eq!((clock.odd, clock.even), (Low, High));
                    0
                }
                super::SINGLE_PULSE => {
                    assert_eq!(model, single_run(rows.clone()));
                    1
                }
                super::DIGITAL_HIGH => {
                    assert_eq!(model, Device::DigitalHigh);
                    2
                }
                super::LOGIC_INDICATOR => {
                    assert_eq!(model, Device::LogicIndicator);
                    3
                }
                _ => unreachable!(),
            };
            counts[index] += 1;
            let mut bad = record.clone();
            bad.version = 0x47;
            assert!(super::decode(&bad).is_err());
            bad.version = record.version;
            bad.data.pop();
            assert!(super::decode(&bad).is_err());
            let mut bad = record.clone();
            let at = data_start(record).unwrap();
            bad.data[at..at + 8].copy_from_slice(&f64::NAN.to_le_bytes());
            assert!(super::decode(&bad).is_err());
        }
        assert_eq!(counts, [1, 1, 1, 5]);
        let mut sheet = Sheet::holding(schematic_file::decode(&bytes).unwrap());
        assert_eq!(schematic_file::encode(sheet.document()).unwrap(), bytes);
        let source = sheet
            .document()
            .parts()
            .iter()
            .find(|p| p.native_pulse_sequence().is_some())
            .unwrap();
        let id = source.id;
        let mut edited = source.native_pulse_sequence().unwrap().clone();
        edited.rows.push((1.25, Low));
        sheet
            .set_pulse_sequence(id, "Reset".into(), edited.clone())
            .unwrap();
        let (saved, _) = schematic_file::checked::encode(sheet.document()).unwrap();
        let reopened = schematic_file::decode(&saved).unwrap();
        assert_eq!(devices(&reopened).unwrap()[&id], Device::Pulse(edited));
    }
}
