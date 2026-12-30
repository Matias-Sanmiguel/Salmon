use crate::{Automaton, StateId, Symbol};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};

/// A limit or cancellation does not imply rejection.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
pub enum Outcome {
    Running,
    Accepted,
    Rejected,
    Limit,
    Cancelled,
    /// Transducer finished and produced an output sequence.
    Produced,
    /// Transducer halted on a missing transition. Distinct from rejection.
    Stuck,
}
/// State and edge indices refer to the original model vectors.
#[derive(Debug, Clone, Serialize)]
pub struct Frame {
    pub index: usize,
    pub active: Vec<usize>,
    pub edges: Vec<usize>,
    pub epsilon: Vec<usize>,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tapes: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heads: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branches: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witness: Option<Vec<usize>>,
}
/// Bound consumed symbols and total work across all closures.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub steps: usize,
    pub work: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            steps: 4096,
            work: 500_000,
        }
    }
}

/// Incremental evaluation. Keeps only the latest frame. One step consumes
/// one symbol and computes its entire epsilon closure.
pub struct Session<'a> {
    machine: &'a Automaton,
    word: &'a [Symbol],
    ids: HashMap<&'a StateId, usize>,
    outgoing: Vec<Vec<usize>>,
    limits: Limits,
    remaining: usize,
    current: Frame,
}
impl<'a> Session<'a> {
    pub fn new(machine: &'a Automaton, word: &'a [Symbol], limits: Limits) -> Result<Self, String> {
        crate::validate(machine)?;
        Ok(Self::trusted(machine, word, limits))
    }
    pub(crate) fn trusted(machine: &'a Automaton, word: &'a [Symbol], limits: Limits) -> Self {
        let ids: HashMap<_, _> = machine
            .states
            .iter()
            .enumerate()
            .map(|(i, q)| (q, i))
            .collect();
        let mut outgoing = vec![vec![]; ids.len()];
        for (i, t) in machine.transitions.iter().enumerate() {
            outgoing[ids[&t.from]].push(i)
        }
        let mut s = Self {
            machine,
            word,
            ids,
            outgoing,
            limits,
            remaining: limits.work,
            current: Frame {
                index: 0,
                active: vec![],
                edges: vec![],
                epsilon: vec![],
                outcome: Outcome::Running,
                output: None,
                stack: vec![],
                tapes: vec![],
                heads: vec![],
                branches: None,
                witness: None,
            },
        };
        s.reset();
        s
    }
    pub fn current(&self) -> &Frame {
        &self.current
    }
    pub fn reset(&mut self) {
        self.remaining = self.limits.work;
        self.current = Frame {
            index: 0,
            active: vec![],
            edges: vec![],
            epsilon: vec![],
            outcome: Outcome::Running,
            output: None,
            stack: vec![],
            tapes: vec![],
            heads: vec![],
            branches: None,
            witness: None,
        };
        self.close(BTreeSet::from([self.ids[&self.machine.initial]]));
    }
    fn close(&mut self, mut seen: BTreeSet<usize>) {
        let mut stack: Vec<_> = seen.iter().copied().collect();
        while let Some(q) = stack.pop() {
            for &i in &self.outgoing[q] {
                let t = &self.machine.transitions[i];
                if self.remaining <= t.to.len() {
                    self.current.outcome = Outcome::Limit;
                    return;
                }
                self.remaining -= 1 + t.to.len();
                if t.input.is_some() {
                    continue;
                }
                self.current.epsilon.push(i);
                for dest in &t.to {
                    let id = self.ids[dest];
                    if seen.insert(id) {
                        stack.push(id)
                    }
                }
            }
        }
        self.current.epsilon.sort_unstable();
        self.current.active = seen.into_iter().collect();
        if self.current.index == self.word.len() {
            self.current.outcome = if self
                .machine
                .finals
                .iter()
                .any(|f| self.current.active.binary_search(&self.ids[f]).is_ok())
            {
                Outcome::Accepted
            } else {
                Outcome::Rejected
            }
        }
    }
    pub fn cancel(&mut self) {
        if self.current.outcome == Outcome::Running {
            self.current.outcome = Outcome::Cancelled
        }
    }
    pub fn step(&mut self) -> &Frame {
        if self.current.outcome != Outcome::Running {
            return self.current();
        }
        if self.current.index >= self.limits.steps {
            self.current.outcome = Outcome::Limit;
            return self.current();
        }
        let sym = &self.word[self.current.index];
        let mut next = BTreeSet::new();
        let mut edges = vec![];
        for &q in &self.current.active {
            for &i in &self.outgoing[q] {
                let t = &self.machine.transitions[i];
                if self.remaining <= t.to.len() {
                    self.current.outcome = Outcome::Limit;
                    return self.current();
                }
                self.remaining -= 1 + t.to.len();
                if t.input.as_ref() == Some(sym) {
                    edges.push(i);
                    next.extend(t.to.iter().map(|d| self.ids[d]));
                }
            }
        }
        edges.sort_unstable();
        self.current.edges = edges;
        self.current.epsilon.clear();
        self.current.active.clear();
        self.current.index += 1;
        self.close(next);
        self.current()
    }
}
/// For arbitrary public models, invalid input returns false. Use [Session::new]
/// to distinguish invalid models from rejection.
pub fn accepts(machine: &Automaton, input: &[Symbol]) -> bool {
    let Ok(mut s) = Session::new(
        machine,
        input,
        Limits {
            steps: usize::MAX,
            work: usize::MAX,
        },
    ) else {
        return false;
    };
    while s.current.outcome == Outcome::Running {
        s.step();
    }
    s.current.outcome == Outcome::Accepted
}
#[cfg(test)]
mod tests {
    use super::accepts;
    use crate::{Automaton, Symbol, parse};

    fn machine(source: &str) -> Automaton {
        parse("test.salmon", source).expect("simulation test input must parse")
    }

    fn symbol(value: &str) -> Symbol {
        Symbol(value.into())
    }

    #[test]
    fn simulates_a_dfa() {
        let machine = machine("dfa even { initial:q0 final:q0 q0:a=q1 q1:a=q0 }");
        assert!(accepts(&machine, &[]));
        assert!(accepts(&machine, &[symbol("a"), symbol("a")]));
        assert!(!accepts(&machine, &[symbol("a")]));
    }

    #[test]
    fn simulates_nondeterministic_branches() {
        let machine = machine("nfa x { initial:q0 final:q2 q0:a=[q0,q1] q1:b=q2 }");
        assert!(accepts(&machine, &[symbol("a"), symbol("a"), symbol("b")]));
        assert!(!accepts(&machine, &[symbol("a"), symbol("a")]));
    }

    #[test]
    fn computes_transitive_epsilon_closure_and_stops_on_cycles() {
        let machine = machine("enfa x { initial:q0 final:q2 q0:eps=q1 q1:eps=[q0,q2] }");
        assert!(accepts(&machine, &[]));
    }

    #[test]
    fn computes_epsilon_closure_after_consuming_a_symbol() {
        let machine = machine("enfa x { initial:q0 final:q2 q0:a=q1 q1:eps=q2 }");
        assert!(accepts(&machine, &[symbol("a")]));
    }

    #[test]
    fn unknown_symbols_are_rejected() {
        let machine = machine("nfa x { initial:q0 final:q1 q0:a=q1 }");
        assert!(!accepts(&machine, &[symbol("unknown")]));
    }

    #[test]
    fn public_models_cannot_accept_symbols_outside_the_alphabet() {
        let mut machine = machine("nfa x { initial:q0 final:q1 q0:a=q1 }");
        machine.alphabet.clear();
        assert!(!accepts(&machine, &[symbol("a")]));
    }
}
