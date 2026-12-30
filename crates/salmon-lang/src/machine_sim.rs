use std::collections::{HashMap, HashSet, VecDeque};

use crate::model::*;
use crate::simulation::{Frame, Limits, Outcome};

#[derive(Clone)]
struct PdaCfg {
    state: usize,
    pos: usize,
    stack: Vec<Symbol>,
    depth: usize,
    id: usize,
    parent: Option<usize>,
}

#[derive(Clone)]
struct TmCfg {
    state: usize,
    tapes: Vec<HashMap<i64, Symbol>>,
    heads: Vec<i64>,
    depth: usize,
    id: usize,
    parent: Option<usize>,
}

pub struct MachineSession<'a> {
    machine: &'a Machine,
    word: &'a [Symbol],
    limits: Limits,
    remaining: usize,
    current: Frame,
    history_pda: Vec<PdaCfg>,
    history_tm: Vec<TmCfg>,
    pda_queue: VecDeque<PdaCfg>,
    tm_queue: VecDeque<TmCfg>,
    pda_seen: HashSet<(usize, usize, Vec<Symbol>)>,
    tm_seen: HashSet<String>,
    pda_nodes: Vec<PdaCfg>,
    tm_nodes: Vec<TmCfg>,
    truncated: bool,
    transducer_state: usize,
    produced: Vec<String>,
}

impl<'a> MachineSession<'a> {
    pub fn new(machine: &'a Machine, word: &'a [Symbol], limits: Limits) -> Result<Self, String> {
        crate::validate_machine(machine)?;
        let mut session = Self {
            machine,
            word,
            limits,
            remaining: limits.work,
            current: blank_frame(),
            history_pda: vec![],
            history_tm: vec![],
            pda_queue: VecDeque::new(),
            tm_queue: VecDeque::new(),
            pda_seen: HashSet::new(),
            tm_seen: HashSet::new(),
            pda_nodes: vec![],
            tm_nodes: vec![],
            truncated: false,
            transducer_state: 0,
            produced: vec![],
        };
        session.reset();
        Ok(session)
    }

    pub fn current(&self) -> &Frame {
        &self.current
    }

    pub fn cancel(&mut self) {
        if self.current.outcome == Outcome::Running {
            self.current.outcome = Outcome::Cancelled;
        }
    }

    pub fn reset(&mut self) {
        self.remaining = self.limits.work;
        self.truncated = false;
        self.produced.clear();
        self.pda_queue.clear();
        self.tm_queue.clear();
        self.pda_seen.clear();
        self.tm_seen.clear();
        self.pda_nodes.clear();
        self.tm_nodes.clear();
        self.history_pda.clear();
        self.history_tm.clear();
        self.current = blank_frame();
        match self.machine {
            Machine::Dfa(_) | Machine::Nfa(_) | Machine::Enfa(_) => {}
            Machine::Mealy(m) | Machine::Moore(m) => {
                self.transducer_state = index_of(&m.states, &m.initial);
                if matches!(self.machine, Machine::Moore(_)) {
                    if let Some(symbol) = m.state_output.get(self.transducer_state) {
                        self.produced.push(symbol.0.clone());
                    }
                }
                self.current.active = vec![self.transducer_state];
                self.current.output = Some(self.produced.clone());
                if self.word.is_empty() {
                    self.current.outcome = Outcome::Produced;
                }
            }
            Machine::Npda(m) | Machine::Dpda(m) => {
                let cfg = PdaCfg {
                    state: index_of(&m.states, &m.initial),
                    pos: 0,
                    stack: vec![m.start.clone()],
                    depth: 0,
                    id: 0,
                    parent: None,
                };
                self.remember_pda(&cfg);
                self.pda_nodes.push(cfg.clone());
                self.pda_queue.push_back(cfg.clone());
                self.history_pda.push(cfg);
                self.show_pda();
                self.check_pda();
            }
            Machine::Tm(m) | Machine::Ntm(m) | Machine::Mtm(m) => {
                let cfg = initial_tm(m, self.word);
                self.tm_seen.insert(tm_key(&cfg));
                self.tm_nodes.push(cfg.clone());
                self.tm_queue.push_back(cfg.clone());
                self.history_tm.push(cfg);
                self.show_tm();
                self.check_tm();
            }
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
        match self.machine {
            Machine::Mealy(_) | Machine::Moore(_) => self.step_transducer(),
            Machine::Npda(_) | Machine::Dpda(_) => self.step_pda(),
            Machine::Tm(_) | Machine::Ntm(_) | Machine::Mtm(_) => self.step_tm(),
            _ => {}
        }
        self.current()
    }

    fn spend(&mut self, cost: usize) -> bool {
        if self.remaining < cost {
            self.current.outcome = Outcome::Limit;
            false
        } else {
            self.remaining -= cost;
            true
        }
    }

    fn step_transducer(&mut self) {
        let (Machine::Mealy(m) | Machine::Moore(m)) = self.machine else {
            return;
        };
        if self.current.index >= self.word.len() {
            self.current.outcome = Outcome::Produced;
            return;
        }
        if !self.spend(1) {
            return;
        }
        let symbol = &self.word[self.current.index];
        let from = &m.states[self.transducer_state];
        let Some((edge_index, edge)) = m
            .transitions
            .iter()
            .enumerate()
            .find(|(_, edge)| edge.from == *from && edge.input == *symbol)
        else {
            self.current.outcome = Outcome::Stuck;
            return;
        };
        self.transducer_state = index_of(&m.states, &edge.to);
        if matches!(self.machine, Machine::Mealy(_)) {
            if let Some(out) = &edge.output {
                self.produced.push(out.0.clone());
            }
        } else if let Some(out) = m.state_output.get(self.transducer_state) {
            self.produced.push(out.0.clone());
        }
        self.current.index += 1;
        self.current.edges = vec![edge_index];
        self.current.active = vec![self.transducer_state];
        self.current.output = Some(self.produced.clone());
        if self.current.index == self.word.len() {
            self.current.outcome = Outcome::Produced;
        }
    }

    fn remember_pda(&mut self, cfg: &PdaCfg) {
        self.pda_seen
            .insert((cfg.state, cfg.pos, cfg.stack.clone()));
    }

    fn show_pda(&mut self) {
        let cfg = self.history_pda.last().unwrap();
        self.current.active = vec![cfg.state];
        self.current.index = cfg.pos;
        self.current.stack = cfg.stack.iter().map(|s| s.0.clone()).collect();
        self.current.branches = Some(self.pda_queue.len().max(1));
    }

    fn pda_accepts(&self, cfg: &PdaCfg) -> bool {
        let (Machine::Npda(m) | Machine::Dpda(m)) = self.machine else {
            return false;
        };
        if cfg.pos != self.word.len() {
            return false;
        }
        match m.accept {
            AcceptMode::Final => m.finals.iter().any(|f| m.states[cfg.state] == *f),
            AcceptMode::Empty => cfg.stack.is_empty(),
        }
    }

    fn check_pda(&mut self) {
        if let Some(cfg) = self
            .pda_queue
            .iter()
            .chain(self.history_pda.iter())
            .find(|c| self.pda_accepts(c))
            .cloned()
        {
            self.current.outcome = Outcome::Accepted;
            self.current.witness = Some(pda_witness(&self.pda_nodes, cfg.id));
            return;
        }
        if self.pda_queue.is_empty() {
            self.current.outcome = if self.truncated {
                Outcome::Limit
            } else {
                Outcome::Rejected
            };
        }
    }

    fn step_pda(&mut self) {
        let (Machine::Npda(m) | Machine::Dpda(m)) = self.machine else {
            return;
        };
        let wave: Vec<_> = self.pda_queue.drain(..).collect();
        if wave.is_empty() {
            self.check_pda();
            return;
        }
        let mut next = Vec::new();
        for cfg in wave {
            if cfg.depth >= self.limits.steps {
                self.truncated = true;
                continue;
            }
            let top = cfg.stack.last().cloned();
            for (i, edge) in m.transitions.iter().enumerate() {
                if m.states[cfg.state] != edge.from {
                    continue;
                }
                if top.as_ref() != Some(&edge.pop) {
                    continue;
                }
                let consumes = match &edge.input {
                    None => true,
                    Some(symbol) => self.word.get(cfg.pos) == Some(symbol),
                };
                if !consumes {
                    continue;
                }
                if !self.spend(1 + edge.push.len()) {
                    return;
                }
                let mut stack = cfg.stack.clone();
                stack.pop();
                for symbol in edge.push.iter().rev() {
                    stack.push(symbol.clone());
                }
                if stack.len() > 4096 {
                    self.truncated = true;
                    continue;
                }
                let succ = PdaCfg {
                    state: index_of(&m.states, &edge.to),
                    pos: cfg.pos + usize::from(edge.input.is_some()),
                    stack,
                    depth: cfg.depth + 1,
                    id: self.pda_nodes.len(),
                    parent: Some(cfg.id),
                };
                self.pda_nodes.push(succ.clone());
                let key = (succ.state, succ.pos, succ.stack.clone());
                if self.pda_seen.insert(key) {
                    self.current.edges.push(i);
                    next.push(succ);
                }
            }
        }
        self.current.edges.sort_unstable();
        self.current.edges.dedup();
        for cfg in &next {
            self.pda_queue.push_back(cfg.clone());
        }
        if let Some(show) = next
            .iter()
            .find(|c| self.pda_accepts(c))
            .cloned()
            .or_else(|| next.first().cloned())
            .or_else(|| self.history_pda.last().cloned())
        {
            self.history_pda.push(show);
        }
        self.current.index = self.history_pda.last().map(|c| c.pos).unwrap_or(0);
        self.show_pda();
        self.check_pda();
    }

    fn show_tm(&mut self) {
        let cfg = self.history_tm.last().unwrap();
        self.current.active = vec![cfg.state];
        self.current.heads = cfg.heads.clone();
        self.current.tapes = cfg
            .tapes
            .iter()
            .zip(cfg.heads.iter())
            .map(|(tape, head)| tape_view(tape, *head, self.blank()))
            .collect();
        self.current.branches = Some(self.tm_queue.len().max(1));
        self.current.index = cfg.depth;
    }

    fn blank(&self) -> &Symbol {
        match self.machine {
            Machine::Tm(m) | Machine::Ntm(m) | Machine::Mtm(m) => &m.blank,
            _ => unreachable!(),
        }
    }

    fn tm_halt(&self, cfg: &TmCfg) -> Option<Outcome> {
        let (Machine::Tm(m) | Machine::Ntm(m) | Machine::Mtm(m)) = self.machine else {
            return None;
        };
        let state = &m.states[cfg.state];
        if m.accept.iter().any(|s| s == state) {
            Some(Outcome::Accepted)
        } else if m.reject.iter().any(|s| s == state) {
            Some(Outcome::Rejected)
        } else {
            None
        }
    }

    fn check_tm(&mut self) {
        if let Some(cfg) = self
            .tm_queue
            .iter()
            .chain(self.history_tm.iter())
            .find(|c| self.tm_halt(c) == Some(Outcome::Accepted))
            .cloned()
        {
            self.current.outcome = Outcome::Accepted;
            self.current.witness = Some(tm_witness(&self.tm_nodes, cfg.id));
            return;
        }
        if self.tm_queue.is_empty() {
            self.current.outcome = if self.truncated {
                Outcome::Limit
            } else {
                Outcome::Rejected
            };
        }
    }

    fn step_tm(&mut self) {
        let (Machine::Tm(m) | Machine::Ntm(m) | Machine::Mtm(m)) = self.machine else {
            return;
        };
        let wave: Vec<_> = self.tm_queue.drain(..).collect();
        if wave.is_empty() {
            self.check_tm();
            return;
        }
        let mut next = Vec::new();
        for cfg in wave {
            if self.tm_halt(&cfg).is_some() {
                continue;
            }
            if cfg.depth >= self.limits.steps {
                self.truncated = true;
                continue;
            }
            let reads: Vec<Symbol> = cfg
                .heads
                .iter()
                .zip(cfg.tapes.iter())
                .map(|(head, tape)| tape.get(head).cloned().unwrap_or_else(|| m.blank.clone()))
                .collect();
            let mut moved = false;
            for (i, edge) in m.transitions.iter().enumerate() {
                if m.states[cfg.state] != edge.from || edge.read != reads {
                    continue;
                }
                moved = true;
                for dest in &edge.to {
                    if !self.spend(1 + m.tapes) {
                        return;
                    }
                    let mut succ = cfg.clone();
                    succ.state = index_of(&m.states, dest);
                    succ.depth += 1;
                    succ.parent = Some(cfg.id);
                    succ.id = self.tm_nodes.len();
                    self.tm_nodes.push(succ.clone());
                    for t in 0..m.tapes {
                        succ.tapes[t].insert(succ.heads[t], edge.write[t].clone());
                        match edge.moves[t] {
                            HeadMove::Left => succ.heads[t] -= 1,
                            HeadMove::Right => succ.heads[t] += 1,
                            HeadMove::Stay => {}
                        }
                        if succ.heads[t].unsigned_abs() > 4096 {
                            self.truncated = true;
                        }
                    }
                    if succ.heads.iter().any(|h| h.unsigned_abs() > 4096) {
                        continue;
                    }
                    let key = tm_key(&succ);
                    if self.tm_seen.insert(key) {
                        self.current.edges.push(i);
                        next.push(succ);
                    } else if matches!(self.machine, Machine::Tm(_) | Machine::Mtm(_)) {
                        // Repeated deterministic configuration: non-halting, not a reject.
                        self.truncated = true;
                    }
                }
            }
            if !moved {
                // Missing transition rejects this branch.
            }
        }
        self.current.edges.sort_unstable();
        self.current.edges.dedup();
        for cfg in &next {
            self.tm_queue.push_back(cfg.clone());
        }
        if let Some(show) = next
            .iter()
            .find(|c| self.tm_halt(c) == Some(Outcome::Accepted))
            .cloned()
            .or_else(|| next.first().cloned())
            .or_else(|| self.history_tm.last().cloned())
        {
            self.history_tm.push(show);
        }
        self.show_tm();
        self.check_tm();
    }
}

fn blank_frame() -> Frame {
    Frame {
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
    }
}

fn index_of(states: &[StateId], id: &StateId) -> usize {
    states.iter().position(|s| s == id).unwrap_or(0)
}

fn initial_tm(machine: &Turing, word: &[Symbol]) -> TmCfg {
    let mut tapes = vec![HashMap::new(); machine.tapes];
    for (i, symbol) in word.iter().enumerate() {
        tapes[0].insert(i as i64, symbol.clone());
    }
    TmCfg {
        state: index_of(&machine.states, &machine.initial),
        tapes,
        heads: vec![0; machine.tapes],
        depth: 0,
        id: 0,
        parent: None,
    }
}

fn pda_witness(nodes: &[PdaCfg], mut id: usize) -> Vec<usize> {
    let mut path = Vec::new();
    loop {
        path.push(nodes[id].state);
        match nodes[id].parent {
            Some(parent) => id = parent,
            None => break,
        }
    }
    path.reverse();
    path
}

fn tm_witness(nodes: &[TmCfg], mut id: usize) -> Vec<usize> {
    let mut path = Vec::new();
    loop {
        path.push(nodes[id].state);
        match nodes[id].parent {
            Some(parent) => id = parent,
            None => break,
        }
    }
    path.reverse();
    path
}

fn tm_key(cfg: &TmCfg) -> String {
    let mut tapes = String::new();
    for tape in &cfg.tapes {
        let mut cells: Vec<_> = tape.iter().collect();
        cells.sort_by_key(|(k, _)| *k);
        for (k, v) in cells {
            tapes.push_str(&format!("{k}={} ", v.0));
        }
        tapes.push('|');
    }
    format!("{}:{:?}:{tapes}", cfg.state, cfg.heads)
}

fn tape_view(tape: &HashMap<i64, Symbol>, head: i64, blank: &Symbol) -> Vec<String> {
    let mut keys: Vec<_> = tape.keys().copied().collect();
    keys.push(head);
    let min = keys.iter().copied().min().unwrap_or(head) - 1;
    let max = keys.iter().copied().max().unwrap_or(head) + 1;
    (min..=max)
        .map(|i| {
            tape.get(&i)
                .map(|s| s.0.clone())
                .unwrap_or_else(|| blank.0.clone())
        })
        .collect()
}

pub fn simulate_machine(machine: &Machine, word: &[Symbol], limits: Limits) -> Outcome {
    let Ok(mut session) = MachineSession::new(machine, word, limits) else {
        return Outcome::Rejected;
    };
    while session.current().outcome == Outcome::Running {
        session.step();
    }
    session.current().outcome
}
