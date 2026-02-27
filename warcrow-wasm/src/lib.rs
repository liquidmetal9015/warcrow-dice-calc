pub mod types;
pub mod mechanics;
pub mod simulation;

use wasm_bindgen::prelude::*;

// The main WebAssembly Entry points that JavaScript can call
#[wasm_bindgen]
pub fn say_hello() -> String {
    "WebAssembly module initialized".to_string()
}
