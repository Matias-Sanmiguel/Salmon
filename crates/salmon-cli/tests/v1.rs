use std::process::Command;
fn run(args: &[&str], status: i32) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_salmon"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(status), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}
#[test]
fn discover() {
    assert!(run(&["--help"], 0).contains("trace"));
    assert!(run(&["run", "--help"], 0).contains("run FILE"));
    assert!(run(&["--version"], 0).contains(env!("CARGO_PKG_VERSION")));
    run(&["trace", "x", "a", "--steps", "-1"], 2);
}
#[test]
fn stable_trace() {
    let file = "examples/epsilon.salmon";
    for (word, n, status, result) in [
        ("", "0", 0, "Accepted"),
        ("eps", "0", 3, "Limit"),
        ("e", "1", 1, "Rejected"),
        ("\"", "4", 2, "Error"),
    ] {
        let args = ["trace", file, word, "--steps", n];
        let s = run(&args, status);
        assert_eq!(s, run(&args, status));
        let r: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(r["outcome"], result)
    }
}
#[test]
fn pipes_and_models() {
    for (op, file) in [
        ("fmt", "empty"),
        ("complete", "dfa"),
        ("no-eps", "epsilon"),
        ("determinize", "nfa"),
        ("minimize", "dfa"),
    ] {
        let out = run(&[op, &format!("examples/{file}.salmon")], 0);
        salmon_lang::parse("out", &out).unwrap();
    }
    let json = run(&["export", "examples/dfa.salmon"], 0);
    let path = std::env::temp_dir().join(format!("Salmon ñ {}.json", std::process::id()));
    std::fs::write(&path, &json).unwrap();
    let source = run(&["import", path.to_str().unwrap()], 0);
    std::fs::remove_file(path).unwrap();
    assert_eq!(
        salmon_lang::parse("x", &source).unwrap(),
        salmon_lang::import_json(&json).unwrap()
    )
}
