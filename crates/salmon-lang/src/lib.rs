//! Parse, validate and simulate finite automata. Start with [parse], then pass
//! a slice of [Symbol] values to [accepts]. Use [render_diagnostic] to display errors.
#![cfg_attr(doctest, doc = include_str!("../../../docs/api.md"))]

/// Source positions and validation errors.
pub mod diagnostic;
/// Public data structures for finite automata.
pub mod model;

pub use diagnostic::{Diagnostic, Severity, Span, render_diagnostic};
pub use model::{
    AcceptMode, Automaton, AutomatonKind, Family, HeadMove, Machine, PdaEdge, Pushdown, StateId,
    Symbol, TmEdge, Transducer, TransducerEdge, Transition, Turing,
};

mod ast;
mod lexer;

mod parser;

mod family;
mod machine_sim;
mod semantic;

mod simulation;

pub use simulation::accepts;

/// Parse and validate one UTF-8 automaton. Keep the source for [render_diagnostic].
///
/// # Errors
/// Returns lexical and syntax diagnostics first. Semantic checks require a valid tree.
pub fn parse(source_name: &str, source: &str) -> Result<Automaton, Vec<Diagnostic>> {
    if source.len() > MAX_SOURCE {
        return Err(vec![Diagnostic::error(
            "LIM001",
            "source exceeds 65536 bytes",
            Span::new(0, 0),
        )]);
    }
    let (tokens, mut diagnostics) = lexer::lex(source);

    match parser::parse_tokens(&tokens) {
        Ok(ast) if diagnostics.is_empty() => semantic::analyze(ast),
        Ok(_) => Err(diagnostics),
        Err(mut parser_diagnostics) => {
            diagnostics.append(&mut parser_diagnostics);
            let _ = source_name;
            Err(diagnostics)
        }
    }
}

/// Parse and validate any supported family. Finite automata keep [parse].
pub fn parse_machine(source_name: &str, source: &str) -> Result<Machine, Vec<Diagnostic>> {
    if source.len() > MAX_SOURCE {
        return Err(vec![Diagnostic::error(
            "LIM001",
            "source exceeds 65536 bytes",
            Span::new(0, 0),
        )]);
    }
    let (tokens, mut diagnostics) = lexer::lex(source);
    match parser::parse_tokens(&tokens) {
        Ok(ast) if diagnostics.is_empty() => family::analyze_machine(ast),
        Ok(_) => Err(diagnostics),
        Err(mut parser_diagnostics) => {
            diagnostics.append(&mut parser_diagnostics);
            let _ = source_name;
            Err(diagnostics)
        }
    }
}

/// Maximum source file size in bytes.
pub const MAX_SOURCE: usize = 65536;
mod format;
/// Shared word tokenizer for the CLI and browser.
pub mod input;
pub use format::{
    emit, emit_machine, export_json, export_machine_json, import_json, import_machine_json,
    validate, validate_machine,
};
pub use machine_sim::{MachineSession, simulate_machine};
mod report;
pub use report::report;
pub use simulation::{Frame, Limits, Outcome, Session};
/// Finite-state transformations with explicit resource limits.
pub mod operations;
