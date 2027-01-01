#[cfg(target_arch = "wasm32")]
mod ammeter;
#[cfg(target_arch = "wasm32")]
mod controls;
#[cfg(target_arch = "wasm32")]
mod digital;
#[cfg(target_arch = "wasm32")]
mod electronic_load;
#[cfg(target_arch = "wasm32")]
mod impedance_meter;
#[cfg(target_arch = "wasm32")]
mod lcr_meter;
#[cfg(target_arch = "wasm32")]
mod logic_analyzer;
#[cfg(target_arch = "wasm32")]
mod multimeter;
#[cfg(target_arch = "wasm32")]
mod network_analyzer;
#[cfg(target_arch = "wasm32")]
mod oscilloscope;
#[cfg(target_arch = "wasm32")]
mod pattern_generator;
#[cfg(target_arch = "wasm32")]
mod power;
#[cfg(target_arch = "wasm32")]
mod power_supply;
#[cfg(any(test, target_arch = "wasm32"))]
mod quick_meter;
#[cfg(target_arch = "wasm32")]
mod rf_generator;
#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "oscilloscope/decoded.rs"]
mod scope_decoded;
#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "oscilloscope/projection.rs"]
mod scope_projection;
#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "oscilloscope/spectrum.rs"]
mod scope_spectrum;
#[cfg(target_arch = "wasm32")]
mod signal_analyzer;
#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "signal_analyzer/plots.rs"]
mod signal_plots;
#[cfg(target_arch = "wasm32")]
mod spectrum_analyzer;
pub mod units;
#[cfg(target_arch = "wasm32")]
mod voltmeter;
#[cfg(target_arch = "wasm32")]
mod waveform_generator;
#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "xy_recorder/projection.rs"]
mod xy_projection;
#[cfg(target_arch = "wasm32")]
mod xy_recorder;

#[cfg(target_arch = "wasm32")]
mod measure_math;

#[cfg(target_arch = "wasm32")]
mod record_math;

#[cfg(target_arch = "wasm32")]
mod scope_math;

#[cfg(target_arch = "wasm32")]
mod stream_state;

#[cfg(target_arch = "wasm32")]
mod power_math;

#[cfg(target_arch = "wasm32")]
mod rf_math;

#[cfg(target_arch = "wasm32")]
mod wave_math;

#[cfg(target_arch = "wasm32")]
mod device_runtime;

#[cfg(target_arch = "wasm32")]
mod power_panel;

#[cfg(target_arch = "wasm32")]
mod preferences;

#[cfg(target_arch = "wasm32")]
mod provider;

#[cfg(target_arch = "wasm32")]
mod placement;
