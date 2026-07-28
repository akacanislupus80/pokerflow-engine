//! Batch solve driver.
//!
//! Reads newline-delimited JSON `SolveRequest`s on stdin and writes one JSON `SolveResult` per
//! line to stdout. Line-delimited rather than a single array so the library pipeline can stream
//! a long grid without holding every solved tree in memory, and so a crash halfway through
//! leaves the work already done intact on disk.
//!
//! Errors go to stdout too, as `{"error": "..."}` on the line where the result would have been,
//! so a failed spot does not silently shift every subsequent line onto the wrong request.

use std::io::{self, BufRead, Write};

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                let _ = writeln!(out, "{{\"error\":{}}}", json_string(&e.to_string()));
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }

        match engine_proto::run_solve_json(&line) {
            Ok(result) => {
                let _ = writeln!(out, "{result}");
            }
            Err(e) => {
                let _ = writeln!(out, "{{\"error\":{}}}", json_string(&e.to_string()));
            }
        }
        let _ = out.flush();
    }
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"unprintable error\"".to_string())
}
