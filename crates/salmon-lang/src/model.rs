#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transition_can_represent_epsilon_and_multiple_destinations() {
        let transition = Transition {
            from: StateId("q0".into()),
            input: None,
            to: vec![StateId("q0".into()), StateId("q1".into())],
        };

        assert_eq!(transition.input, None);
        assert_eq!(transition.to.len(), 2);
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
/// Transition rules used during semantic validation.
pub enum AutomatonKind {
    /// A total deterministic transition function.
    Dfa,
    /// A relation with zero or more destinations per symbol.
    Nfa,
    /// An NFA with additional non-consuming transitions.
    Enfa,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
/// Case-sensitive state identifier within one machine.
pub struct StateId(pub String);

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
/// One literal input token, possibly containing several Unicode scalars.
pub struct Symbol(pub String);

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
/// An edge from one state to one or more destinations.
pub struct Transition {
    /// Source state.
    pub from: StateId,
    /// Consumed symbol, or None for an epsilon edge.
    pub input: Option<Symbol>,
    /// Distinct destination states in declaration order.
    pub to: Vec<StateId>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
/// Families accepted by [crate::parse_machine], including the 1.0 automata.
pub enum Family {
    Dfa,
    Nfa,
    Enfa,
    Mealy,
    Moore,
    Npda,
    Dpda,
    Tm,
    Ntm,
    Mtm,
}

impl Family {
    /// Finite automata keep the 1.0 `parse` entry point.
    pub fn is_finite(self) -> bool {
        matches!(self, Self::Dfa | Self::Nfa | Self::Enfa)
    }
    /// DSL keyword, written in lowercase.
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Dfa => "dfa",
            Self::Nfa => "nfa",
            Self::Enfa => "enfa",
            Self::Mealy => "mealy",
            Self::Moore => "moore",
            Self::Npda => "npda",
            Self::Dpda => "dpda",
            Self::Tm => "tm",
            Self::Ntm => "ntm",
            Self::Mtm => "mtm",
        }
    }
    pub fn from_keyword(name: &str) -> Option<Self> {
        Some(match name {
            "dfa" => Self::Dfa,
            "nfa" => Self::Nfa,
            "enfa" => Self::Enfa,
            "mealy" => Self::Mealy,
            "moore" => Self::Moore,
            "npda" => Self::Npda,
            "dpda" => Self::Dpda,
            "tm" => Self::Tm,
            "ntm" => Self::Ntm,
            "mtm" => Self::Mtm,
            _ => return None,
        })
    }
    pub fn as_automaton_kind(self) -> Option<AutomatonKind> {
        match self {
            Self::Dfa => Some(AutomatonKind::Dfa),
            Self::Nfa => Some(AutomatonKind::Nfa),
            Self::Enfa => Some(AutomatonKind::Enfa),
            _ => None,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
/// PDA acceptance after the whole word is consumed.
pub enum AcceptMode {
    /// At least one active state is final.
    Final,
    /// The stack is empty.
    Empty,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
/// Head motion on a Turing tape. Stay is `S`.
pub enum HeadMove {
    Left,
    Right,
    Stay,
}

/// Any validated machine. Finite automata keep the 1.0 [Automaton] layout.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "family")]
pub enum Machine {
    Dfa(Automaton),
    Nfa(Automaton),
    Enfa(Automaton),
    Mealy(Transducer),
    Moore(Transducer),
    Npda(Pushdown),
    Dpda(Pushdown),
    Tm(Turing),
    Ntm(Turing),
    Mtm(Turing),
}

impl Machine {
    pub fn name(&self) -> &str {
        match self {
            Self::Dfa(m) | Self::Nfa(m) | Self::Enfa(m) => &m.name,
            Self::Mealy(m) | Self::Moore(m) => &m.name,
            Self::Npda(m) | Self::Dpda(m) => &m.name,
            Self::Tm(m) | Self::Ntm(m) | Self::Mtm(m) => &m.name,
        }
    }
    pub fn family(&self) -> Family {
        match self {
            Self::Dfa(_) => Family::Dfa,
            Self::Nfa(_) => Family::Nfa,
            Self::Enfa(_) => Family::Enfa,
            Self::Mealy(_) => Family::Mealy,
            Self::Moore(_) => Family::Moore,
            Self::Npda(_) => Family::Npda,
            Self::Dpda(_) => Family::Dpda,
            Self::Tm(_) => Family::Tm,
            Self::Ntm(_) => Family::Ntm,
            Self::Mtm(_) => Family::Mtm,
        }
    }
    pub fn alphabet(&self) -> &[Symbol] {
        match self {
            Self::Dfa(m) | Self::Nfa(m) | Self::Enfa(m) => &m.alphabet,
            Self::Mealy(m) | Self::Moore(m) => &m.alphabet,
            Self::Npda(m) | Self::Dpda(m) => &m.alphabet,
            Self::Tm(m) | Self::Ntm(m) | Self::Mtm(m) => &m.alphabet,
        }
    }
    pub fn finite(&self) -> Option<&Automaton> {
        match self {
            Self::Dfa(m) | Self::Nfa(m) | Self::Enfa(m) => Some(m),
            _ => None,
        }
    }
    pub fn from_automaton(m: Automaton) -> Self {
        match m.kind {
            AutomatonKind::Dfa => Self::Dfa(m),
            AutomatonKind::Nfa => Self::Nfa(m),
            AutomatonKind::Enfa => Self::Enfa(m),
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
/// Deterministic Mealy or Moore transducer. Acceptance is not defined.
pub struct Transducer {
    pub name: String,
    pub alphabet: Vec<Symbol>,
    pub output: Vec<Symbol>,
    pub states: Vec<StateId>,
    pub initial: StateId,
    /// Moore emits the initial state output before reading. Mealy leaves this empty.
    pub state_output: Vec<Symbol>,
    pub transitions: Vec<TransducerEdge>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TransducerEdge {
    pub from: StateId,
    pub input: Symbol,
    pub to: StateId,
    /// Mealy output on the edge. Moore leaves this empty.
    pub output: Option<Symbol>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
/// Pushdown automaton. The first pushed symbol becomes the new top.
pub struct Pushdown {
    pub name: String,
    pub alphabet: Vec<Symbol>,
    pub stack: Vec<Symbol>,
    pub start: Symbol,
    pub accept: AcceptMode,
    pub states: Vec<StateId>,
    pub initial: StateId,
    pub finals: Vec<StateId>,
    pub transitions: Vec<PdaEdge>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PdaEdge {
    pub from: StateId,
    /// `None` is an epsilon read.
    pub input: Option<Symbol>,
    pub pop: Symbol,
    pub to: StateId,
    /// Top-first replacement of the popped symbol. Empty means pop only.
    pub push: Vec<Symbol>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
/// One-tape or multi-tape Turing machine. Tape 0 starts with the input at cell 0.
pub struct Turing {
    pub name: String,
    pub tapes: usize,
    pub alphabet: Vec<Symbol>,
    pub tape: Vec<Symbol>,
    pub blank: Symbol,
    pub states: Vec<StateId>,
    pub initial: StateId,
    pub accept: Vec<StateId>,
    pub reject: Vec<StateId>,
    pub transitions: Vec<TmEdge>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TmEdge {
    pub from: StateId,
    pub read: Vec<Symbol>,
    pub write: Vec<Symbol>,
    pub moves: Vec<HeadMove>,
    pub to: Vec<StateId>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
/// A finite automaton. Use [crate::parse] for validated construction.
pub struct Automaton {
    /// Identifier following the machine kind.
    pub name: String,
    /// Family declared in the source.
    pub kind: AutomatonKind,
    /// Declared symbols or inferred symbols in first-use order.
    pub alphabet: Vec<Symbol>,
    /// All states, including those mentioned only as destinations.
    pub states: Vec<StateId>,
    /// Starting state before epsilon closure.
    pub initial: StateId,
    /// States that accept after all input is consumed.
    pub finals: Vec<StateId>,
    /// Edges in source order.
    pub transitions: Vec<Transition>,
}
