use std::fmt;

const HEADER_BORDER: &str =
    "#***********************************************************************************";
const HEADER_FILL: &str = "#*";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintTarget {
    XilinxUcf,
    XilinxXdc,
    IntelQsf,
}

impl ConstraintTarget {
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::XilinxUcf => ".ucf",
            Self::XilinxXdc => ".xdc",
            Self::IntelQsf => ".qsf",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FpgaVendor {
    Xilinx,
    Intel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PinGroupKind {
    #[default]
    General,
    Clock,
    UsbHidPs2,
    IntelSchmittTrigger,
    Arduino,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FpgaPin {
    pub name: String,
    pub location: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FpgaPinGroup {
    pub name: String,
    pub kind: PinGroupKind,
    pub ucf_pullup: bool,
    pub pins: Vec<FpgaPin>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FpgaDevice {
    pub id: u32,
    pub name: String,
    pub vendor: FpgaVendor,
    pub pin_groups: Vec<FpgaPinGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinMapping {
    pub device_id: u32,
    pub group_index: usize,
    pub pin_index: usize,
    pub port_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstraintGenerationError {
    MissingDevice(u32),
    WrongVendor {
        device: String,
        expected: FpgaVendor,
    },
    MixedDevices {
        first: u32,
        other: u32,
    },
    InvalidPinIndex {
        group: String,
        index: usize,
    },
}

impl fmt::Display for ConstraintGenerationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingDevice(id) => write!(formatter, "FPGA device {id} was not found."),
            Self::WrongVendor { device, expected } => {
                let vendor = match expected {
                    FpgaVendor::Xilinx => "Xilinx",
                    FpgaVendor::Intel => "Intel Quartus",
                };
                write!(
                    formatter,
                    "Device {device} cannot be exported for {vendor}."
                )
            }
            Self::MixedDevices { first, other } => write!(
                formatter,
                "Constraint pins belong to different devices: {first} and {other}."
            ),
            Self::InvalidPinIndex { group, index } => {
                write!(formatter, "Pin index {index} is invalid for group {group}.")
            }
        }
    }
}

impl std::error::Error for ConstraintGenerationError {}

/// Ports Ghidra function `FUN_01561f80` at `0x01561F80`.
///
/// Selector zero maps to Xilinx UCF, selector one to Xilinx XDC, and selector
/// two to Intel QSF. The formatter emits the recovered TINA banner, then visits
/// device pin groups in device order. Within a group, it preserves mapping
/// order. Mappings for a group index that the device does not define are
/// skipped. UCF quotes port and pin names. XDC and QSF receive the already
/// normalized VHDL port names without another escaping layer, matching the
/// recovered direct substitutions. Each group is followed by two blank lines,
/// including groups without mappings.
///
/// Rust's `format!` and `Vec<String>` were selected for these fixed line forms.
/// Askama 0.16 and Upon 0.11 were evaluated and rejected: a template engine
/// would add parsing or derive infrastructure, and its general-purpose escaping
/// would not match the three target-specific direct-substitution rules.
///
/// # Errors
///
/// Returns an error for missing device data, a target/vendor mismatch, mappings
/// from different devices, or an in-range group with an invalid pin index. An
/// empty mapping list returns only the banner and does not require device data.
pub fn generate_fpga_constraints(
    target: ConstraintTarget,
    device: Option<&FpgaDevice>,
    mappings: &[PinMapping],
) -> Result<Vec<String>, ConstraintGenerationError> {
    let mut lines = banner();
    let Some(first_mapping) = mappings.first() else {
        return Ok(lines);
    };
    let device = device.ok_or(ConstraintGenerationError::MissingDevice(
        first_mapping.device_id,
    ))?;
    validate_device(target, device, mappings)?;

    for (group_index, group) in device.pin_groups.iter().enumerate() {
        lines.push(format!("#* {}", group.name));
        for mapping in mappings
            .iter()
            .filter(|mapping| mapping.group_index == group_index)
        {
            let pin = group.pins.get(mapping.pin_index).ok_or_else(|| {
                ConstraintGenerationError::InvalidPinIndex {
                    group: group.name.clone(),
                    index: mapping.pin_index,
                }
            })?;
            append_mapping(&mut lines, target, group, pin, &mapping.port_name);
        }
        lines.push(String::new());
        lines.push(String::new());
    }
    Ok(lines)
}

fn banner() -> Vec<String> {
    vec![
        HEADER_BORDER.to_owned(),
        HEADER_FILL.to_owned(),
        "#* Generated by TINA".to_owned(),
        HEADER_FILL.to_owned(),
        HEADER_BORDER.to_owned(),
        String::new(),
        String::new(),
    ]
}

fn validate_device(
    target: ConstraintTarget,
    device: &FpgaDevice,
    mappings: &[PinMapping],
) -> Result<(), ConstraintGenerationError> {
    let expected = match target {
        ConstraintTarget::XilinxUcf | ConstraintTarget::XilinxXdc => FpgaVendor::Xilinx,
        ConstraintTarget::IntelQsf => FpgaVendor::Intel,
    };
    if device.vendor != expected {
        return Err(ConstraintGenerationError::WrongVendor {
            device: device.name.clone(),
            expected,
        });
    }
    if device.id != mappings[0].device_id {
        return Err(ConstraintGenerationError::MissingDevice(
            mappings[0].device_id,
        ));
    }
    if let Some(mapping) = mappings
        .iter()
        .find(|mapping| mapping.device_id != device.id)
    {
        return Err(ConstraintGenerationError::MixedDevices {
            first: device.id,
            other: mapping.device_id,
        });
    }
    Ok(())
}

fn append_mapping(
    lines: &mut Vec<String>,
    target: ConstraintTarget,
    group: &FpgaPinGroup,
    pin: &FpgaPin,
    port_name: &str,
) {
    match target {
        ConstraintTarget::XilinxUcf => {
            lines.push(format!("NET \"{port_name}\" LOC = \"{}\";", pin.location));
            if group.ucf_pullup {
                lines.push(format!("NET \"{port_name}\" PULLUP;"));
            }
        }
        ConstraintTarget::XilinxXdc => {
            lines.push(format!(
                "set_property PACKAGE_PIN {} [get_ports {port_name}]",
                pin.location
            ));
            lines.push(format!(
                "set_property IOSTANDARD LVCMOS33 [get_ports {port_name}]"
            ));
            if group.kind == PinGroupKind::Clock {
                lines.push(format!(
                    "create_clock -add -name sys_clk_pin -period 10.00 -waveform {{0 5}} [get_ports {port_name}]"
                ));
            }
            if group.kind == PinGroupKind::UsbHidPs2 {
                lines.push(format!("set_property PULLUP true [get_ports {port_name}]"));
            }
        }
        ConstraintTarget::IntelQsf => {
            lines.push(format!(
                "set_location_assignment {} -to {port_name}",
                pin.location
            ));
            let standard = if group.kind == PinGroupKind::IntelSchmittTrigger
                || (group.kind == PinGroupKind::Arduino && pin.name == "ARDUINO_RESET_N")
            {
                "3.3 V SCHMITT TRIGGER"
            } else {
                "3.3-V LVTTL"
            };
            lines.push(format!(
                "set_instance_assignment -name IO_STANDARD \"{standard}\" -to {port_name}"
            ));
        }
    }
}

#[cfg(test)]
#[path = "fpga_constraints_tests.rs"]
mod fpga_constraints_tests;

impl ConstraintTarget {
    /// Recovers a target from the code the caller passes.
    ///
    /// Part of Ghidra function `FUN_01c9b4f0` at `0x01C9B4F0`.
    ///
    /// Only two codes are named; everything else falls to the oldest of the
    /// three formats, so an unrecognised target still produces a constraints
    /// file rather than none.
    #[must_use]
    pub const fn from_code(code: i32) -> Self {
        match code {
            1 => Self::XilinxXdc,
            2 => Self::IntelQsf,
            _ => Self::XilinxUcf,
        }
    }

    /// The save dialog's filter for this target.
    ///
    /// Part of Ghidra function `FUN_01c9b4f0` at `0x01C9B4F0`.
    #[must_use]
    pub const fn dialog_filter(self) -> &'static str {
        match self {
            Self::XilinxUcf => "UCF File|*.ucf",
            Self::XilinxXdc => "XDC File|*.xdc",
            Self::IntelQsf => "QSF File|*.qsf",
        }
    }
}

/// The directory, under the installation, holding the shipped VHDL packages.
pub const VHDL_PACKAGE_DIRECTORY: &str = r"VHDL\Packages";

/// The package the export adds when the design needs it.
pub const FPGA_LIBRARY_PACKAGE: &str = r"\tina_lib2_fpga.vhd";

/// Reported when the circuit cannot be turned into VHDL at all.
pub const CANNOT_CONVERT_MESSAGE: &str = "Can't convert to VHDL!";

/// The capability the export asks about before it starts.
pub const FPGA_CAPABILITY: u8 = 13;

/// Why an export did not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportRefusal {
    /// The installation does not allow this export.
    NotPermitted,
    /// The circuit cannot be expressed as VHDL.
    NotConvertible,
    /// The user closed the save dialog.
    Cancelled,
}

/// What driving one FPGA export needs from the application.
pub trait FpgaExportHost {
    /// Whether the installation allows the export, asked once and cached by
    /// the recovered code.
    fn export_permitted(&mut self, capability: u8) -> bool;

    /// Whether the open circuit can be turned into VHDL.
    fn circuit_convertible(&mut self) -> bool;

    /// Reports a refusal to the user.
    fn report(&mut self, message: &str);

    /// Makes the working directory the export builds in.
    fn begin_working_directory(&mut self) -> String;

    /// Builds the VHDL for the circuit and hands back the package files it
    /// referred to, in the order it found them.
    fn generate_vhdl(&mut self, target: ConstraintTarget) -> Vec<String>;

    /// Whether the design needs the shipped FPGA library package.
    fn needs_library_package(&mut self) -> bool;

    /// Adds one package file to the export.
    fn add_package(&mut self, path: &str, index: Option<usize>);

    /// The installation's own directory.
    fn installation_directory(&mut self) -> String;

    /// The name the exporter proposes.
    fn proposed_name(&mut self) -> String;

    /// Seeds the save dialog's file name.
    fn seed_dialog_name(&mut self, name: &str);

    /// Shows the save dialog under one description and filter, returning what
    /// the user chose.
    fn ask_for_path(&mut self, filter: &str) -> Option<String>;

    /// Writes the constraints file.
    fn write_constraints(&mut self, path: &str);

    /// Takes the working directory away again.
    fn end_working_directory(&mut self);
}

/// Implements Ghidra function `FUN_01c9b4f0` at `0x01C9B4F0`.
///
/// Exports the open circuit as VHDL with a constraints file for one FPGA
/// toolchain.
///
/// Two checks come before anything is built, and they refuse for quite
/// different reasons: the installation may not offer the export at all, or
/// the circuit may contain something that has no VHDL equivalent. Separating
/// them is what lets the second one name the circuit as the problem rather
/// than the licence.
///
/// The working directory is made before the export and taken away after it
/// *whatever happens*, so an export that the user cancels leaves nothing
/// behind. Everything is built there and only the file the user names is
/// written out.
///
/// The constraints file is the only part that differs between toolchains —
/// the VHDL itself is the same — so the target chooses a filter and a
/// description and nothing else.
///
/// # Errors
///
/// Returns [`ExportRefusal`] when either check refuses or the user cancels.
pub fn export_to_fpga(
    host: &mut impl FpgaExportHost,
    target: ConstraintTarget,
) -> Result<String, ExportRefusal> {
    if !host.export_permitted(FPGA_CAPABILITY) {
        return Err(ExportRefusal::NotPermitted);
    }

    if !host.circuit_convertible() {
        host.report(CANNOT_CONVERT_MESSAGE);
        return Err(ExportRefusal::NotConvertible);
    }

    host.begin_working_directory();
    let outcome = run_export(host, target);
    host.end_working_directory();
    outcome
}

fn run_export(
    host: &mut impl FpgaExportHost,
    target: ConstraintTarget,
) -> Result<String, ExportRefusal> {
    for (index, package) in host.generate_vhdl(target).into_iter().enumerate() {
        host.add_package(&package, Some(index));
    }

    if host.needs_library_package() {
        let path = format!(
            r"{}\{VHDL_PACKAGE_DIRECTORY}{FPGA_LIBRARY_PACKAGE}",
            host.installation_directory()
        );
        // Added without an index of its own, because it belongs to no entry
        // of the design.
        host.add_package(&path, None);
    }

    let proposed = host.proposed_name();
    let seeded = std::path::Path::new(&proposed).file_name().map_or_else(
        || proposed.clone(),
        |name| name.to_string_lossy().into_owned(),
    );
    host.seed_dialog_name(&seeded);

    let Some(chosen) = host.ask_for_path(target.dialog_filter()) else {
        return Err(ExportRefusal::Cancelled);
    };

    host.write_constraints(&chosen);
    Ok(chosen)
}
