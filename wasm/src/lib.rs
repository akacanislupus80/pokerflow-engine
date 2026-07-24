//! WebAssembly bindings for the solver.
//!
//! The application talks to this module over `postMessage` with JSON strings — the same request
//! and response shapes the server-side service accepts, so a spot can move between the browser
//! and the farm without any translation.
//!
//! Solving in the user's browser is what makes a generous free tier affordable: a turn or river
//! spot costs us nothing at all. Flop trees are heavier, so callers are expected to consult
//! `estimate_memory_json` first and fall back to the server when the tree will not fit in
//! WebAssembly's 4 GB address space.

use engine_proto::{estimate_memory, run_solve_json, SolveRequest};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn engine_version() -> String {
    engine_proto::ENGINE_VERSION.to_string()
}

#[wasm_bindgen]
pub fn protocol_version() -> u32 {
    engine_proto::PROTOCOL_VERSION
}

/// Solve a spot. Takes a JSON `SolveRequest`, returns a JSON `SolveResult`.
#[wasm_bindgen]
pub fn solve(request_json: &str) -> Result<String, JsError> {
    run_solve_json(request_json).map_err(|e| JsError::new(&e.to_string()))
}

/// Bytes the solved tree would occupy, so the caller can decide between solving here and
/// handing the spot to the server before committing the memory.
#[wasm_bindgen]
pub fn estimate_memory_bytes(request_json: &str) -> Result<f64, JsError> {
    let request: SolveRequest =
        serde_json::from_str(request_json).map_err(|e| JsError::new(&e.to_string()))?;
    estimate_memory(&request)
        .map(|bytes| bytes as f64)
        .map_err(|e| JsError::new(&e.to_string()))
}
