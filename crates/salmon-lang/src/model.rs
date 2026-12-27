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
