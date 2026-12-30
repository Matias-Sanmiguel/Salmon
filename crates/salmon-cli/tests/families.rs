use std::process::Command;

fn salmon(args: &[&str], status: i32) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_salmon"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(status),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn family_cli_matrix() {
    assert_eq!(salmon(&["run", "examples/mealy.salmon", "01"], 0), "10\n");
    assert_eq!(
        salmon(&["run", "examples/moore.salmon", "101"], 0),
        "even odd odd even\n"
    );
    assert_eq!(salmon(&["run", "examples/moore.salmon", ""], 0), "even\n");
    assert_eq!(salmon(&["run", "examples/npda.salmon", "aabb"], 0), "OK\n");
    assert_eq!(salmon(&["run", "examples/npda.salmon", "aab"], 1), "NOT\n");
    assert_eq!(salmon(&["run", "examples/dpda.salmon", "(())"], 0), "OK\n");
    assert_eq!(salmon(&["run", "examples/tm.salmon", "01"], 0), "OK\n");
    assert_eq!(salmon(&["run", "examples/ntm.salmon", ""], 0), "OK\n");
    assert_eq!(salmon(&["run", "examples/mtm.salmon", "ab"], 0), "OK\n");
    salmon(&["check", "examples/dfa.salmon"], 0);
    assert_eq!(salmon(&["run", "examples/dfa.salmon", "101"], 0), "OK\n");
}

#[test]
fn family_fmt_and_trace_parity_fields() {
    let formatted = salmon(&["fmt", "examples/tm.salmon"], 0);
    salmon_lang::parse_machine("fmt", &formatted).unwrap();
    let trace = salmon(&["trace", "examples/mealy.salmon", "01"], 0);
    let value: serde_json::Value = serde_json::from_str(&trace).unwrap();
    assert_eq!(value["outcome"], "Produced");
    assert_eq!(
        value["frames"].as_array().unwrap().last().unwrap()["output"][1],
        "0"
    );
    let ntm = salmon(&["trace", "examples/ntm.salmon", ""], 0);
    let ntm: serde_json::Value = serde_json::from_str(&ntm).unwrap();
    assert_eq!(ntm["outcome"], "Accepted");
    assert_eq!(
        ntm["frames"].as_array().unwrap().last().unwrap()["witness"],
        serde_json::json!([0, 1])
    );
    salmon(&["trace", "examples/ntm.salmon", "", "--steps", "0"], 3);
}
