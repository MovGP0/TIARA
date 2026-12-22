//! What a circuit's temperature is called where one is swept.
//!
//! SPICE sweeps the temperature the way it sweeps a source, by the name
//! `TEMP` in a `.DC` line. The Temperature Analysis dialog and the SPICE
//! command editor share that name with the solver dispatch.

/// The name SPICE gives the temperature when it is swept.
pub const SWEPT: &str = "TEMP";
