#[cfg(target_arch = "wasm32")]
mod ammeter;
#[cfg(any(test, target_arch = "wasm32"))]
mod quick_meter;
#[cfg(target_arch = "wasm32")]
mod voltmeter;
