use salmon_lang::{operations::*, *};
fn model(s: &str) -> Automaton {
    parse("test", s).unwrap()
}
const EMPTY: &str = include_str!("../../../examples/empty.salmon");
const EPS: &str = include_str!("../../../examples/epsilon.salmon");
const NFA: &str = include_str!("../../../examples/nfa.salmon");
const DFA: &str = include_str!("../../../examples/dfa.salmon");

#[test]
fn empty_sets_and_missing_fields() {
    let m = model(EMPTY);
    assert!(m.finals.is_empty() && m.states.len() == 2 && !accepts(&m, &[]));
    assert!(parse("x", "dfa a {initial:a}").is_err());
    assert!(parse("x", "dfa a {initial:a final:[] alphabet:b a:[]}").is_err());
}
#[test]
fn unclosed_list_before_first_destination() {
    for suffix in ["", "}", "\nfinal:q }", "\nq:a=q }"] {
        let e = parse("x", &format!("nfa x {{initial:q q:a=[{suffix}")).unwrap_err();
        assert_eq!(e[0].code, "SYN002");
        assert!(e[0].message.contains('['))
    }
    assert_eq!(
        parse("x", "nfa x {initial:q q:a=[]}").unwrap_err()[0].code,
        "SYN001"
    )
}
#[test]
fn distinguish_literal_eps() {
    let e = parse(
        "x",
        r#"enfa x { initial:q final:q q:eps=q, eps=q, "eps"=q, "eps"=q }"#,
    )
    .unwrap_err();
    assert_eq!(e.len(), 2);
    assert_ne!(e[0].message, e[1].message);
    assert!(e[1].message.contains("\"eps\""))
}
#[test]
fn json_and_source_roundtrip() {
    for s in [
        DFA,
        NFA,
        EMPTY,
        EPS,
        "nfa á {initial:ñ final:[] ñ:\"🌊\"=ñ}",
    ] {
        let m = model(s);
        let json = export_json(&m).unwrap();
        assert_eq!(import_json(&json).unwrap(), m);
        assert!(import_json(&json.replace("\"version\":1", "\"version\":2")).is_err());
        let fmt = emit(&m).unwrap();
        assert_eq!(model(&fmt), m);
        assert_eq!(emit(&model(&fmt)).unwrap(), fmt)
    }
}
#[test]
fn malformed_models() {
    let mut m = model(DFA);
    m.transitions.pop();
    assert!(validate(&m).is_err());
    assert!(!accepts(&m, &[]));
    let mut m = model(EPS);
    m.initial = StateId("wrong".into());
    assert!(Session::new(&m, &[], Limits::default()).is_err());
    let mut m = model(NFA);
    m.transitions[0].to.push(StateId("lost".into()));
    assert!(export_json(&m).is_err());
    assert!(
        import_json(
            &export_json(&model(DFA))
                .unwrap()
                .replace("\"initial\":\"even\"", "\"initial\":\"other\"")
        )
        .is_err()
    )
}
#[test]
fn budgets_and_reset() {
    let m = model(EPS);
    let word = [Symbol("eps".into())];
    let mut s = Session::new(&m, &word, Limits::default()).unwrap();
    assert_eq!(s.current().epsilon.len(), 2);
    s.cancel();
    assert_eq!(s.step().outcome, Outcome::Cancelled);
    s.reset();
    assert_eq!(s.step().outcome, Outcome::Accepted);
    assert_eq!(
        Session::new(
            &m,
            &word,
            Limits {
                steps: 0,
                work: 100
            }
        )
        .unwrap()
        .step()
        .outcome,
        Outcome::Limit
    );
    assert_eq!(
        Session::new(&m, &word, Limits { steps: 1, work: 1 })
            .unwrap()
            .current()
            .outcome,
        Outcome::Limit
    );
}
#[test]
fn report_positions_and_limits() {
    let s = "nfa á {\r\ninitial:ñ final:ñ ñ:á=ñ}";
    let r = report(s, "á", 1);
    assert_eq!(r["outcome"], "Accepted");
    let offset = r["spans"]["edges"][0]["start"].as_u64().unwrap() as usize;
    assert!(s[offset..].starts_with("á=ñ"));
    assert_eq!(report(s, "á", 0)["outcome"], "Limit");
    assert_eq!(report(s, "\"", 1)["outcome"], "Error");
    assert_eq!(report(&"x".repeat(65537), "", 1)["outcome"], "Limit")
}
#[test]
fn complete_is_idempotent() {
    let m = model("nfa x {initial:sink final:q sink:a=q}");
    let c = complete(&m).unwrap();
    assert_eq!(c.states.len(), 3);
    assert_eq!(complete(&c).unwrap(), c);
    assert_eq!(complete(&model(EMPTY)).unwrap(), model(EMPTY));
    assert!(complete(&model(NFA)).is_err())
}
#[test]
fn conversion_preserves_language() {
    for src in [
        DFA,
        NFA,
        EPS,
        EMPTY,
        "enfa x {initial:a final:c a:eps=b b:eps=a,ab=[b,c] c:u=c}",
    ] {
        let m = model(src);
        let n = eliminate_epsilon(&m).unwrap();
        let d = determinize(&m, 128).unwrap();
        let min = minimize(&d.model).unwrap();
        assert_eq!(minimize(&min.model).unwrap().model, min.model);
        assert!(determinize(&m, 0).is_err());
        let mut words = vec![vec![]];
        for _ in 0..6 {
            let mut more = vec![];
            for w in &words {
                for converted in [&n, &d.model, &min.model] {
                    assert_eq!(accepts(&m, w), accepts(converted, w))
                }
                for a in &m.alphabet {
                    let mut v = w.clone();
                    v.push(a.clone());
                    more.push(v)
                }
            }
            words = more
        }
    }
}
#[test]
fn minimal_classes() {
    let m = model("dfa x {initial:s final:a,b s:x=a a:x=b b:x=a dead:x=dead}");
    let min = minimize(&m).unwrap();
    assert_eq!(min.model.states.len(), 2);
    assert_eq!(min.origins[1].len(), 2);
    assert_eq!(minimize(&model(DFA)).unwrap().model.states.len(), 2)
}
#[test]
fn truncated_corpus() {
    for s in [DFA, EPS, NFA, "\r\n🌊\0\"[", EMPTY] {
        for (i, _) in s.char_indices() {
            let cut = &s[..i];
            if let Err(e) = parse("test", cut) {
                for d in e {
                    let _ = render_diagnostic("test", cut, &d);
                }
            }
            let _ = input::parse_input(cut, &[]);
            let _ = import_json(cut);
            let _ = report(cut, "", 5);
        }
    }
}
