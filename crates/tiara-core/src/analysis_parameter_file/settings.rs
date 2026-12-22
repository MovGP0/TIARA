//! TINA v16 Analysis Parameters in binary slot order.

use super::{ANALYSIS_PARAMETER_COUNT, NativeAnalysisParameterRecord};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Real,
    Integer,
    SavedPointCount,
    Boolean,
    Choice,
}

#[derive(Debug, Clone, Copy)]
pub struct Setting {
    pub caption: &'static str,
    pub all_position: u8,
    pub main_position: Option<u8>,
    pub kind: Kind,
    pub bounds: [f64; 2],
    pub default: f64,
}

const fn setting(
    caption: &'static str,
    all_position: u8,
    main_position: u8,
    kind: Kind,
    bounds: [f64; 2],
    default: f64,
) -> Setting {
    Setting {
        caption,
        all_position,
        main_position: if main_position == 0 {
            None
        } else {
            Some(main_position)
        },
        kind,
        bounds,
        default,
    }
}

use Kind::{Boolean, Choice, Integer, Real, SavedPointCount};

// FUN_01152760 and FUN_01153160 use the layout table at 0x02004B98.
// FUN_01153470 copies the built-in values at PTR_DAT_02001120 + 200.
#[rustfmt::skip]
pub const SETTINGS: [Setting; ANALYSIS_PARAMETER_COUNT] = [
    setting("Temperature of environment [C]", 1, 1, Real, [-100.0, 500.0], 27.0),
    setting("DC absolute current error [A]", 2, 2, Real, [1e-18, 1e-3], 1e-9),
    setting("DC absolute base-current error [A]", 3, 0, Real, [1e-18, 1e-3], 1e-12),
    setting("DC absolute voltage error [V]", 4, 3, Real, [1e-18, 0.1], 1e-6),
    setting("DC relative error [%]", 5, 4, Real, [1e-18, 1.0], 1e-3),
    setting("GMIN (minimum conductance) [S]", 6, 5, Real, [0.0, 1000.0], 1e-12),
    setting("PIVREL (rel. pivot tolerance)", 8, 0, Real, [1e-18, 1.0], 1e-3),
    setting("PIVTOL (abs. pivot tolerance)", 9, 0, Real, [1e-100, 1.0], 1e-13),
    setting("Accelerate model equations", 10, 0, Boolean, [0.0, 1.0], 0.0),
    setting("Always starts with source step", 11, 0, Boolean, [0.0, 1.0], 0.0),
    setting("DC max. iteration number [-]", 12, 0, Integer, [1.0, 10_000.0], 1000.0),
    setting("DC min. iteration number [-]", 13, 0, Integer, [1.0, 10_000.0], 40.0),
    setting("DC min. source step [%]", 14, 0, Real, [1e-18, 100.0], 1e-9),
    setting("DC Second source step [%]", 15, 0, Real, [0.0, 100.0], 1.0),
    setting("DC First source step [%]", 16, 0, Real, [0.0, 100.0], 1e-3),
    setting("TR max. iteration number [-]", 22, 0, Integer, [1.0, 10_000.0], 20.0),
    setting("TR max. abs. voltage incr. [V]", 23, 0, Real, [1e-18, 100_000.0], 0.2),
    setting("TR max. abs. current incr. [A]", 24, 0, Real, [1e-18, 100_000.0], 0.02),
    setting("TR max. relative increment [%]", 25, 0, Real, [1e-18, 1e31], 1e30),
    setting("TR truncation error factor [-]", 28, 7, Real, [0.1, 100_000.1], 7.0),
    setting("TR iteration control factor [-]", 29, 0, Real, [0.1, 10.0], 0.5),
    setting("TR charge tolerance", 30, 0, Real, [1e-18, 1.0], 1e-14),
    setting("TR maximum time step [s]", 31, 8, Real, [1e-18, 1e31], 1e10),
    setting("TR minimum time step [s]", 32, 0, Real, [1e-31, 1e31], 1e-30),
    setting("TR excitation subdivisions [-]", 34, 0, Integer, [1.0, 100_000.0], 10.0),
    setting("TR time intrv. subdivisions [-]", 35, 0, Real, [1.0, 1e31], 100.0),
    setting("Abs. error of optimization [-]", 37, 0, Real, [1e-31, 100.0], 1e-9),
    setting("Rel. error of optimization [%]", 38, 0, Real, [1e-18, 1.0], 1e-6),
    setting("Semiconductor capacitors enabled", 39, 0, Boolean, [0.0, 1.0], 1.0),
    setting("Shunt conductance [S]", 40, 9, Real, [0.0, 1000.0], 0.0),
    setting("Max. no. of saved TR points [-]", 43, 10, SavedPointCount, [0.0, 1e9], 1e6),
    setting("TR maximum value relative error [%]", 26, 6, Real, [0.0, 1.0], 1e-3),
    setting("TR LTE voltage-based/charge-based", 27, 0, Boolean, [0.0, 1.0], 1.0),
    setting("Wave processing quality (1-4)", 44, 0, Integer, [1.0, 4.0], 1.0),
    setting("Audio latency [s]", 45, 0, Real, [0.0, 60.0], 0.5),
    setting("DC max. abs. voltage incr. [V]", 17, 0, Real, [1e-18, 100_000.0], 1.0),
    setting("DC max. abs. current incr. [A]", 18, 0, Real, [1e-18, 100_000.0], 0.1),
    setting("DC max. relative increment [%]", 19, 0, Real, [1e-18, 1e31], 50.0),
    setting("DC iter. limitation enabled", 20, 0, Boolean, [0.0, 1.0], 0.0),
    setting("Shunt capacitance [F]", 41, 0, Real, [0.0, 1000.0], 0.0),
    setting("Operating point with initial conditions", 21, 0, Boolean, [0.0, 1.0], 0.0),
    setting("Minimum capacitance [F]", 7, 0, Real, [0.0, 1000.0], 0.0),
    setting("Table smoothing parameter [-]", 42, 0, Real, [0.0, 0.1], 1e-3),
    setting("TR minimum PWL time step [s]", 33, 0, Real, [1e-31, 1e31], 1e-30),
    setting("Harmonic balance initial guess mode", 36, 0, Choice, [1.0, 3.0], 3.0),
];

/// Builds the in-app defaults, including the five reserved binary slots.
#[must_use]
pub fn default_record() -> NativeAnalysisParameterRecord {
    let mut record = NativeAnalysisParameterRecord {
        comment: "Default analysis parameters.\n\
                  These parameters establish convergence and sufficient accuracy for most circuits.\n\
                  In case of convergence or accuracy problems click on the \"hand\" button to Open \
                  other parameter sets."
            .into(),
        ..NativeAnalysisParameterRecord::default()
    };
    for (field, setting) in record
        .configuration
        .as_chunks_mut::<8>()
        .0
        .iter_mut()
        .zip(SETTINGS)
    {
        field.copy_from_slice(&setting.default.to_le_bytes());
    }
    record
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
