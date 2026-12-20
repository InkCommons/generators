//! Browser adapter. Only strings and progress counts cross this boundary.
#![forbid(unsafe_code)]
#[path = "../../bridge.rs"]
pub mod bridge;
#[cfg(target_arch = "wasm32")]
mod bindings {
    use super::bridge;
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    pub fn generate(input: &str, progress: &js_sys::Function) -> Result<String, String> {
        let batch = bridge::generate(input, |n| {
            let _ = progress.call1(&JsValue::NULL, &JsValue::from(n));
        })?;
        serde_json::to_string(&batch).map_err(|e| e.to_string())
    }
    #[wasm_bindgen]
    pub fn symlg(lines: &str, archive: bool) -> Result<Vec<u8>, String> {
        bridge::symlg(lines, archive)
    }
    #[wasm_bindgen]
    pub fn replay(lines: &str) -> Result<String, String> {
        bridge::jsonl(&bridge::verify(lines)?)
    }
}
