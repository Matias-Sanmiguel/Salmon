use salmon_lang::{
    Limits, MachineSession, Outcome, emit_machine, export_machine_json, import_machine_json,
    input::parse_input, parse, parse_machine, report, simulate_machine,
};

fn root() -> String {
    format!("{}/../..", env!("CARGO_MANIFEST_DIR"))
}

fn load(path: &str) -> (String, salmon_lang::Machine) {
    let source = std::fs::read_to_string(format!("{}/{path}", root())).unwrap();
    let machine = parse_machine(path, &source).unwrap_or_else(|e| panic!("{path}: {e:?}"));
    (source, machine)
}

fn run(path: &str, word: &str) -> Outcome {
    let (_, machine) = load(path);
    let symbols = parse_input(word, machine.alphabet()).unwrap();
    simulate_machine(&machine, &symbols, Limits::default())
}

fn session_output(path: &str, word: &str) -> Vec<String> {
    let (_, machine) = load(path);
    let symbols = parse_input(word, machine.alphabet()).unwrap();
    let mut session = MachineSession::new(&machine, &symbols, Limits::default()).unwrap();
    while session.current().outcome == Outcome::Running {
        session.step();
    }
    session.current().output.clone().unwrap_or_default()
}

#[test]
fn finite_files_still_parse_with_v1_entry() {
    for path in [
        "examples/dfa.salmon",
        "examples/nfa.salmon",
        "examples/enfa.salmon",
    ] {
        let source = std::fs::read_to_string(format!("{}/{path}", root())).unwrap();
        parse(path, &source).unwrap();
        parse_machine(path, &source).unwrap();
        let r = report(&source, "a", 8);
        assert_eq!(r["version"], 1);
        assert!(r["frames"][0].get("stack").is_none());
    }
}

#[test]
fn mealy_inverts_bits_and_empty_input_produces_empty_output() {
    assert_eq!(session_output("examples/mealy.salmon", "01"), ["1", "0"]);
    assert_eq!(run("examples/mealy.salmon", ""), Outcome::Produced);
    assert!(session_output("examples/mealy.salmon", "").is_empty());
}

#[test]
fn moore_emits_initial_output_before_and_after_symbols() {
    assert_eq!(session_output("examples/moore.salmon", ""), ["even"]);
    assert_eq!(
        session_output("examples/moore.salmon", "101"),
        ["even", "odd", "odd", "even"]
    );
}

#[test]
fn unicode_mealy_and_missing_transition() {
    let source = r#"mealy u {
        alphabet: "ñ"
        output: "á"
        initial: q0
        q0: "ñ"=q0/"á"
    }"#;
    let m = parse_machine("u", source).unwrap();
    let word = parse_input("ñ", m.alphabet()).unwrap();
    let mut s = MachineSession::new(&m, &word, Limits::default()).unwrap();
    while s.current().outcome == Outcome::Running {
        s.step();
    }
    assert_eq!(s.current().output.as_deref(), Some(["á".into()].as_slice()));
    let stuck = parse_input("x", m.alphabet()).unwrap();
    assert_eq!(
        simulate_machine(&m, &stuck, Limits::default()),
        Outcome::Stuck
    );
}

#[test]
fn npda_anbn_parentheses_and_epsilon_cycle() {
    assert_eq!(run("examples/npda.salmon", "aabb"), Outcome::Accepted);
    assert_eq!(run("examples/npda.salmon", "aab"), Outcome::Rejected);
    assert_eq!(run("examples/npda.salmon", ""), Outcome::Accepted);
    assert_eq!(run("examples/dpda.salmon", "(())"), Outcome::Accepted);
    assert_eq!(run("examples/dpda.salmon", "(()"), Outcome::Rejected);
    assert_eq!(run("examples/npda-cycle.salmon", ""), Outcome::Accepted);
}

#[test]
fn growing_epsilon_branch_is_inconclusive_not_rejected() {
    let source = r#"npda grow {
        alphabet: a
        stack: Z, A
        start: Z
        accept: final
        initial: q0
        final: qA
        q0: eps/Z=q0/[A, Z], eps/A=q0/[A, A]
    }"#;
    let m = parse_machine("grow", source).unwrap();
    assert_eq!(
        simulate_machine(
            &m,
            &[],
            Limits {
                steps: 8,
                work: 10_000
            }
        ),
        Outcome::Limit
    );
}

#[test]
fn dpda_rejects_epsilon_consume_conflict_and_duplicate_key() {
    let conflict = r#"dpda bad {
        alphabet: a
        stack: Z
        start: Z
        accept: final
        initial: q0
        final: q0
        q0: eps/Z=q0/Z, a/Z=q0/Z
    }"#;
    let errors = parse_machine("bad", conflict).unwrap_err();
    assert!(errors.iter().any(|e| e.code == "SEM008"));
    let dup = r#"dpda bad {
        alphabet: a
        stack: Z
        start: Z
        accept: empty
        initial: q0
        q0: a/Z=q0/Z, a/Z=q1/Z
    }"#;
    let errors = parse_machine("bad", dup).unwrap_err();
    assert!(errors.iter().any(|e| e.code == "SEM008"));
}

#[test]
fn npda_allows_the_same_key_that_dpda_rejects() {
    let source = r#"npda ok {
        alphabet: a
        stack: Z
        start: Z
        accept: final
        initial: q0
        final: q1
        q0: a/Z=q0/Z, a/Z=q1/[]
    }"#;
    parse_machine("ok", source).unwrap();
}

#[test]
fn turing_write_blank_move_and_loop() {
    assert_eq!(run("examples/tm.salmon", "01"), Outcome::Accepted);
    assert_eq!(run("examples/tm.salmon", "10"), Outcome::Rejected);
    assert_eq!(run("examples/tm.salmon", "1"), Outcome::Accepted);
    let looped = r#"tm spin {
        alphabet: a
        tape: a, "_"
        blank: "_"
        initial: q0
        accept: qA
        reject: []
        q0: "_" = "_" / S / q0
    }"#;
    let m = parse_machine("spin", looped).unwrap();
    assert_eq!(simulate_machine(&m, &[], Limits::default()), Outcome::Limit);
}

#[test]
fn ntm_accepts_despite_an_infinite_sibling_branch() {
    assert_eq!(run("examples/ntm.salmon", ""), Outcome::Accepted);
    let (source, machine) = load("examples/ntm.salmon");
    let mut session = MachineSession::new(&machine, &[], Limits::default()).unwrap();
    while session.current().outcome == Outcome::Running {
        session.step();
    }
    assert_eq!(
        session.current().witness.as_deref(),
        Some([0usize, 1].as_slice())
    );
    let report = report(&source, "", 4096);
    assert_eq!(
        report["frames"].as_array().unwrap().last().unwrap()["witness"][1],
        1
    );
    session.reset();
    session.cancel();
    assert_eq!(session.current().outcome, Outcome::Cancelled);
    assert_eq!(
        simulate_machine(
            &machine,
            &[],
            Limits {
                steps: 0,
                work: 500_000
            }
        ),
        Outcome::Limit
    );
    let grow = parse_machine(
        "grow",
        r#"ntm grow {
            alphabet: a
            tape: a, "_"
            blank: "_"
            initial: q0
            accept: qA
            reject: []
            q0: "_" = "a" / R / [q0, q1]
            q1: "_" = "_" / S / q1
        }"#,
    )
    .unwrap();
    assert_eq!(
        simulate_machine(
            &grow,
            &[],
            Limits {
                steps: 4,
                work: 500_000
            }
        ),
        Outcome::Limit
    );
    let all_reject = r#"ntm no {
        alphabet: a
        tape: a, "_"
        blank: "_"
        initial: q0
        accept: qA
        reject: qR
        q0: "_" = "_" / S / [qR, qR2]
        qR: []
        qR2: []
    }"#;
    let m = parse_machine("no", all_reject).unwrap();
    assert_eq!(
        simulate_machine(&m, &[], Limits::default()),
        Outcome::Rejected
    );
}

#[test]
fn mtm_arity_and_one_tape_compatibility() {
    assert_eq!(run("examples/mtm.salmon", "ab"), Outcome::Accepted);
    let bad = r#"mtm bad {
        tapes: 2
        alphabet: a
        tape: a, "_"
        blank: "_"
        initial: q0
        accept: q0
        reject: []
        q0: a = a / R / q0
    }"#;
    let errors = parse_machine("bad", bad).unwrap_err();
    assert!(errors.iter().any(|e| e.code == "SEM009"));
    let one = r#"tm stay {
        alphabet: a
        tape: a, "_"
        blank: "_"
        initial: q0
        accept: qA
        reject: []
        q0: a = a / S / qA
        q0: "_" = "_" / S / qA
    }"#;
    parse_machine("stay", one).unwrap();
}

#[test]
fn format_and_json_roundtrip_new_families() {
    for path in [
        "examples/mealy.salmon",
        "examples/moore.salmon",
        "examples/npda.salmon",
        "examples/dpda.salmon",
        "examples/tm.salmon",
        "examples/ntm.salmon",
        "examples/mtm.salmon",
    ] {
        let (_, machine) = load(path);
        let fmt = emit_machine(&machine).unwrap();
        assert_eq!(parse_machine("fmt", &fmt).unwrap(), machine);
        let json = export_machine_json(&machine).unwrap();
        assert_eq!(import_machine_json(&json).unwrap(), machine);
    }
}

#[test]
fn negative_family_declarations() {
    assert!(parse_machine("x", "mealy m { initial: q0 q0: a=q0 }").is_err());
    assert!(parse_machine("x", "moore m { alphabet: a initial: q0 q0: a=q0 }").is_err());
    assert!(parse_machine("x", "tm t { initial: q0 accept: q0 }").is_err());
}

#[test]
fn cli_studio_report_contains_family_memory() {
    let (source, _) = load("examples/npda.salmon");
    let r = report(&source, "ab", 64);
    assert_eq!(r["version"], 2);
    assert_eq!(r["outcome"], "Accepted");
    assert!(!r["frames"][0]["stack"].as_array().unwrap().is_empty());
    let (source, _) = load("examples/tm.salmon");
    let r = report(&source, "1", 64);
    assert_eq!(r["outcome"], "Accepted");
    assert!(r["frames"].as_array().unwrap().last().unwrap()["tapes"].is_array());
}
