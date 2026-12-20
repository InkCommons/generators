//! Read a single configuration or JSONL from stdin. Write records to stdout.
#![forbid(unsafe_code)]
#[path = "../../bridge.rs"]
mod bridge;
use std::io::{self, Read, Write};
fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        std::process::exit(1)
    }
}
fn run() -> Result<(), String> {
    let op = std::env::args().nth(1).unwrap_or_default();
    if !matches!(
        op.as_str(),
        "batch" | "generate" | "coverage" | "validate" | "replay" | "symlg" | "symlg-zip"
    ) {
        return Err("Usage: inkcommons-gen-cli generate|batch|coverage < config.json OR validate|replay|symlg|symlg-zip < prompts.jsonl".into());
    }
    let mut s = String::new();
    io::stdin()
        .take(64 * 1024 * 1024 + 1)
        .read_to_string(&mut s)
        .map_err(|e| e.to_string())?;
    if matches!(op.as_str(), "symlg" | "symlg-zip") {
        let data = bridge::symlg(&s, op == "symlg-zip")?;
        return io::stdout().write_all(&data).map_err(|e| e.to_string());
    }
    let out = match op.as_str() {
        "validate" => format!("{} valid records\n", bridge::verify(&s)?.len()),
        "replay" => bridge::jsonl(&bridge::verify(&s)?)?,
        _ => {
            let b = bridge::generate(&s, |_| {})?;
            match op.as_str() {
                "batch" => serde_json::to_string(&b).map_err(|e| e.to_string())?,
                "coverage" => serde_json::to_string_pretty(&b.report).map_err(|e| e.to_string())?,
                _ => {
                    eprintln!(
                        "{}",
                        serde_json::to_string(&b.report).map_err(|e| e.to_string())?
                    );
                    bridge::jsonl(&b.records)?
                }
            }
        }
    };
    io::stdout()
        .write_all(out.as_bytes())
        .map_err(|e| e.to_string())
}
