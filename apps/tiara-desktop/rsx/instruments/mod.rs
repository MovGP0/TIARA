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
mod power_supply;
#[cfg(any(test, target_arch = "wasm32"))]
mod quick_meter;
#[cfg(target_arch = "wasm32")]
mod rf_generator;
#[cfg(target_arch = "wasm32")]
mod signal_analyzer;
#[cfg(target_arch = "wasm32")]
mod spectrum_analyzer;
#[cfg(target_arch = "wasm32")]
mod voltmeter;
#[cfg(target_arch = "wasm32")]
mod waveform_generator;
#[cfg(target_arch = "wasm32")]
mod xy_recorder;
