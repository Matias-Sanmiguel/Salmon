use std::collections::{HashMap, HashSet};

use crate::ast::{AstAutomaton, AstInput, AstItem, Spanned};
use crate::diagnostic::{Diagnostic, Span};
use crate::model::*;

pub(crate) fn analyze_machine(ast: AstAutomaton) -> Result<Machine, Vec<Diagnostic>> {
    if ast.kind.value.is_finite() {
        return crate::semantic::analyze(ast).map(Machine::from_automaton);
    }
    match ast.kind.value {
        Family::Mealy | Family::Moore => analyze_transducer(ast),
        Family::Npda | Family::Dpda => analyze_pda(ast),
        Family::Tm | Family::Ntm | Family::Mtm => analyze_tm(ast),
        _ => unreachable!(),
    }
}

fn err(code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
    Diagnostic::error(code, message, span)
}

fn add_state(states: &mut Vec<String>, set: &mut HashSet<String>, name: &str) {
    if set.insert(name.to_owned()) {
        states.push(name.to_owned());
    }
}

fn collect_symbols(
    symbols: Vec<Spanned<String>>,
    span: Span,
    into: &mut Vec<String>,
    seen: &mut HashSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
    duplicate: &str,
) {
    for symbol in symbols {
        if !seen.insert(symbol.value.clone()) {
            diagnostics.push(err(
                "SEM002",
                format!("{duplicate} `{}`", symbol.value),
                symbol.span,
            ));
        } else {
            into.push(symbol.value);
        }
    }
    let _ = span;
}

fn analyze_transducer(mut ast: AstAutomaton) -> Result<Machine, Vec<Diagnostic>> {
    let moore = ast.kind.value == Family::Moore;
    let mut diagnostics = Vec::new();
    let mut alphabet = Vec::new();
    let mut alphabet_set = HashSet::new();
    let mut explicit_alphabet = false;
    let mut output = Vec::new();
    let mut output_set = HashSet::new();
    let mut explicit_output = false;
    let mut states = Vec::new();
    let mut state_set = HashSet::new();
    let mut initial = None;
    let mut initial_count = 0;
    let mut state_output: HashMap<String, (String, Span)> = HashMap::new();
    let mut edges = Vec::new();
    let mut edge_set = HashSet::new();
    let mut used_in = Vec::new();
    let mut used_out = Vec::new();

    for item in std::mem::take(&mut ast.items) {
        match item {
            AstItem::Alphabet { symbols, span } => {
                if explicit_alphabet {
                    diagnostics.push(err("SEM002", "duplicate alphabet declaration", span));
                }
                explicit_alphabet = true;
                collect_symbols(
                    symbols,
                    span,
                    &mut alphabet,
                    &mut alphabet_set,
                    &mut diagnostics,
                    "duplicate alphabet symbol",
                );
            }
            AstItem::OutputAlphabet { symbols, span } => {
                if explicit_output {
                    diagnostics.push(err("SEM002", "duplicate output declaration", span));
                }
                explicit_output = true;
                collect_symbols(
                    symbols,
                    span,
                    &mut output,
                    &mut output_set,
                    &mut diagnostics,
                    "duplicate output symbol",
                );
            }
            AstItem::Initial { state, span } => {
                add_state(&mut states, &mut state_set, &state.value);
                initial_count += 1;
                if initial_count == 1 {
                    initial = Some(state.value);
                } else {
                    diagnostics.push(err("SEM002", "duplicate initial declaration", span));
                }
            }
            AstItem::StateOutput {
                state,
                symbol,
                span,
            } => {
                if !moore {
                    diagnostics.push(err("SEM010", "state output is only valid for moore", span));
                    continue;
                }
                add_state(&mut states, &mut state_set, &state.value);
                if state_output
                    .insert(state.value.clone(), (symbol.value.clone(), span))
                    .is_some()
                {
                    diagnostics.push(err(
                        "SEM002",
                        format!("duplicate output for state `{}`", state.value),
                        span,
                    ));
                }
                used_out.push(symbol);
            }
            AstItem::State(state) => {
                add_state(&mut states, &mut state_set, &state.name.value);
                for transition in state.transitions {
                    if matches!(transition.input.value, AstInput::Epsilon) {
                        diagnostics.push(err(
                            "SEM004",
                            "epsilon transitions are not allowed in transducers",
                            transition.span,
                        ));
                    }
                    let input = match transition.input.value {
                        AstInput::Symbol(s) => s,
                        AstInput::Epsilon => String::new(),
                    };
                    used_in.push(Spanned {
                        value: input.clone(),
                        span: transition.input.span,
                    });
                    if transition.destinations.len() != 1 {
                        diagnostics.push(err(
                            "SEM005",
                            "transducer transitions must have exactly one destination",
                            transition.span,
                        ));
                    }
                    let dest = transition
                        .destinations
                        .first()
                        .map(|d| d.value.clone())
                        .unwrap_or_default();
                    for d in &transition.destinations {
                        add_state(&mut states, &mut state_set, &d.value);
                    }
                    let out = if moore {
                        if transition.output.is_some() {
                            diagnostics.push(err(
                                "SEM010",
                                "moore outputs belong to states, not transitions",
                                transition.span,
                            ));
                        }
                        None
                    } else {
                        match transition.output {
                            Some(symbol) => {
                                used_out.push(symbol.clone());
                                Some(symbol.value)
                            }
                            None => {
                                diagnostics.push(err(
                                    "SEM011",
                                    "mealy transition is missing an output",
                                    transition.span,
                                ));
                                None
                            }
                        }
                    };
                    if !edge_set.insert((state.name.value.clone(), input.clone())) {
                        diagnostics.push(err(
                            "SEM002",
                            format!(
                                "duplicate transition from `{}` on `{input}`",
                                state.name.value
                            ),
                            transition.span,
                        ));
                    }
                    edges.push(TransducerEdge {
                        from: StateId(state.name.value.clone()),
                        input: Symbol(input),
                        to: StateId(dest),
                        output: out.map(Symbol),
                    });
                }
            }
            AstItem::Final { span, .. } => {
                diagnostics.push(err(
                    "SEM010",
                    "transducers do not declare final states",
                    span,
                ));
            }
            other => diagnostics.push(err(
                "SEM010",
                "declaration is not valid for this family",
                crate::semantic::item_span_public(&other),
            )),
        }
    }

    if !explicit_alphabet {
        for symbol in &used_in {
            if alphabet_set.insert(symbol.value.clone()) {
                alphabet.push(symbol.value.clone());
            }
        }
    } else {
        for symbol in &used_in {
            if !alphabet_set.contains(&symbol.value) {
                diagnostics.push(err(
                    "SEM003",
                    format!("symbol `{}` is not in the declared alphabet", symbol.value),
                    symbol.span,
                ));
            }
        }
    }
    if !explicit_output {
        for symbol in &used_out {
            if output_set.insert(symbol.value.clone()) {
                output.push(symbol.value.clone());
            }
        }
    } else {
        for symbol in &used_out {
            if !output_set.contains(&symbol.value) {
                diagnostics.push(err(
                    "SEM003",
                    format!(
                        "symbol `{}` is not in the declared output alphabet",
                        symbol.value
                    ),
                    symbol.span,
                ));
            }
        }
    }
    if initial_count == 0 {
        diagnostics.push(err("SEM001", "missing initial declaration", ast.span));
    }
    if moore {
        for state in &states {
            if !state_output.contains_key(state) {
                diagnostics.push(err(
                    "SEM011",
                    format!("missing moore output for state `{state}`"),
                    ast.span,
                ));
            }
        }
    }
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    let state_output = if moore {
        states
            .iter()
            .map(|s| Symbol(state_output[s].0.clone()))
            .collect()
    } else {
        vec![]
    };
    let machine = Transducer {
        name: ast.name.value,
        alphabet: alphabet.into_iter().map(Symbol).collect(),
        output: output.into_iter().map(Symbol).collect(),
        states: states.into_iter().map(StateId).collect(),
        initial: StateId(initial.unwrap()),
        state_output,
        transitions: edges,
    };
    Ok(if moore {
        Machine::Moore(machine)
    } else {
        Machine::Mealy(machine)
    })
}

fn analyze_pda(mut ast: AstAutomaton) -> Result<Machine, Vec<Diagnostic>> {
    let deterministic = ast.kind.value == Family::Dpda;
    let mut diagnostics = Vec::new();
    let mut alphabet = Vec::new();
    let mut alphabet_set = HashSet::new();
    let mut explicit_alphabet = false;
    let mut stack = Vec::new();
    let mut stack_set = HashSet::new();
    let mut start = None;
    let mut accept = None;
    let mut states = Vec::new();
    let mut state_set = HashSet::new();
    let mut initial = None;
    let mut initial_count = 0;
    let mut finals = Vec::new();
    let mut final_set = HashSet::new();
    let mut final_count = 0;
    let mut edges = Vec::new();
    let mut used_in = Vec::new();
    let mut used_stack = Vec::new();

    for item in std::mem::take(&mut ast.items) {
        match item {
            AstItem::Alphabet { symbols, span } => {
                if explicit_alphabet {
                    diagnostics.push(err("SEM002", "duplicate alphabet declaration", span));
                }
                explicit_alphabet = true;
                collect_symbols(
                    symbols,
                    span,
                    &mut alphabet,
                    &mut alphabet_set,
                    &mut diagnostics,
                    "duplicate alphabet symbol",
                );
            }
            AstItem::StackAlphabet { symbols, span } => {
                if !stack.is_empty() || !stack_set.is_empty() {
                    diagnostics.push(err("SEM002", "duplicate stack declaration", span));
                }
                collect_symbols(
                    symbols,
                    span,
                    &mut stack,
                    &mut stack_set,
                    &mut diagnostics,
                    "duplicate stack symbol",
                );
            }
            AstItem::StackStart { symbol, span } => {
                if start.is_some() {
                    diagnostics.push(err("SEM002", "duplicate start declaration", span));
                }
                start = Some(symbol);
            }
            AstItem::AcceptMode { mode, span } => {
                if accept.is_some() {
                    diagnostics.push(err("SEM002", "duplicate accept declaration", span));
                }
                accept = Some((mode.value, span));
            }
            AstItem::Initial { state, span } => {
                add_state(&mut states, &mut state_set, &state.value);
                initial_count += 1;
                if initial_count == 1 {
                    initial = Some(state.value);
                } else {
                    diagnostics.push(err("SEM002", "duplicate initial declaration", span));
                }
            }
            AstItem::Final { states: qs, span } => {
                final_count += 1;
                if final_count > 1 {
                    diagnostics.push(err("SEM002", "duplicate final declaration", span));
                }
                for q in qs {
                    add_state(&mut states, &mut state_set, &q.value);
                    if final_set.insert(q.value.clone()) {
                        finals.push(q.value);
                    }
                }
            }
            AstItem::State(state) => {
                add_state(&mut states, &mut state_set, &state.name.value);
                for transition in state.transitions {
                    let input = match transition.input.value {
                        AstInput::Symbol(s) => {
                            used_in.push(Spanned {
                                value: s.clone(),
                                span: transition.input.span,
                            });
                            Some(s)
                        }
                        AstInput::Epsilon => None,
                    };
                    let Some(pop) = transition.pop else {
                        diagnostics.push(err(
                            "SEM011",
                            "pda transition is missing a pop",
                            transition.span,
                        ));
                        continue;
                    };
                    used_stack.push(pop.clone());
                    let push = transition.push.unwrap_or_default();
                    for symbol in &push {
                        used_stack.push(symbol.clone());
                    }
                    if transition.destinations.len() != 1 && deterministic {
                        diagnostics.push(err(
                            "SEM005",
                            "dpda transitions must have exactly one destination",
                            transition.span,
                        ));
                    }
                    for d in &transition.destinations {
                        add_state(&mut states, &mut state_set, &d.value);
                    }
                    let dest = transition.destinations[0].value.clone();
                    edges.push((
                        PdaEdge {
                            from: StateId(state.name.value.clone()),
                            input: input.clone().map(Symbol),
                            pop: Symbol(pop.value.clone()),
                            to: StateId(dest),
                            push: push.into_iter().map(|s| Symbol(s.value)).collect(),
                        },
                        transition.span,
                        input,
                        pop.value,
                        state.name.value.clone(),
                    ));
                }
            }
            other => diagnostics.push(err(
                "SEM010",
                "declaration is not valid for this family",
                crate::semantic::item_span_public(&other),
            )),
        }
    }

    if !explicit_alphabet {
        for symbol in &used_in {
            if alphabet_set.insert(symbol.value.clone()) {
                alphabet.push(symbol.value.clone());
            }
        }
    } else {
        for symbol in &used_in {
            if !alphabet_set.contains(&symbol.value) {
                diagnostics.push(err(
                    "SEM003",
                    format!("symbol `{}` is not in the declared alphabet", symbol.value),
                    symbol.span,
                ));
            }
        }
    }
    if stack.is_empty() {
        for symbol in &used_stack {
            if stack_set.insert(symbol.value.clone()) {
                stack.push(symbol.value.clone());
            }
        }
    } else {
        for symbol in &used_stack {
            if !stack_set.contains(&symbol.value) {
                diagnostics.push(err(
                    "SEM003",
                    format!(
                        "symbol `{}` is not in the declared stack alphabet",
                        symbol.value
                    ),
                    symbol.span,
                ));
            }
        }
    }
    if let Some(start_symbol) = &start {
        if !stack_set.contains(&start_symbol.value) {
            diagnostics.push(err(
                "SEM003",
                format!(
                    "stack start `{}` is not in the stack alphabet",
                    start_symbol.value
                ),
                start_symbol.span,
            ));
        }
    } else {
        diagnostics.push(err("SEM001", "missing start declaration", ast.span));
    }
    let accept_mode = match accept.as_ref().map(|(m, _)| m.as_str()) {
        Some("final") => Some(AcceptMode::Final),
        Some("empty") => Some(AcceptMode::Empty),
        Some(other) => {
            diagnostics.push(err(
                "SEM010",
                format!("unknown pda accept mode `{other}`"),
                accept.as_ref().unwrap().1,
            ));
            None
        }
        None => {
            diagnostics.push(err("SEM001", "missing accept declaration", ast.span));
            None
        }
    };
    if initial_count == 0 {
        diagnostics.push(err("SEM001", "missing initial declaration", ast.span));
    }
    if accept_mode == Some(AcceptMode::Final) && final_count == 0 {
        diagnostics.push(err("SEM001", "missing final declaration", ast.span));
    }
    if stack.is_empty() {
        diagnostics.push(err("SEM001", "missing stack declaration", ast.span));
    }

    if deterministic {
        let mut seen: HashMap<(String, Option<String>, String), Span> = HashMap::new();
        let mut epsilon_tops: HashSet<(String, String)> = HashSet::new();
        let mut read_tops: HashSet<(String, String)> = HashSet::new();
        for (edge, span, input, pop, from) in &edges {
            let key = (from.clone(), input.clone(), pop.clone());
            if seen.insert(key, *span).is_some() {
                diagnostics.push(err(
                    "SEM008",
                    "dpda has two transitions for the same state, input and stack top",
                    *span,
                ));
            }
            if input.is_none() {
                epsilon_tops.insert((from.clone(), pop.clone()));
            } else {
                read_tops.insert((from.clone(), pop.clone()));
            }
            let _ = edge;
        }
        for key in epsilon_tops.intersection(&read_tops) {
            diagnostics.push(err(
                "SEM008",
                format!(
                    "dpda cannot mix epsilon and consuming moves from `{}` with stack top `{}`",
                    key.0, key.1
                ),
                ast.span,
            ));
        }
    }

    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    let machine = Pushdown {
        name: ast.name.value,
        alphabet: alphabet.into_iter().map(Symbol).collect(),
        stack: stack.into_iter().map(Symbol).collect(),
        start: Symbol(start.unwrap().value),
        accept: accept_mode.unwrap(),
        states: states.into_iter().map(StateId).collect(),
        initial: StateId(initial.unwrap()),
        finals: finals.into_iter().map(StateId).collect(),
        transitions: edges.into_iter().map(|e| e.0).collect(),
    };
    Ok(if deterministic {
        Machine::Dpda(machine)
    } else {
        Machine::Npda(machine)
    })
}

fn analyze_tm(mut ast: AstAutomaton) -> Result<Machine, Vec<Diagnostic>> {
    let family = ast.kind.value;
    let mut diagnostics = Vec::new();
    let mut alphabet = Vec::new();
    let mut alphabet_set = HashSet::new();
    let mut explicit_alphabet = false;
    let mut tape = Vec::new();
    let mut tape_set = HashSet::new();
    let mut blank = None;
    let mut tapes = if family == Family::Mtm {
        None
    } else {
        Some(1usize)
    };
    let mut states = Vec::new();
    let mut state_set = HashSet::new();
    let mut initial = None;
    let mut initial_count = 0;
    let mut accept = Vec::new();
    let mut reject = Vec::new();
    let mut edges = Vec::new();
    let mut used_in = Vec::new();
    let mut used_tape = Vec::new();

    for item in std::mem::take(&mut ast.items) {
        match item {
            AstItem::Alphabet { symbols, span } => {
                if explicit_alphabet {
                    diagnostics.push(err("SEM002", "duplicate alphabet declaration", span));
                }
                explicit_alphabet = true;
                collect_symbols(
                    symbols,
                    span,
                    &mut alphabet,
                    &mut alphabet_set,
                    &mut diagnostics,
                    "duplicate alphabet symbol",
                );
            }
            AstItem::TapeAlphabet { symbols, span } => {
                collect_symbols(
                    symbols,
                    span,
                    &mut tape,
                    &mut tape_set,
                    &mut diagnostics,
                    "duplicate tape symbol",
                );
            }
            AstItem::Blank { symbol, span } => {
                if blank.is_some() {
                    diagnostics.push(err("SEM002", "duplicate blank declaration", span));
                }
                blank = Some(symbol);
            }
            AstItem::Tapes { count, span } => {
                if family != Family::Mtm {
                    diagnostics.push(err("SEM010", "tapes is only valid for mtm", span));
                }
                if tapes.is_some() && family == Family::Mtm {
                    diagnostics.push(err("SEM002", "duplicate tapes declaration", span));
                }
                tapes = Some(count.value as usize);
                if count.value == 0 || count.value > 8 {
                    diagnostics.push(err("LIM001", "mtm tapes must be between 1 and 8", span));
                }
            }
            AstItem::Initial { state, span } => {
                add_state(&mut states, &mut state_set, &state.value);
                initial_count += 1;
                if initial_count == 1 {
                    initial = Some(state.value);
                } else {
                    diagnostics.push(err("SEM002", "duplicate initial declaration", span));
                }
            }
            AstItem::AcceptStates { states: qs, span } => {
                if !accept.is_empty() {
                    diagnostics.push(err("SEM002", "duplicate accept declaration", span));
                }
                for q in qs {
                    add_state(&mut states, &mut state_set, &q.value);
                    accept.push(q.value);
                }
            }
            AstItem::RejectStates { states: qs, span } => {
                if !reject.is_empty() {
                    diagnostics.push(err("SEM002", "duplicate reject declaration", span));
                }
                for q in qs {
                    add_state(&mut states, &mut state_set, &q.value);
                    reject.push(q.value);
                }
            }
            AstItem::State(state) => {
                add_state(&mut states, &mut state_set, &state.name.value);
                for transition in state.transitions {
                    let arity = tapes.unwrap_or(1);
                    if transition.reads.len() != arity
                        || transition.writes.len() != arity
                        || transition.moves.len() != arity
                    {
                        diagnostics.push(err(
                            "SEM009",
                            format!("transition arity must equal {arity} tapes"),
                            transition.span,
                        ));
                    }
                    if family != Family::Ntm && transition.destinations.len() != 1 {
                        diagnostics.push(err(
                            "SEM005",
                            "deterministic turing transitions must have one destination",
                            transition.span,
                        ));
                    }
                    let mut read = Vec::new();
                    for r in &transition.reads {
                        match &r.value {
                            AstInput::Epsilon => diagnostics.push(err(
                                "SEM004",
                                "turing machines read a tape symbol, not epsilon",
                                r.span,
                            )),
                            AstInput::Symbol(s) => {
                                used_tape.push(Spanned {
                                    value: s.clone(),
                                    span: r.span,
                                });
                                used_in.push(Spanned {
                                    value: s.clone(),
                                    span: r.span,
                                });
                                read.push(Symbol(s.clone()));
                            }
                        }
                    }
                    let write: Vec<_> = transition
                        .writes
                        .iter()
                        .map(|w| {
                            used_tape.push(w.clone());
                            Symbol(w.value.clone())
                        })
                        .collect();
                    let moves = transition
                        .moves
                        .iter()
                        .map(|m| match m.value.as_str() {
                            "L" => HeadMove::Left,
                            "R" => HeadMove::Right,
                            _ => HeadMove::Stay,
                        })
                        .collect();
                    for d in &transition.destinations {
                        add_state(&mut states, &mut state_set, &d.value);
                    }
                    edges.push((
                        TmEdge {
                            from: StateId(state.name.value.clone()),
                            read,
                            write,
                            moves,
                            to: transition
                                .destinations
                                .iter()
                                .map(|d| StateId(d.value.clone()))
                                .collect(),
                        },
                        transition.span,
                        state.name.value.clone(),
                    ));
                }
            }
            other => diagnostics.push(err(
                "SEM010",
                "declaration is not valid for this family",
                crate::semantic::item_span_public(&other),
            )),
        }
    }

    if family == Family::Mtm && tapes.is_none() {
        diagnostics.push(err("SEM001", "missing tapes declaration", ast.span));
    }
    if blank.is_none() {
        diagnostics.push(err("SEM001", "missing blank declaration", ast.span));
    }
    if accept.is_empty() {
        diagnostics.push(err("SEM001", "missing accept declaration", ast.span));
    }
    if initial_count == 0 {
        diagnostics.push(err("SEM001", "missing initial declaration", ast.span));
    }
    if !explicit_alphabet {
        for symbol in &used_in {
            if alphabet_set.insert(symbol.value.clone())
                && blank.as_ref().map(|b| &b.value) != Some(&symbol.value)
            {
                alphabet.push(symbol.value.clone());
            }
        }
    }
    if tape.is_empty() {
        for symbol in alphabet.iter().chain(blank.iter().map(|b| &b.value)) {
            if tape_set.insert(symbol.clone()) {
                tape.push(symbol.clone());
            }
        }
        for symbol in &used_tape {
            if tape_set.insert(symbol.value.clone()) {
                tape.push(symbol.value.clone());
            }
        }
    } else {
        for symbol in &used_tape {
            if !tape_set.contains(&symbol.value) {
                diagnostics.push(err(
                    "SEM003",
                    format!(
                        "symbol `{}` is not in the declared tape alphabet",
                        symbol.value
                    ),
                    symbol.span,
                ));
            }
        }
        if let Some(blank_symbol) = &blank
            && !tape_set.contains(&blank_symbol.value)
        {
            diagnostics.push(err(
                "SEM003",
                "blank is not in the tape alphabet",
                blank_symbol.span,
            ));
        }
        for symbol in &alphabet {
            if !tape_set.contains(symbol) {
                diagnostics.push(err(
                    "SEM003",
                    format!("input symbol `{symbol}` is not in the tape alphabet"),
                    ast.span,
                ));
            }
        }
    }
    if explicit_alphabet {
        for symbol in &used_in {
            if !alphabet_set.contains(&symbol.value)
                && blank.as_ref().map(|b| &b.value) != Some(&symbol.value)
                && !tape_set.contains(&symbol.value)
            {
                diagnostics.push(err(
                    "SEM003",
                    format!("symbol `{}` is not in the declared alphabet", symbol.value),
                    symbol.span,
                ));
            }
        }
    }
    if family != Family::Ntm {
        let mut seen = HashSet::new();
        for (edge, span, from) in &edges {
            if !seen.insert((from.clone(), edge.read.clone())) {
                diagnostics.push(err(
                    "SEM008",
                    "deterministic turing machine has two transitions for the same state and read",
                    *span,
                ));
            }
        }
    }
    let accept_set: HashSet<_> = accept.iter().cloned().collect();
    for state in &reject {
        if accept_set.contains(state) {
            diagnostics.push(err(
                "SEM002",
                format!("state `{state}` cannot be both accept and reject"),
                ast.span,
            ));
        }
    }
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    let machine = Turing {
        name: ast.name.value,
        tapes: tapes.unwrap_or(1),
        alphabet: alphabet.into_iter().map(Symbol).collect(),
        tape: tape.into_iter().map(Symbol).collect(),
        blank: Symbol(blank.unwrap().value),
        states: states.into_iter().map(StateId).collect(),
        initial: StateId(initial.unwrap()),
        accept: accept.into_iter().map(StateId).collect(),
        reject: reject.into_iter().map(StateId).collect(),
        transitions: edges.into_iter().map(|e| e.0).collect(),
    };
    Ok(match family {
        Family::Ntm => Machine::Ntm(machine),
        Family::Mtm => Machine::Mtm(machine),
        _ => Machine::Tm(machine),
    })
}
