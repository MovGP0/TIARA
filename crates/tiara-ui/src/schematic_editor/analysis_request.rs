/// A repeatable analysis can contain a logical DC schedule or one SPICE directive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AnalysisRequest {
    Spice(tiara_core::spice_netlist::Analysis),
    DcTransfer(tiara_core::dc_sweep::Request),
}
