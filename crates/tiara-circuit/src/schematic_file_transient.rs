//! The native F283 transient-analysis setup record.

use serde::{Deserialize, Serialize};

use super::{Document, NativeRecord, Sheet};

pub(super) const TRANSIENT_SETUP_TAG: u16 = 0xf283;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedTransientInitialState {
    OperatingPoint,
    SavedConditions,
    Zero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransientIntegrationMethod {
    Trapezoidal,
    Gear,
}

impl TransientIntegrationMethod {
    #[must_use]
    pub const fn maximum_order(self) -> u8 {
        match self {
            Self::Trapezoidal => 2,
            Self::Gear => 6,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Trapezoidal => "Trapezoidal",
            Self::Gear => "Gear",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransientIntegration {
    pub method: TransientIntegrationMethod,
    pub order: u8,
}

impl std::fmt::Display for TransientIntegration {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} integration order {}",
            self.method.name(),
            self.order
        )
    }
}

impl TransientIntegration {
    /// Validates the order against the recovered choices in `FUN_014f4320`.
    ///
    /// # Errors
    /// Reports an order outside the range of its integration method.
    pub fn validate(self) -> Result<(), String> {
        if self.order == 0 || self.order > self.method.maximum_order() {
            return Err(format!(
                "{} integration order must be between 1 and {}.",
                self.method.name(),
                self.method.maximum_order()
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientSetup {
    pub start: f64,
    pub stop: f64,
    pub initial_state: SavedTransientInitialState,
    pub draw_excitation: bool,
    /// Legacy revisions leave the current integration method and order in place.
    pub integration: Option<TransientIntegration>,
}

/// Reads the transient setup of the active native circuit or macro body.
///
/// # Errors
/// Reports an unavailable native source or an invalid saved setting. A circuit
/// without its own transient record leaves the application's defaults in place.
pub fn transient_setup(document: &Document) -> Result<Option<TransientSetup>, String> {
    super::saved_analysis_record(document, TRANSIENT_SETUP_TAG, "transient")?
        .map(read_record)
        .transpose()
}

/// A validated transient setup change prepared for the current native circuit.
#[derive(Debug)]
pub struct TransientSetupEdit(NativeRecord);

impl TransientSetupEdit {
    /// Applies this change after the caller has confirmed that the source is current.
    pub fn apply(&self, sheet: &mut Sheet) {
        sheet.set_native_analysis_records([self.0.clone()]);
    }
}

/// Prepares a native transient setup change without changing the document.
///
/// # Errors
/// Reports invalid settings or a record that cannot be changed safely.
pub fn prepare_transient_setup(
    document: &Document,
    setup: TransientSetup,
) -> Result<Option<TransientSetupEdit>, String> {
    if transient_setup(document)? == Some(setup) {
        return Ok(None);
    }
    let mut record = super::saved_analysis_record(document, TRANSIENT_SETUP_TAG, "transient")?
        .cloned()
        .unwrap_or_else(|| {
            let mut data = vec![0; 20];
            // Use the two header bytes saved by EULER and other standard transients.
            data[..2].copy_from_slice(&[1, 2]);
            data[12..20].copy_from_slice(&setup.stop.to_le_bytes());
            NativeRecord {
                tag: TRANSIENT_SETUP_TAG,
                version: 0x10,
                data,
            }
        });
    if let Some(integration) = setup.integration {
        integration.validate()?;
        let method = match integration.method {
            TransientIntegrationMethod::Trapezoidal => 1,
            TransientIntegrationMethod::Gear => 2,
        };
        if record.version == 0x12 {
            record.data[4..6].copy_from_slice(&[method, integration.order]);
        } else {
            if record.version == 0x10 {
                // The old reader supplies a missing third time from End display.
                record.data.extend_from_within(12..20);
            }
            // Both legacy readers set this flag to 1 regardless of the stored byte.
            record.data[0] = 1;
            record.data.splice(4..4, [method, integration.order]);
            record.version = 0x12;
        }
    } else if record.version == 0x12 {
        if !matches!(record.data[0], 1 | 4) {
            return Err(
                "The saved transient record requires an explicit integration method to preserve its other settings."
                    .into(),
            );
        }
        record.data.drain(4..6);
        record.version = 0x11;
    }
    record.data[2] = u8::from(setup.draw_excitation);
    record.data[3] = match setup.initial_state {
        SavedTransientInitialState::Zero => 0,
        SavedTransientInitialState::OperatingPoint => 1,
        SavedTransientInitialState::SavedConditions => 2,
    };
    let times_at = if record.version == 0x12 { 6 } else { 4 };
    record.data[times_at..times_at + 8].copy_from_slice(&setup.start.to_le_bytes());
    record.data[times_at + 8..times_at + 16].copy_from_slice(&setup.stop.to_le_bytes());
    read_record(&record)?;
    Ok(Some(TransientSetupEdit(record)))
}

fn read_record(record: &NativeRecord) -> Result<TransientSetup, String> {
    // FUN_014a9be0 expands the legacy layouts. FUN_00f5d4a0 and
    // FUN_014f28f0 write to the same fields of the managed settings record.
    let (width, times_at) = match record.version {
        0x10 => (20, 4),
        0x11 => (28, 4),
        0x12 => (30, 6),
        revision => {
            return Err(format!(
                "Unsupported native transient setup revision 0x{revision:04X}."
            ));
        }
    };
    let invalid = || {
        format!(
            "Invalid native transient setup length for revision 0x{:04X}.",
            record.version
        )
    };
    let data = &record.data;
    if data.len() != width {
        return Err(invalid());
    }
    let time = |offset| {
        data.get(offset..offset + 8)
            .and_then(|bytes| bytes.try_into().ok())
            .map(f64::from_le_bytes)
            .ok_or_else(invalid)
    };
    let start = time(times_at)?;
    let stop = time(times_at + 8)?;
    if !start.is_finite() || start < 0.0 {
        return Err("Saved Start display must be a finite, non-negative time.".into());
    }
    if !stop.is_finite() || stop <= start {
        return Err("Saved End display must be a finite time greater than Start display.".into());
    }
    let initial_state = match data[3] {
        0 => SavedTransientInitialState::Zero,
        1 => SavedTransientInitialState::OperatingPoint,
        2 => SavedTransientInitialState::SavedConditions,
        code => {
            return Err(format!(
                "Unsupported saved transient initial-state value {code}."
            ));
        }
    };
    let draw_excitation = match data[2] {
        0 => false,
        1 => true,
        code => return Err(format!("Unsupported saved Draw excitation value {code}.")),
    };
    let integration = (times_at == 6)
        .then(|| read_integration(data[4], data[5]))
        .transpose()?;
    Ok(TransientSetup {
        start,
        stop,
        initial_state,
        draw_excitation,
        integration,
    })
}

fn read_integration(method: u8, order: u8) -> Result<TransientIntegration, String> {
    let method = match method {
        1 => TransientIntegrationMethod::Trapezoidal,
        2 => TransientIntegrationMethod::Gear,
        code => {
            return Err(format!(
                "Unsupported saved transient integration method {code}."
            ));
        }
    };
    let integration = TransientIntegration { method, order };
    integration.validate()?;
    Ok(integration)
}
