#[cfg(target_arch = "wasm32")]
mod ammeter;
#[cfg(target_arch = "wasm32")]
mod controls;
#[cfg(target_arch = "wasm32")]
mod impedance_meter;
#[cfg(any(test, target_arch = "wasm32"))]
mod quick_meter;
#[cfg(target_arch = "wasm32")]
mod voltmeter;
