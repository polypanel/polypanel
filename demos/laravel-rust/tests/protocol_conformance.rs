//! Cross-language protocol conformance tests verifying that Rust's `SchemaLinter`
//! accepts every valid fixture and rejects every invalid fixture in `protocol/conformance/`.

use std::path::{Path, PathBuf};

use polypanel::engine::SchemaLinter;
use serde_json::Value;

fn conformance_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../protocol/conformance")
        .canonicalize()
        .expect("protocol/conformance directory should exist")
}

fn json_files_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", dir.display()))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "expected at least one fixture in {}", dir.display());
    files
}

#[test]
fn protocol_json_schema_v1_is_valid_json() {
    let path = conformance_dir().join("schema.v1.json");
    let raw = std::fs::read_to_string(&path).expect("schema.v1.json should be readable");
    let parsed: Value = serde_json::from_str(&raw).expect("schema.v1.json should parse as JSON");
    assert_eq!(parsed["title"], "PolyPanel Canonical Module Schema v1");
    assert!(parsed["$defs"]["fieldKind"]["enum"].is_array());
    assert!(parsed["$defs"]["columnFormatType"]["enum"].is_array());
}

#[test]
fn all_valid_conformance_fixtures_pass_schema_linter() {
    let valid_dir = conformance_dir().join("fixtures/valid");
    for path in json_files_in(&valid_dir) {
        let raw = std::fs::read_to_string(&path).expect("fixture should be readable");
        let schema: Value =
            serde_json::from_str(&raw).unwrap_or_else(|err| panic!("invalid JSON in {}: {err}", path.display()));
        let key = path.file_stem().and_then(|s| s.to_str()).unwrap_or("fixture");
        SchemaLinter::lint(key, &schema)
            .unwrap_or_else(|err| panic!("expected valid fixture `{}` to pass: {err}", path.display()));
    }
}

#[test]
fn all_invalid_conformance_fixtures_fail_schema_linter() {
    let invalid_dir = conformance_dir().join("fixtures/invalid");
    for path in json_files_in(&invalid_dir) {
        let raw = std::fs::read_to_string(&path).expect("fixture should be readable");
        let schema: Value =
            serde_json::from_str(&raw).unwrap_or_else(|err| panic!("invalid JSON in {}: {err}", path.display()));
        let key = path.file_stem().and_then(|s| s.to_str()).unwrap_or("fixture");
        let result = SchemaLinter::lint(key, &schema);
        assert!(
            result.is_err(),
            "expected invalid fixture `{}` to fail SchemaLinter",
            path.display()
        );
    }
}
