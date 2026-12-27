use crate::*;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fmt::Write};

fn identifier(s: &str) -> bool {
    let (tokens, errors) = lexer::lex(s);
    errors.is_empty() && matches!(&tokens[0].kind,lexer::TokenKind::Identifier(id) if id==s)
}
fn literal(s: &Symbol) -> Result<String, String> {
    if s.0.contains(['"', '\n', '\r']) {
        return Err("symbol contains an unrepresentable quote or newline".into());
    }
    Ok(format!("\"{}\"", s.0))
}
fn list(items: Vec<String>) -> String {
    if items.is_empty() {
        "[]".into()
    } else {
        items.join(", ")
    }
}
/// Canonical source. Comments and editor metadata are intentionally omitted.
/// State rows preserve even unreachable states. The parser checks family rules.
pub fn emit(m: &Automaton) -> Result<String, String> {
    let states: HashSet<_> = m.states.iter().collect();
    if !identifier(&m.name)
        || states.len() != m.states.len()
        || m.states.iter().any(|s| !identifier(&s.0))
    {
        return Err("invalid name or duplicate state".into());
    }
    if !states.contains(&m.initial)
        || m.finals.iter().any(|s| !states.contains(s))
        || m.finals.iter().collect::<HashSet<_>>().len() != m.finals.len()
    {
        return Err("unknown initial/final or repeated final".into());
    }
    let mut out = format!("{} {} {{\n", format!("{:?}", m.kind).to_lowercase(), m.name);
    for q in &m.states {
        writeln!(out, "    {}: []", q.0).unwrap();
    }
    writeln!(
        out,
        "    alphabet: {}",
        list(m.alphabet.iter().map(literal).collect::<Result<_, _>>()?)
    )
    .unwrap();
    writeln!(
        out,
        "    initial: {}\n    final: {}",
        m.initial.0,
        list(m.finals.iter().map(|s| s.0.clone()).collect())
    )
    .unwrap();
    for t in &m.transitions {
        if t.to.is_empty() || !states.contains(&t.from) || t.to.iter().any(|s| !states.contains(s))
        {
            return Err("empty or unknown endpoint".into());
        }
        let dest = list(t.to.iter().map(|s| s.0.clone()).collect());
        let label = match &t.input {
            Some(s) => literal(s)?,
            None => "eps".to_owned(),
        };
        writeln!(
            out,
            "    {}: {}={}",
            t.from.0,
            label,
            if t.to.len() > 1 {
                format!("[{dest}]")
            } else {
                dest
            }
        )
        .unwrap();
        if out.len() > MAX_SOURCE {
            return Err("formatted source exceeds limit".into());
        }
    }
    out.push_str("}\n");
    parse("model", &out).map_err(|errors| errors[0].message.clone())?;
    Ok(out)
}
/// Verify mathematical invariants. Only emission requires DSL identifiers.
pub fn validate(m: &Automaton) -> Result<(), String> {
    let states: HashSet<_> = m.states.iter().collect();
    let alphabet: HashSet<_> = m.alphabet.iter().collect();
    if states.len() != m.states.len()
        || alphabet.len() != m.alphabet.len()
        || !states.contains(&m.initial)
        || m.finals.iter().any(|s| !states.contains(s))
        || m.finals.iter().collect::<HashSet<_>>().len() != m.finals.len()
    {
        return Err("invalid states, initial, finals or alphabet".into());
    }
    let mut seen = HashSet::new();
    for t in &m.transitions {
        if !states.contains(&t.from)
            || t.to.iter().any(|q| !states.contains(q))
            || t.to.iter().collect::<HashSet<_>>().len() != t.to.len()
            || !seen.insert((&t.from, &t.input))
        {
            return Err("duplicate transition or invalid endpoint".into());
        }
        match &t.input {
            None if m.kind != AutomatonKind::Enfa => return Err("epsilon requires enfa".into()),
            Some(s) if !alphabet.contains(s) => return Err("symbol outside alphabet".into()),
            _ => (),
        }
        if m.kind == AutomatonKind::Dfa && t.to.len() != 1 {
            return Err("non-deterministic dfa".into());
        }
    }
    if m.kind == AutomatonKind::Dfa && states.len().checked_mul(alphabet.len()) != Some(seen.len())
    {
        return Err("incomplete dfa".into());
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document<T> {
    version: u8,
    model: T,
}
/// Encode a validated model with stable array order.
pub fn export_json(m: &Automaton) -> Result<String, String> {
    validate(m)?;
    let json = serde_json::to_string(&Document {
        version: 1,
        model: m,
    })
    .map_err(|e| e.to_string())?;
    if json.len() > MAX_SOURCE * 8 {
        return Err("JSON exceeds limit".into());
    }
    Ok(json)
}
/// Reject unknown versions and invalid models before simulation.
pub fn import_json(json: &str) -> Result<Automaton, String> {
    if json.len() > MAX_SOURCE * 8 {
        return Err("JSON exceeds limit".into());
    }
    let doc: Document<Automaton> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if doc.version != 1 {
        return Err("unsupported model version".into());
    }
    validate(&doc.model)?;
    Ok(doc.model)
}
