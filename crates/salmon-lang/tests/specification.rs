use salmon_lang::parse;

#[test]
fn normative_examples_match_the_language_specification() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    for path in [
        "examples/dfa.salmon",
        "examples/nfa.salmon",
        "examples/enfa.salmon",
        "docs/spec-cases/quoted-symbol.salmon",
        "docs/spec-cases/unicode.salmon",
        "docs/spec-cases/literal-backslash.salmon",
    ] {
        let source = std::fs::read_to_string(format!("{root}/{path}")).unwrap();
        assert!(parse(path, &source).is_ok(), "expected valid: {path}");
    }

    for (path, code) in [
        ("duplicate-alphabet", "SEM002"),
        ("unknown-symbol", "SEM003"),
        ("quoted-state", "SYN001"),
        ("unclosed-string", "SYN002"),
        ("dfa-epsilon", "SEM004"),
        ("dfa-multiple", "SEM005"),
        ("dfa-incomplete", "SEM006"),
        ("missing-final", "SEM001"),
        ("duplicate-transition", "SEM002"),
    ] {
        let path = format!("docs/spec-cases/{path}.salmon");
        let source = std::fs::read_to_string(format!("{root}/{path}")).unwrap();
        let diagnostics = parse(&path, &source).expect_err(&format!("expected invalid: {path}"));
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic.code == code),
            "{path}: expected {code}, got {diagnostics:?}"
        );
    }
}
