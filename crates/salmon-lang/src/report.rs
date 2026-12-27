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
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn evaluate(source: &str, word: &str, steps: u32) -> String {
    report(source, word, steps as usize).to_string()
}
