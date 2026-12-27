use std::process::Command;

fn command() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_salmon"));
    cmd.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    cmd
}

#[test]
fn published_word_examples_match_the_binary() {
    for (file, word, accepted) in [
        ("dfa", "101", true),
        ("dfa", "10", false),
        ("dfa", "11 ", false),
        ("dfa", "  ", true),
        ("dfa", "1 1", true),
        ("dfa", "\"\"", false),
        ("tokens", "open \"end marker\"", true),
        ("tokens", "open end marker", false),
        ("tokens", "open\t\"end marker\"", true),
        ("tokens", "open \"end  marker\"", false),
        ("epsilon", "", true),
        ("epsilon", "eps", true),
        ("epsilon", "eps eps", true),
        ("epsilon", "e p s", false),
    ] {
        let out = command()
            .args(["run", &format!("examples/{file}.salmon"), word])
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(if accepted { 0 } else { 1 }),
            "{file} {word:?}"
        );
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            if accepted { "OK\n" } else { "NOT\n" }
        );
        assert!(out.stderr.is_empty());
    }
}

#[test]
fn invalid_model_has_command_specific_exit_status() {
    for (action, status) in [("check", 1), ("run", 2)] {
        let mut cmd = command();
        cmd.args([action, "docs/spec-cases/dfa-incomplete.salmon"]);
        if action == "run" {
            cmd.arg("a");
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(status));
        assert!(out.stdout.is_empty());
        let message = String::from_utf8(out.stderr).unwrap();
        assert!(message.starts_with("dfa-incomplete.salmon:3:12: error[SEM006]"));
        assert!(include_str!("../../../docs/user-manual.md").contains(message.trim_end()));
    }
}

#[test]
fn embedded_machines_match_their_files() {
    let readme = include_str!("../../../README.md");
    let manual = include_str!("../../../docs/user-manual.md");
    for (doc, examples) in [(readme, &["dfa"][..]), (manual, &["dfa", "epsilon"][..])] {
        let normalized = doc.replace("\r\n", "\n");
        let blocks: Vec<_> = normalized.split("```salmon\n").skip(1).collect();
        assert_eq!(blocks.len(), examples.len());
        for (block, name) in blocks.iter().zip(examples) {
            let (snippet, _) = block.split_once("\n```").unwrap();
            let source = std::fs::read_to_string(format!(
                "{}/../../examples/{name}.salmon",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap();
            let machine = salmon_lang::parse(name, snippet).unwrap();
            assert_eq!(machine, salmon_lang::parse(name, &source).unwrap());
        }
    }
}
