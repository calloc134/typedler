use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn sql_analyzer_cli_round_trips_request_files() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cli_path = repo_root
        .join("target/debug")
        .join(format!("sql-analyzer-cli{}", std::env::consts::EXE_SUFFIX));

    if !cli_path.exists() {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
        let status = Command::new(cargo)
            .current_dir(&repo_root)
            .args([
                "build",
                "--quiet",
                "-p",
                "typedler-core",
                "--bin",
                "sql-analyzer-cli",
            ])
            .status()
            .expect("cargo build should run for sql-analyzer-cli");
        assert!(status.success(), "cargo build for sql-analyzer-cli failed");
    }

    let request_path = temp_request_path();
    fs::write(&request_path, sample_request_json()).expect("request fixture should be writable");

    let output = Command::new(&cli_path)
        .arg(&request_path)
        .output()
        .expect("sql-analyzer-cli should run");

    let _ = fs::remove_file(&request_path);

    assert!(
        output.status.success(),
        "sql-analyzer-cli failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let response: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("cli should emit valid JSON");

    assert_eq!(response["protocol_version"], 2);
    assert_eq!(response["results"].as_array().map(Vec::len), Some(1));
    assert_eq!(response["results"][0]["candidate_id"], "candidate-1");
    assert_eq!(response["results"][0]["parse"]["status"], "parsed");
    assert_eq!(
        response["results"][0]["analysis"]["status"],
        "db_metadata_unavailable"
    );
}

fn temp_request_path() -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time should move forward")
        .as_nanos();
    std::env::temp_dir().join(format!("sql-analyzer-cli-request-{unique}.json"))
}

fn sample_request_json() -> &'static str {
    r#"{
  "protocol_version": 2,
  "file": {
    "path": "/repo/src/bridge.ts",
    "language": "type_script",
    "text_digest": "sha256:phase4-cli-test"
  },
  "db_mode": "offline_catalog",
  "candidates": [
    {
      "id": "candidate-1",
      "host": "waddler",
      "runtime_profile": "waddler_node_postgres_default",
      "entrypoint": {
        "kind": "tag",
        "name": "sql",
        "span": { "start": 0, "end": 3 }
      },
      "annotation_site": {
        "tag_span": { "start": 0, "end": 3 },
        "type_argument_span": null,
        "type_argument_text": null,
        "existing_annotation": null
      },
      "sql_span": { "start": 0, "end": 12 },
      "template": {
        "quasis": [
          {
            "cooked": "select 1",
            "raw": "select 1",
            "span": { "start": 4, "end": 12 }
          }
        ],
        "interpolations": []
      }
    }
  ]
}"#
}
