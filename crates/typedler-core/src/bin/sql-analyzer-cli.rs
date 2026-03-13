use std::fs;
use std::io::{self, Read, Write};

use typedler_core::analyze_request_json;

fn main() {
    if let Err(message) = run() {
        let _ = writeln!(io::stderr(), "{message}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let request_json = read_request_json()?;
    let response_json = analyze_request_json(&request_json).map_err(|error| error.to_string())?;

    let mut stdout = io::stdout().lock();
    stdout
        .write_all(response_json.as_bytes())
        .map_err(|error| format!("failed to write AnalyzeResponse JSON: {error}"))?;
    stdout
        .write_all(b"\n")
        .map_err(|error| format!("failed to flush AnalyzeResponse JSON: {error}"))?;

    Ok(())
}

fn read_request_json() -> Result<String, String> {
    if let Some(path) = std::env::args().nth(1) {
        let contents = fs::read_to_string(&path)
            .map_err(|error| format!("failed to read AnalyzeRequest JSON from {path}: {error}"))?;
        if contents.trim().is_empty() {
            return Err(format!("AnalyzeRequest JSON file is empty: {path}"));
        }
        return Ok(contents);
    }

    let mut stdin = String::new();
    io::stdin()
        .read_to_string(&mut stdin)
        .map_err(|error| format!("failed to read AnalyzeRequest JSON from stdin: {error}"))?;

    if stdin.trim().is_empty() {
        return Err("expected AnalyzeRequest JSON on stdin".to_string());
    }

    Ok(stdin)
}
