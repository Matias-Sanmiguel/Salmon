//! Bounded transformations. State order and alphabet order break ties.
use crate::*;
use std::collections::{HashMap, HashSet};

/// `origins[i]` lists the original states represented by `model.states[i]`.
#[derive(Debug)]
pub struct Transformation {
    pub model: Automaton,
    pub origins: Vec<Vec<StateId>>,
}

fn bounds(m: &Automaton) -> Result<(), String> {
    validate(m)?;
    if m.states.len() > 128
        || m.alphabet.len() > 32
        || m.states.iter().any(|s| s.0.len() > 256)
        || m.alphabet.iter().any(|s| s.0.len() > 256)
    {
        return Err("limit: expected <=128 states, <=32 symbols and labels <=256 bytes".into());
    }
    Ok(())
}
/// A partial deterministic table is supplied as an NFA, never as an invalid DFA.
pub fn complete(m: &Automaton) -> Result<Automaton, String> {
    bounds(m)?;
    if m.transitions
        .iter()
        .any(|t| t.input.is_none() || t.to.len() != 1)
    {
        return Err("expected a partial deterministic table".into());
    }
    let mut out = m.clone();
    out.kind = AutomatonKind::Dfa;
    let seen: HashSet<_> = m
        .transitions
        .iter()
        .map(|t| (&t.from, t.input.as_ref().unwrap()))
        .collect();
    if seen.len() < m.states.len() * m.alphabet.len() {
        let mut sink = StateId("sink".into());
        while m.states.contains(&sink) {
            sink.0.push('_')
        }
        out.states.push(sink.clone());
        for q in &out.states {
            for a in &out.alphabet {
                if !seen.contains(&(q, a)) {
                    out.transitions.push(Transition {
                        from: q.clone(),
                        input: Some(a.clone()),
                        to: vec![sink.clone()],
                    })
                }
            }
        }
    }
    validate(&out)?;
    Ok(out)
}

// Bit i represents the i-th state. Compute transitive closure once, then
// reuse closure(move(closure(q), a)) in both transformations.
struct Table {
    start: u128,
    finals: u128,
    moves: Vec<Vec<u128>>,
}
fn members(mut bits: u128) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if bits == 0 {
            return None;
        }
        let i = bits.trailing_zeros();
        bits &= bits - 1;
        Some(i as usize)
    })
}
impl Table {
    fn new(m: &Automaton) -> Result<Self, String> {
        bounds(m)?;
        let ids: HashMap<_, _> = m.states.iter().enumerate().map(|(i, q)| (q, i)).collect();
        let mask = |qs: &[StateId]| qs.iter().fold(0u128, |b, q| b | (1u128 << ids[q]));
        let n = m.states.len();
        let mut closure: Vec<_> = (0..n).map(|i| 1u128 << i).collect();
        let mut raw = vec![vec![0u128; m.alphabet.len()]; n];
        for t in &m.transitions {
            let i = ids[&t.from];
            if let Some(s) = &t.input {
                raw[i][m.alphabet.iter().position(|a| a == s).unwrap()] = mask(&t.to)
            } else {
                closure[i] |= mask(&t.to)
            }
        }
        for k in 0..n {
            let reachable = closure[k];
            for c in &mut closure {
                if *c & (1 << k) != 0 {
                    *c |= reachable
                }
            }
        }
        let mut finals = 0;
        let f = mask(&m.finals);
        let mut moves = vec![vec![0; m.alphabet.len()]; n];
        for (i, &set) in closure.iter().enumerate() {
            if set & f != 0 {
                finals |= 1 << i
            }
            for (a, dest) in moves[i].iter_mut().enumerate() {
                let next = members(set).fold(0, |b, j| b | raw[j][a]);
                *dest = members(next).fold(0, |b, j| b | closure[j]);
            }
        }
        Ok(Self {
            start: closure[ids[&m.initial]],
            finals,
            moves,
        })
    }
}
fn subset(m: &Automaton, bits: u128) -> Vec<StateId> {
    members(bits).map(|i| m.states[i].clone()).collect()
}
/// Remove epsilon while retaining all original states.
pub fn eliminate_epsilon(m: &Automaton) -> Result<Automaton, String> {
    let table = Table::new(m)?;
    let mut out = m.clone();
    out.kind = AutomatonKind::Nfa;
    out.finals = subset(m, table.finals);
    out.transitions.clear();
    let mut count = 0;
    for (i, row) in table.moves.iter().enumerate() {
        for (a, &dest) in row.iter().enumerate() {
            if dest != 0 {
                count += dest.count_ones();
                if count > 32768 {
                    return Err("limit: too many destinations".into());
                }
                out.transitions.push(Transition {
                    from: m.states[i].clone(),
                    input: Some(m.alphabet[a].clone()),
                    to: subset(m, dest),
                })
            }
        }
    }
    validate(&out)?;
    Ok(out)
}
fn id(i: usize) -> StateId {
    StateId(format!("q{i}"))
}
fn build(
    m: &Automaton,
    groups: Vec<u128>,
    rows: Vec<Vec<usize>>,
    finals: u128,
) -> Result<Transformation, String> {
    let mut out = Automaton {
        name: m.name.clone(),
        kind: AutomatonKind::Dfa,
        initial: id(0),
        states: (0..groups.len()).map(id).collect(),
        finals: vec![],
        transitions: vec![],
        alphabet: m.alphabet.clone(),
    };
    for (i, row) in rows.iter().enumerate() {
        if groups[i] & finals != 0 {
            out.finals.push(id(i))
        }
        for (a, &j) in row.iter().enumerate() {
            out.transitions.push(Transition {
                from: id(i),
                input: Some(m.alphabet[a].clone()),
                to: vec![id(j)],
            })
        }
    }
    validate(&out)?;
    Ok(Transformation {
        model: out,
        origins: groups.into_iter().map(|g| subset(m, g)).collect(),
    })
}
/// Breadth-first reachable subsets, including the empty sink if reached.
pub fn determinize(m: &Automaton, budget: usize) -> Result<Transformation, String> {
    let t = Table::new(m)?;
    let mut sets = vec![t.start];
    let mut ids = HashMap::from([(t.start, 0)]);
    let mut rows = vec![];
    while rows.len() < sets.len() {
        if sets.len() > budget.min(128) {
            return Err("limit: subset budget exhausted".into());
        }
        let q = sets[rows.len()];
        let mut row = vec![];
        for (a, _) in m.alphabet.iter().enumerate() {
            let next = members(q).fold(0, |b, i| b | t.moves[i][a]);
            let j = *ids.entry(next).or_insert_with(|| {
                sets.push(next);
                sets.len() - 1
            });
            row.push(j)
        }
        rows.push(row)
    }
    build(m, sets, rows, t.finals)
}
/// Discard unreachable states, then refine by finality and successor classes.
pub fn minimize(m: &Automaton) -> Result<Transformation, String> {
    if m.kind != AutomatonKind::Dfa {
        return Err("minimize requires a complete dfa".into());
    }
    let t = Table::new(m)?;
    let mut order = vec![t.start.trailing_zeros() as usize];
    let mut seen = t.start;
    let mut pos = 0;
    while pos < order.len() {
        for &dest in &t.moves[order[pos]] {
            if seen & dest == 0 {
                seen |= dest;
                order.push(dest.trailing_zeros() as usize)
            }
        }
        pos += 1;
    }
    let mut class = vec![0; m.states.len()];
    loop {
        let mut groups = vec![];
        let mut rows = vec![];
        let mut by_signature = HashMap::new();
        let mut next = class.clone();
        for &i in &order {
            let row: Vec<_> = t.moves[i]
                .iter()
                .map(|d| class[d.trailing_zeros() as usize])
                .collect();
            let c = *by_signature
                .entry((t.finals & (1 << i) != 0, row.clone()))
                .or_insert_with(|| {
                    rows.push(row);
                    groups.push(0);
                    groups.len() - 1
                });
            groups[c] |= 1u128 << i;
            next[i] = c
        }
        if class == next {
            return build(m, groups, rows, t.finals);
        }
        class = next;
    }
}
