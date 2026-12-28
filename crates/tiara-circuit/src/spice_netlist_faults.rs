//! Native Error Insertion. Only two-terminal models with a verified property
//! can replace their nominal branch. Never infer a fault from a caption.
use crate::schematic_document::{Document, Part};
use crate::schematic_file::ComponentFault;

/// Terminal equivalent while the sheet's fault switch is enabled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaultModel {
    /// A finite resistor, including Johnson noise at its physical temperature.
    Resistance(f64),
    Open,
    Short,
}

impl FaultModel {
    /// SPICE requires a current card for a zero-current branch and a
    /// voltage card for a zero-voltage branch. Keep the original reference
    /// in the name, even if its designator would select a different device.
    #[must_use]
    pub fn branch(self, reference: &str) -> String {
        match self {
            Self::Resistance(_) => reference.to_owned(),
            Self::Open => format!("I_TIARA_OPEN_{reference}"),
            Self::Short => format!("V_TIARA_SHORT_{reference}"),
        }
    }
}

/// Keep the nominal property available for editing and parameter sweeps.
/// Only the analytical replacement depends on the global switch.
#[must_use]
pub fn fault_model(document: &Document, part: &Part) -> Option<FaultModel> {
    if !document.faults_enabled() {
        return None;
    }
    let class = document.native_component_class(part.id)?;
    // FUN_00DEA210 replaces resistance *after* temperature correction.
    // FUN_00DEB6A0/00DEC760/00DECA70/00DECC20 and the four independent
    // source routines instead create a zero conductance or resistance.
    match (class, part.component_fault()?) {
        (_, ComponentFault::Normal) => None,
        (0x020a, ComponentFault::Open) => Some(FaultModel::Resistance(1e9)),
        (0x020a, ComponentFault::Short) => Some(FaultModel::Resistance(1e-6)),
        (_, ComponentFault::Open) => Some(FaultModel::Open),
        (_, ComponentFault::Short) => Some(FaultModel::Short),
    }
}
