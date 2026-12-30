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

/// Structural checks for every family. Finite automata reuse [validate].
pub fn validate_machine(machine: &Machine) -> Result<(), String> {
    match machine {
        Machine::Dfa(m) | Machine::Nfa(m) | Machine::Enfa(m) => validate(m),
        Machine::Mealy(m) | Machine::Moore(m) => {
            validate_transducer(m, matches!(machine, Machine::Moore(_)))
        }
        Machine::Npda(m) | Machine::Dpda(m) => validate_pda(m, matches!(machine, Machine::Dpda(_))),
        Machine::Tm(m) | Machine::Ntm(m) | Machine::Mtm(m) => {
            validate_tm(m, matches!(machine, Machine::Ntm(_)))
        }
    }
}

fn known_states(states: &[StateId]) -> Result<HashSet<&StateId>, String> {
    let set: HashSet<_> = states.iter().collect();
    if set.len() != states.len() {
        return Err("duplicate state".into());
    }
    Ok(set)
}

fn validate_transducer(m: &Transducer, moore: bool) -> Result<(), String> {
    let states = known_states(&m.states)?;
    if !states.contains(&m.initial) {
        return Err("unknown initial".into());
    }
    if moore && m.state_output.len() != m.states.len() {
        return Err("moore output missing".into());
    }
    let alphabet: HashSet<_> = m.alphabet.iter().collect();
    let mut seen = HashSet::new();
    for edge in &m.transitions {
        if !states.contains(&edge.from) || !states.contains(&edge.to) {
            return Err("unknown endpoint".into());
        }
        if !alphabet.contains(&edge.input) {
            return Err("symbol outside alphabet".into());
        }
        if !seen.insert((&edge.from, &edge.input)) {
            return Err("duplicate transition".into());
        }
        if !moore && edge.output.is_none() {
            return Err("mealy output missing".into());
        }
    }
    Ok(())
}

fn validate_pda(m: &Pushdown, deterministic: bool) -> Result<(), String> {
    let states = known_states(&m.states)?;
    if !states.contains(&m.initial) || m.finals.iter().any(|s| !states.contains(s)) {
        return Err("unknown initial or final".into());
    }
    if !m.stack.contains(&m.start) {
        return Err("start symbol outside stack alphabet".into());
    }
    let alphabet: HashSet<_> = m.alphabet.iter().collect();
    let stack: HashSet<_> = m.stack.iter().collect();
    let mut seen = HashSet::new();
    let mut eps = HashSet::new();
    let mut read = HashSet::new();
    for edge in &m.transitions {
        if !states.contains(&edge.from) || !states.contains(&edge.to) {
            return Err("unknown endpoint".into());
        }
        if let Some(input) = &edge.input
            && !alphabet.contains(input)
        {
            return Err("symbol outside alphabet".into());
        }
        if !stack.contains(&edge.pop) || edge.push.iter().any(|s| !stack.contains(s)) {
            return Err("stack symbol outside alphabet".into());
        }
        if deterministic {
            if !seen.insert((&edge.from, &edge.input, &edge.pop)) {
                return Err("nondeterministic dpda".into());
            }
            if edge.input.is_none() {
                eps.insert((&edge.from, &edge.pop));
            } else {
                read.insert((&edge.from, &edge.pop));
            }
        }
    }
    if deterministic && eps.intersection(&read).next().is_some() {
        return Err("dpda epsilon conflict".into());
    }
    Ok(())
}

fn validate_tm(m: &Turing, nondeterministic: bool) -> Result<(), String> {
    let states = known_states(&m.states)?;
    if m.tapes == 0 || m.tapes > 8 {
        return Err("invalid tape count".into());
    }
    if !states.contains(&m.initial)
        || m.accept.iter().any(|s| !states.contains(s))
        || m.reject.iter().any(|s| !states.contains(s))
    {
        return Err("unknown initial, accept or reject".into());
    }
    if !m.tape.contains(&m.blank) {
        return Err("blank outside tape alphabet".into());
    }
    let tape: HashSet<_> = m.tape.iter().collect();
    let mut seen = HashSet::new();
    for edge in &m.transitions {
        if edge.read.len() != m.tapes || edge.write.len() != m.tapes || edge.moves.len() != m.tapes
        {
            return Err("transition arity mismatch".into());
        }
        if !states.contains(&edge.from)
            || edge.to.iter().any(|s| !states.contains(s))
            || edge.to.is_empty()
        {
            return Err("unknown endpoint".into());
        }
        if edge
            .read
            .iter()
            .chain(edge.write.iter())
            .any(|s| !tape.contains(s))
        {
            return Err("symbol outside tape alphabet".into());
        }
        if !nondeterministic && (edge.to.len() != 1 || !seen.insert((&edge.from, &edge.read))) {
            return Err("nondeterministic turing transition".into());
        }
    }
    Ok(())
}

fn emit_list(items: impl IntoIterator<Item = String>) -> String {
    let items: Vec<_> = items.into_iter().collect();
    if items.is_empty() {
        "[]".into()
    } else {
        items.join(", ")
    }
}

/// Canonical source for any validated family.
pub fn emit_machine(machine: &Machine) -> Result<String, String> {
    validate_machine(machine)?;
    match machine {
        Machine::Dfa(m) | Machine::Nfa(m) | Machine::Enfa(m) => emit(m),
        Machine::Mealy(m) => emit_mealy(m),
        Machine::Moore(m) => emit_moore(m),
        Machine::Npda(m) => emit_pda(m, "npda"),
        Machine::Dpda(m) => emit_pda(m, "dpda"),
        Machine::Tm(m) => emit_tm(m, "tm"),
        Machine::Ntm(m) => emit_tm(m, "ntm"),
        Machine::Mtm(m) => emit_tm(m, "mtm"),
    }
}

fn emit_mealy(m: &Transducer) -> Result<String, String> {
    let mut out = format!("mealy {} {{\n", m.name);
    writeln!(
        out,
        "    alphabet: {}",
        emit_list(
            m.alphabet
                .iter()
                .map(literal)
                .collect::<Result<Vec<_>, _>>()?
        )
    )
    .unwrap();
    writeln!(
        out,
        "    output: {}",
        emit_list(
            m.output
                .iter()
                .map(literal)
                .collect::<Result<Vec<_>, _>>()?
        )
    )
    .unwrap();
    writeln!(out, "    initial: {}", m.initial.0).unwrap();
    for state in &m.states {
        writeln!(out, "    {}: []", state.0).unwrap();
    }
    for edge in &m.transitions {
        writeln!(
            out,
            "    {}: {}={}/{}",
            edge.from.0,
            literal(&edge.input)?,
            edge.to.0,
            literal(edge.output.as_ref().unwrap())?
        )
        .unwrap();
    }
    out.push_str("}\n");
    reparse(&out)?;
    Ok(out)
}

fn emit_moore(m: &Transducer) -> Result<String, String> {
    let mut out = format!("moore {} {{\n", m.name);
    writeln!(
        out,
        "    alphabet: {}",
        emit_list(
            m.alphabet
                .iter()
                .map(literal)
                .collect::<Result<Vec<_>, _>>()?
        )
    )
    .unwrap();
    writeln!(
        out,
        "    output: {}",
        emit_list(
            m.output
                .iter()
                .map(literal)
                .collect::<Result<Vec<_>, _>>()?
        )
    )
    .unwrap();
    writeln!(out, "    initial: {}", m.initial.0).unwrap();
    for (state, symbol) in m.states.iter().zip(m.state_output.iter()) {
        writeln!(out, "    {}: {}", state.0, literal(symbol)?).unwrap();
    }
    for edge in &m.transitions {
        writeln!(
            out,
            "    {}: {}={}",
            edge.from.0,
            literal(&edge.input)?,
            edge.to.0
        )
        .unwrap();
    }
    out.push_str("}\n");
    reparse(&out)?;
    Ok(out)
}

fn emit_pda(m: &Pushdown, kind: &str) -> Result<String, String> {
    let mut out = format!("{kind} {} {{\n", m.name);
    writeln!(
        out,
        "    alphabet: {}",
        emit_list(
            m.alphabet
                .iter()
                .map(literal)
                .collect::<Result<Vec<_>, _>>()?
        )
    )
    .unwrap();
    writeln!(
        out,
        "    stack: {}",
        emit_list(m.stack.iter().map(literal).collect::<Result<Vec<_>, _>>()?)
    )
    .unwrap();
    writeln!(out, "    start: {}", literal(&m.start)?).unwrap();
    writeln!(
        out,
        "    accept: {}",
        match m.accept {
            AcceptMode::Final => "final",
            AcceptMode::Empty => "empty",
        }
    )
    .unwrap();
    writeln!(out, "    initial: {}", m.initial.0).unwrap();
    writeln!(
        out,
        "    final: {}",
        emit_list(m.finals.iter().map(|s| s.0.clone()))
    )
    .unwrap();
    for state in &m.states {
        writeln!(out, "    {}: []", state.0).unwrap();
    }
    for edge in &m.transitions {
        let input = match &edge.input {
            Some(s) => literal(s)?,
            None => "eps".into(),
        };
        let push = if edge.push.is_empty() {
            "[]".into()
        } else if edge.push.len() == 1 {
            literal(&edge.push[0])?
        } else {
            format!(
                "[{}]",
                edge.push
                    .iter()
                    .map(literal)
                    .collect::<Result<Vec<_>, _>>()?
                    .join(", ")
            )
        };
        writeln!(
            out,
            "    {}: {}/{}={}/{}",
            edge.from.0,
            input,
            literal(&edge.pop)?,
            edge.to.0,
            push
        )
        .unwrap();
    }
    out.push_str("}\n");
    reparse(&out)?;
    Ok(out)
}

fn emit_tm(m: &Turing, kind: &str) -> Result<String, String> {
    let mut out = format!("{kind} {} {{\n", m.name);
    if kind == "mtm" {
        writeln!(out, "    tapes: {}", m.tapes).unwrap();
    }
    writeln!(
        out,
        "    alphabet: {}",
        emit_list(
            m.alphabet
                .iter()
                .map(literal)
                .collect::<Result<Vec<_>, _>>()?
        )
    )
    .unwrap();
    writeln!(
        out,
        "    tape: {}",
        emit_list(m.tape.iter().map(literal).collect::<Result<Vec<_>, _>>()?)
    )
    .unwrap();
    writeln!(out, "    blank: {}", literal(&m.blank)?).unwrap();
    writeln!(out, "    initial: {}", m.initial.0).unwrap();
    writeln!(
        out,
        "    accept: {}",
        emit_list(m.accept.iter().map(|s| s.0.clone()))
    )
    .unwrap();
    writeln!(
        out,
        "    reject: {}",
        emit_list(m.reject.iter().map(|s| s.0.clone()))
    )
    .unwrap();
    for state in &m.states {
        writeln!(out, "    {}: []", state.0).unwrap();
    }
    for edge in &m.transitions {
        let reads = edge
            .read
            .iter()
            .map(literal)
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        let writes = edge
            .write
            .iter()
            .map(literal)
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        let moves = edge
            .moves
            .iter()
            .map(|mv| match mv {
                HeadMove::Left => "L",
                HeadMove::Right => "R",
                HeadMove::Stay => "S",
            })
            .collect::<Vec<_>>()
            .join(", ");
        let dest = if edge.to.len() == 1 {
            edge.to[0].0.clone()
        } else {
            format!(
                "[{}]",
                edge.to
                    .iter()
                    .map(|s| s.0.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        writeln!(
            out,
            "    {}: {reads} = {writes} / {moves} / {dest}",
            edge.from.0
        )
        .unwrap();
    }
    out.push_str("}\n");
    reparse(&out)?;
    Ok(out)
}

fn reparse(source: &str) -> Result<(), String> {
    if source.len() > MAX_SOURCE {
        return Err("formatted source exceeds limit".into());
    }
    crate::parse_machine("model", source).map_err(|errors| errors[0].message.clone())?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MachineDocument {
    version: u8,
    model: Machine,
}

pub fn export_machine_json(machine: &Machine) -> Result<String, String> {
    if let Some(finite) = machine.finite() {
        return export_json(finite);
    }
    validate_machine(machine)?;
    let json = serde_json::to_string(&MachineDocument {
        version: 2,
        model: machine.clone(),
    })
    .map_err(|e| e.to_string())?;
    if json.len() > MAX_SOURCE * 8 {
        return Err("JSON exceeds limit".into());
    }
    Ok(json)
}

pub fn import_machine_json(json: &str) -> Result<Machine, String> {
    if json.len() > MAX_SOURCE * 8 {
        return Err("JSON exceeds limit".into());
    }
    if let Ok(finite) = import_json(json) {
        return Ok(Machine::from_automaton(finite));
    }
    let doc: MachineDocument = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if doc.version != 2 {
        return Err("unsupported model version".into());
    }
    validate_machine(&doc.model)?;
    Ok(doc.model)
}
