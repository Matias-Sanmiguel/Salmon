use crate::{ast::AstItem, *};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Produce a bounded snapshot for a single source revision.
pub fn report(source: &str, word: &str, steps: usize) -> Value {
    if source.len() > MAX_SOURCE || word.len() > MAX_SOURCE {
        return json!({"version":1,"outcome":"Limit"});
    }
    let (tokens, mut errors) = lexer::lex(source);
    let tree = match parser::parse_tokens(&tokens) {
        Ok(t) if errors.is_empty() => t,
        other => {
            if let Err(e) = other {
                errors.extend(e)
            }
            errors.truncate(64);
            return json!({"version":1,"outcome":"Error","errors":errors});
        }
    };
    if !tree.kind.value.is_finite() {
        return machine_report(source, word, steps, tree);
    }
    let mut states = BTreeMap::new();
    let mut edges = vec![];
    for item in &tree.items {
        match item {
            AstItem::State(q) => {
                states.insert(q.name.value.clone(), q.name.span);
                for t in &q.transitions {
                    edges.push(t.span);
                    for d in &t.destinations {
                        states.entry(d.value.clone()).or_insert(d.span);
                    }
                }
            }
            AstItem::Initial { state, .. } => {
                states.entry(state.value.clone()).or_insert(state.span);
            }
            AstItem::Final { states: qs, .. } => {
                for q in qs {
                    states.entry(q.value.clone()).or_insert(q.span);
                }
            }
            _ => (),
        }
    }
    let m = match semantic::analyze(tree) {
        Ok(m) => m,
        Err(mut e) => {
            e.truncate(64);
            return json!({"version":1,"outcome":"Error","errors":e});
        }
    };
    let spans: Vec<_> = m.states.iter().map(|q| states.get(&q.0)).collect();
    let mut response = json!({"version":1,"model":m,"spans":{"states":spans,"edges":edges}});
    let word = match input::parse_input(word, &m.alphabet) {
        Ok(w) => w,
        Err(e) => {
            response["outcome"] = json!("Error");
            response["message"] = json!(e.to_string());
            return response;
        }
    };
    let mut session = Session::trusted(
        &m,
        &word,
        Limits {
            steps: steps.min(4096),
            ..Limits::default()
        },
    );
    let mut frames = vec![];
    loop {
        let f = session.current();
        frames.push(f.clone());
        if f.outcome != Outcome::Running {
            break;
        }
        session.step();
    }
    response["word"] = json!(word);
    response["frames"] = json!(frames);
    response["outcome"] = json!(session.current().outcome);
    response
}

fn machine_report(source: &str, word: &str, steps: usize, tree: crate::ast::AstAutomaton) -> Value {
    let _ = source;
    let mut states = BTreeMap::new();
    let mut edges = vec![];
    for item in &tree.items {
        match item {
            AstItem::State(q) => {
                states.entry(q.name.value.clone()).or_insert(q.name.span);
                for t in &q.transitions {
                    edges.push(t.span);
                    for d in &t.destinations {
                        states.entry(d.value.clone()).or_insert(d.span);
                    }
                }
            }
            AstItem::StateOutput { state, .. } => {
                states.entry(state.value.clone()).or_insert(state.span);
            }
            AstItem::Initial { state, .. } => {
                states.entry(state.value.clone()).or_insert(state.span);
            }
            AstItem::Final { states: qs, .. }
            | AstItem::AcceptStates { states: qs, .. }
            | AstItem::RejectStates { states: qs, .. } => {
                for q in qs {
                    states.entry(q.value.clone()).or_insert(q.span);
                }
            }
            _ => (),
        }
    }
    let machine = match crate::family::analyze_machine(tree) {
        Ok(m) => m,
        Err(mut e) => {
            e.truncate(64);
            return json!({"version":2,"outcome":"Error","errors":e});
        }
    };
    let names: Vec<String> = machine_states(&machine);
    let spans: Vec<_> = names.iter().map(|q| states.get(q)).collect();
    let mut response = json!({
        "version": 2,
        "model": machine_view(&machine),
        "spans": {"states": spans, "edges": edges}
    });
    let word = match input::parse_input(word, machine.alphabet()) {
        Ok(w) => w,
        Err(e) => {
            response["outcome"] = json!("Error");
            response["message"] = json!(e.to_string());
            return response;
        }
    };
    let mut session = match crate::MachineSession::new(
        &machine,
        &word,
        Limits {
            steps: steps.min(4096),
            ..Limits::default()
        },
    ) {
        Ok(s) => s,
        Err(message) => {
            response["outcome"] = json!("Error");
            response["message"] = json!(message);
            return response;
        }
    };
    let mut frames = vec![];
    loop {
        let f = session.current();
        frames.push(f.clone());
        if f.outcome != Outcome::Running {
            break;
        }
        session.step();
    }
    response["word"] = json!(word);
    response["frames"] = json!(frames);
    response["outcome"] = json!(session.current().outcome);
    response
}

fn machine_states(machine: &Machine) -> Vec<String> {
    match machine {
        Machine::Dfa(m) | Machine::Nfa(m) | Machine::Enfa(m) => {
            m.states.iter().map(|s| s.0.clone()).collect()
        }
        Machine::Mealy(m) | Machine::Moore(m) => m.states.iter().map(|s| s.0.clone()).collect(),
        Machine::Npda(m) | Machine::Dpda(m) => m.states.iter().map(|s| s.0.clone()).collect(),
        Machine::Tm(m) | Machine::Ntm(m) | Machine::Mtm(m) => {
            m.states.iter().map(|s| s.0.clone()).collect()
        }
    }
}

fn machine_view(machine: &Machine) -> Value {
    let states = machine_states(machine);
    let (kind, name, initial, finals, transitions) = match machine {
        Machine::Mealy(m) | Machine::Moore(m) => (
            machine.family().keyword().to_string(),
            m.name.clone(),
            m.initial.0.clone(),
            vec![],
            m.transitions
                .iter()
                .map(|t| {
                    json!({
                        "from": t.from.0,
                        "input": t.input.0,
                        "to": [t.to.0.clone()],
                        "output": t.output.as_ref().map(|s| s.0.clone()),
                    })
                })
                .collect::<Vec<_>>(),
        ),
        Machine::Npda(m) | Machine::Dpda(m) => (
            machine.family().keyword().to_string(),
            m.name.clone(),
            m.initial.0.clone(),
            m.finals.iter().map(|s| s.0.clone()).collect(),
            m.transitions
                .iter()
                .map(|t| {
                    json!({
                        "from": t.from.0,
                        "input": t.input.as_ref().map(|s| s.0.clone()),
                        "to": [t.to.0.clone()],
                        "pop": t.pop.0,
                        "push": t.push.iter().map(|s| s.0.clone()).collect::<Vec<_>>(),
                    })
                })
                .collect::<Vec<_>>(),
        ),
        Machine::Tm(m) | Machine::Ntm(m) | Machine::Mtm(m) => (
            machine.family().keyword().to_string(),
            m.name.clone(),
            m.initial.0.clone(),
            m.accept.iter().map(|s| s.0.clone()).collect(),
            m.transitions
                .iter()
                .map(|t| {
                    json!({
                        "from": t.from.0,
                        "input": t.read.iter().map(|s| s.0.clone()).collect::<Vec<_>>().join(","),
                        "to": t.to.iter().map(|s| s.0.clone()).collect::<Vec<_>>(),
                        "write": t.write.iter().map(|s| s.0.clone()).collect::<Vec<_>>(),
                        "moves": t.moves,
                    })
                })
                .collect::<Vec<_>>(),
        ),
        _ => unreachable!(),
    };
    let mut view = json!({
        "kind": kind,
        "name": name,
        "states": states,
        "alphabet": machine.alphabet(),
        "initial": initial,
        "finals": finals,
        "transitions": transitions,
    });
    match machine {
        Machine::Mealy(m) | Machine::Moore(m) => {
            view["output"] = json!(m.output);
            view["state_output"] = json!(m.state_output);
        }
        Machine::Npda(m) | Machine::Dpda(m) => {
            view["stackAlphabet"] = json!(m.stack);
            view["start"] = json!(m.start);
            view["accept"] = json!(m.accept);
        }
        Machine::Tm(m) | Machine::Ntm(m) | Machine::Mtm(m) => {
            view["tapeAlphabet"] = json!(m.tape);
            view["blank"] = json!(m.blank);
            view["tapes"] = json!(m.tapes);
            view["reject"] = json!(m.reject);
        }
        _ => {}
    }
    view
}
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn evaluate(source: &str, word: &str, steps: u32) -> String {
    report(source, word, steps as usize).to_string()
}
