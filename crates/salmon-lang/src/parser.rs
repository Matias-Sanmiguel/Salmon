use crate::ast::{AstAutomaton, AstInput, AstItem, AstState, AstTransition, Spanned};
use crate::diagnostic::{Diagnostic, Span};
use crate::lexer::{Token, TokenKind};
use crate::model::Family;

pub(crate) fn parse_tokens(tokens: &[Token]) -> Result<AstAutomaton, Vec<Diagnostic>> {
    if tokens.is_empty() {
        return Err(vec![Diagnostic::error(
            "SYN001",
            "expected an automaton declaration",
            Span::new(0, 0),
        )]);
    }

    let mut parser = Parser::new(tokens);
    let automaton = parser.parse_automaton();

    if parser.diagnostics.is_empty() {
        Ok(automaton.expect("a parser without diagnostics produces an automaton"))
    } else {
        Err(parser.diagnostics)
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    position: usize,
    diagnostics: Vec<Diagnostic>,
    family: Family,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            position: 0,
            diagnostics: Vec::new(),
            family: Family::Nfa,
        }
    }

    fn parse_automaton(&mut self) -> Option<AstAutomaton> {
        self.skip_newlines();
        let kind = self.parse_kind()?;
        self.family = kind.value;
        let name = self.parse_identifier("an automaton name")?;
        self.expect("`{`", |kind| matches!(kind, TokenKind::LeftBrace))?;

        let mut items = Vec::new();
        let closing_span = loop {
            self.skip_newlines();
            match &self.current().kind {
                TokenKind::RightBrace => {
                    let span = self.current().span;
                    self.advance();
                    break span;
                }
                TokenKind::Eof => {
                    self.error("SYN002", "unclosed `{`", self.current().span);
                    return None;
                }
                _ => match self.parse_item() {
                    Some(item) => items.push(item),
                    None => self.recover_item(),
                },
            }
        };

        self.skip_newlines();
        if !matches!(self.current().kind, TokenKind::Eof) {
            self.error(
                "SYN001",
                "unexpected token after automaton declaration",
                self.current().span,
            );
        }

        let start = kind.span.start;
        Some(AstAutomaton {
            kind,
            name,
            items,
            span: Span::new(start, closing_span.end),
        })
    }

    fn parse_kind(&mut self) -> Option<Spanned<Family>> {
        let token = self.current().clone();
        let value = match &token.kind {
            TokenKind::Dfa => Family::Dfa,
            TokenKind::Nfa => Family::Nfa,
            TokenKind::Enfa => Family::Enfa,
            TokenKind::Identifier(name) => match Family::from_keyword(name) {
                Some(family) if !family.is_finite() => family,
                _ => {
                    self.error("SYN001", "expected `dfa`, `nfa`, or `enfa`", token.span);
                    return None;
                }
            },
            _ => {
                self.error("SYN001", "expected `dfa`, `nfa`, or `enfa`", token.span);
                return None;
            }
        };
        self.advance();
        Some(Spanned {
            value,
            span: token.span,
        })
    }

    fn parse_item(&mut self) -> Option<AstItem> {
        let kind = self.current().kind.clone();
        match kind {
            TokenKind::Alphabet => self.parse_alphabet(),
            TokenKind::Initial => self.parse_initial(),
            TokenKind::Final => self.parse_final(),
            TokenKind::Identifier(name) if self.declaration_ahead(&name) => {
                self.parse_family_declaration(name)
            }
            TokenKind::Identifier(_) => self.parse_state(),
            _ => {
                self.error(
                    "SYN001",
                    "expected a declaration or state row",
                    self.current().span,
                );
                None
            }
        }
    }

    fn declaration_ahead(&mut self, name: &str) -> bool {
        if self.family.is_finite() || !self.next_non_newline_is_colon() {
            return false;
        }
        matches!(
            (self.family, name),
            (Family::Mealy | Family::Moore, "output")
                | (Family::Npda | Family::Dpda, "stack" | "start" | "accept")
                | (
                    Family::Tm | Family::Ntm | Family::Mtm,
                    "tape" | "blank" | "tapes" | "accept" | "reject"
                )
        )
    }

    fn parse_family_declaration(&mut self, name: String) -> Option<AstItem> {
        let start = self.current().span.start;
        self.advance();
        self.expect("`:`", |kind| matches!(kind, TokenKind::Colon))?;
        match name.as_str() {
            "output" => {
                let symbols = self.parse_symbol_list("an output symbol")?;
                let end = symbols.last().map(|s| s.span.end).unwrap_or(start);
                Some(AstItem::OutputAlphabet {
                    symbols,
                    span: Span::new(start, end),
                })
            }
            "stack" => {
                let symbols = self.parse_symbol_list("a stack symbol")?;
                let end = symbols.last().map(|s| s.span.end).unwrap_or(start);
                Some(AstItem::StackAlphabet {
                    symbols,
                    span: Span::new(start, end),
                })
            }
            "tape" => {
                let symbols = self.parse_symbol_list("a tape symbol")?;
                let end = symbols.last().map(|s| s.span.end).unwrap_or(start);
                Some(AstItem::TapeAlphabet {
                    symbols,
                    span: Span::new(start, end),
                })
            }
            "start" => {
                let symbol = self.parse_symbol("a stack start symbol")?;
                Some(AstItem::StackStart {
                    span: Span::new(start, symbol.span.end),
                    symbol,
                })
            }
            "blank" => {
                let symbol = self.parse_symbol("a blank symbol")?;
                Some(AstItem::Blank {
                    span: Span::new(start, symbol.span.end),
                    symbol,
                })
            }
            "tapes" => {
                self.skip_newlines();
                let token = self.current().clone();
                let TokenKind::Integer(count) = token.kind else {
                    self.error("SYN001", "expected a tape count", token.span);
                    return None;
                };
                self.advance();
                Some(AstItem::Tapes {
                    count: Spanned {
                        value: count,
                        span: token.span,
                    },
                    span: Span::new(start, token.span.end),
                })
            }
            "accept" if matches!(self.family, Family::Npda | Family::Dpda) => {
                self.skip_newlines();
                let token = self.current().clone();
                let mode = match token.kind {
                    TokenKind::Final => "final".to_owned(),
                    TokenKind::Identifier(value) => value,
                    _ => {
                        self.error("SYN001", "expected final or empty", token.span);
                        return None;
                    }
                };
                self.advance();
                Some(AstItem::AcceptMode {
                    span: Span::new(start, token.span.end),
                    mode: Spanned {
                        value: mode,
                        span: token.span,
                    },
                })
            }
            "accept" => {
                let states = self.parse_state_list("an accept state")?;
                let end = states.last().map(|s| s.span.end).unwrap_or(start);
                Some(AstItem::AcceptStates {
                    states,
                    span: Span::new(start, end),
                })
            }
            "reject" => {
                let states = self.parse_state_list("a reject state")?;
                let end = states.last().map(|s| s.span.end).unwrap_or(start);
                Some(AstItem::RejectStates {
                    states,
                    span: Span::new(start, end),
                })
            }
            _ => None,
        }
    }

    fn parse_symbol_list(&mut self, expected: &str) -> Option<Vec<Spanned<String>>> {
        self.skip_newlines();
        if matches!(self.current().kind, TokenKind::LeftBracket) {
            self.advance();
            self.expect("`]`", |kind| matches!(kind, TokenKind::RightBracket))?;
            return Some(vec![]);
        }
        let mut symbols = vec![self.parse_symbol(expected)?];
        self.skip_newlines();
        while matches!(self.current().kind, TokenKind::Comma) {
            self.advance();
            symbols.push(self.parse_symbol(&format!("{expected} after `,`"))?);
            self.skip_newlines();
        }
        Some(symbols)
    }

    fn parse_state_list(&mut self, expected: &str) -> Option<Vec<Spanned<String>>> {
        self.skip_newlines();
        if matches!(self.current().kind, TokenKind::LeftBracket) {
            self.advance();
            self.expect("`]`", |kind| matches!(kind, TokenKind::RightBracket))?;
            return Some(vec![]);
        }
        let mut states = vec![self.parse_identifier(expected)?];
        self.skip_newlines();
        while matches!(self.current().kind, TokenKind::Comma) {
            self.advance();
            states.push(self.parse_identifier(&format!("{expected} after `,`"))?);
            self.skip_newlines();
        }
        Some(states)
    }

    fn parse_alphabet(&mut self) -> Option<AstItem> {
        let start = self.current().span.start;
        self.advance();
        self.expect("`:`", |kind| matches!(kind, TokenKind::Colon))?;

        self.skip_newlines();
        if matches!(self.current().kind, TokenKind::LeftBracket) {
            self.advance();
            let end = self
                .expect("`]`", |kind| matches!(kind, TokenKind::RightBracket))?
                .span
                .end;
            return Some(AstItem::Alphabet {
                symbols: vec![],
                span: Span::new(start, end),
            });
        }
        let mut symbols = vec![self.parse_symbol("an alphabet symbol")?];
        self.skip_newlines();
        while matches!(self.current().kind, TokenKind::Comma) {
            self.advance();
            symbols.push(self.parse_symbol("an alphabet symbol after `,`")?);
            self.skip_newlines();
        }
        let end = symbols.last()?.span.end;
        Some(AstItem::Alphabet {
            symbols,
            span: Span::new(start, end),
        })
    }

    fn parse_initial(&mut self) -> Option<AstItem> {
        let start = self.current().span.start;
        self.advance();
        self.expect("`:`", |kind| matches!(kind, TokenKind::Colon))?;
        let state = self.parse_identifier("an initial state")?;
        Some(AstItem::Initial {
            span: Span::new(start, state.span.end),
            state,
        })
    }

    fn parse_final(&mut self) -> Option<AstItem> {
        let start = self.current().span.start;
        self.advance();
        self.expect("`:`", |kind| matches!(kind, TokenKind::Colon))?;

        self.skip_newlines();
        if matches!(self.current().kind, TokenKind::LeftBracket) {
            self.advance();
            let end = self
                .expect("`]`", |kind| matches!(kind, TokenKind::RightBracket))?
                .span
                .end;
            return Some(AstItem::Final {
                states: vec![],
                span: Span::new(start, end),
            });
        }
        let mut states = vec![self.parse_identifier("a final state")?];
        self.skip_newlines();
        while matches!(self.current().kind, TokenKind::Comma) {
            self.advance();
            states.push(self.parse_identifier("a final state after `,`")?);
            self.skip_newlines();
        }
        let end = states.last()?.span.end;
        Some(AstItem::Final {
            states,
            span: Span::new(start, end),
        })
    }

    fn parse_state(&mut self) -> Option<AstItem> {
        let name = self.parse_identifier("a state name")?;
        self.expect("`:`", |kind| matches!(kind, TokenKind::Colon))?;

        self.skip_newlines();
        if matches!(self.current().kind, TokenKind::LeftBracket) {
            self.advance();
            let end = self
                .expect("`]`", |kind| matches!(kind, TokenKind::RightBracket))?
                .span
                .end;
            return Some(AstItem::State(AstState {
                span: Span::new(name.span.start, end),
                name,
                transitions: vec![],
            }));
        }
        if self.family == Family::Moore && self.moore_output_ahead() {
            let symbol = self.parse_symbol("a state output")?;
            return Some(AstItem::StateOutput {
                span: Span::new(name.span.start, symbol.span.end),
                state: name,
                symbol,
            });
        }
        let mut transitions = vec![self.parse_transition()?];
        self.skip_newlines();
        while matches!(self.current().kind, TokenKind::Comma) {
            self.advance();
            transitions.push(self.parse_transition()?);
            self.skip_newlines();
        }
        let end = transitions.last()?.span.end;
        Some(AstItem::State(AstState {
            span: Span::new(name.span.start, end),
            name,
            transitions,
        }))
    }

    fn moore_output_ahead(&mut self) -> bool {
        self.skip_newlines();
        let start = self.position;
        let symbol = matches!(
            self.current().kind,
            TokenKind::Identifier(_) | TokenKind::String(_)
        );
        if !symbol {
            return false;
        }
        self.advance();
        self.skip_newlines();
        let output = !matches!(
            self.current().kind,
            TokenKind::Equals | TokenKind::Slash | TokenKind::Comma
        );
        self.position = start;
        output
    }

    fn parse_transition(&mut self) -> Option<AstTransition> {
        match self.family {
            Family::Mealy => self.parse_mealy_transition(),
            Family::Npda | Family::Dpda => self.parse_pda_transition(),
            Family::Tm | Family::Ntm | Family::Mtm => self.parse_tm_transition(),
            _ => self.parse_fa_transition(),
        }
    }

    fn empty_transition(
        input: Spanned<AstInput>,
        destinations: Vec<Spanned<String>>,
        span: Span,
    ) -> AstTransition {
        AstTransition {
            input,
            destinations,
            span,
            output: None,
            pop: None,
            push: None,
            reads: vec![],
            writes: vec![],
            moves: vec![],
        }
    }

    fn parse_fa_transition(&mut self) -> Option<AstTransition> {
        let input = self.parse_input()?;
        self.expect("`=`", |kind| matches!(kind, TokenKind::Equals))?;
        let destinations = self.parse_destinations()?;
        let end = destinations.last()?.span.end;
        Some(Self::empty_transition(
            input.clone(),
            destinations,
            Span::new(input.span.start, end),
        ))
    }

    fn parse_mealy_transition(&mut self) -> Option<AstTransition> {
        let input = self.parse_input()?;
        self.expect("`=`", |kind| matches!(kind, TokenKind::Equals))?;
        let dest = self.parse_identifier("a destination state")?;
        self.expect("`/`", |kind| matches!(kind, TokenKind::Slash))?;
        let output = self.parse_symbol("a Mealy output")?;
        Some(AstTransition {
            span: Span::new(input.span.start, output.span.end),
            input,
            destinations: vec![dest],
            output: Some(output),
            pop: None,
            push: None,
            reads: vec![],
            writes: vec![],
            moves: vec![],
        })
    }

    fn parse_pda_transition(&mut self) -> Option<AstTransition> {
        let input = self.parse_input()?;
        self.expect("`/`", |kind| matches!(kind, TokenKind::Slash))?;
        let pop = self.parse_symbol("a stack pop symbol")?;
        self.expect("`=`", |kind| matches!(kind, TokenKind::Equals))?;
        let dest = self.parse_identifier("a destination state")?;
        self.expect("`/`", |kind| matches!(kind, TokenKind::Slash))?;
        let push = self.parse_push_list()?;
        let end = push.last().map(|s| s.span.end).unwrap_or(dest.span.end);
        Some(AstTransition {
            span: Span::new(input.span.start, end),
            input,
            destinations: vec![dest],
            output: None,
            pop: Some(pop),
            push: Some(push),
            reads: vec![],
            writes: vec![],
            moves: vec![],
        })
    }

    fn parse_push_list(&mut self) -> Option<Vec<Spanned<String>>> {
        self.skip_newlines();
        if matches!(self.current().kind, TokenKind::LeftBracket) {
            self.advance();
            if matches!(self.current().kind, TokenKind::RightBracket) {
                self.advance();
                return Some(vec![]);
            }
            let mut symbols = vec![self.parse_symbol("a push symbol")?];
            loop {
                self.skip_newlines();
                match self.current().kind {
                    TokenKind::Comma => {
                        self.advance();
                        symbols.push(self.parse_symbol("a push symbol after `,`")?);
                    }
                    TokenKind::RightBracket => {
                        self.advance();
                        return Some(symbols);
                    }
                    _ => {
                        self.error(
                            "SYN001",
                            "expected `,` or `]` in push list",
                            self.current().span,
                        );
                        return None;
                    }
                }
            }
        }
        let symbol = self.parse_symbol("a push symbol or `[]`")?;
        Some(vec![symbol])
    }

    fn parse_tm_transition(&mut self) -> Option<AstTransition> {
        let reads = self.parse_read_list()?;
        self.expect("`=`", |kind| matches!(kind, TokenKind::Equals))?;
        let writes = self.parse_write_list()?;
        self.expect("`/`", |kind| matches!(kind, TokenKind::Slash))?;
        let moves = self.parse_move_list()?;
        self.expect("`/`", |kind| matches!(kind, TokenKind::Slash))?;
        let destinations = self.parse_destinations()?;
        let start = reads.first()?.span.start;
        let end = destinations.last()?.span.end;
        Some(AstTransition {
            span: Span::new(start, end),
            input: reads[0].clone(),
            destinations,
            output: None,
            pop: None,
            push: None,
            reads,
            writes,
            moves,
        })
    }

    fn parse_read_list(&mut self) -> Option<Vec<Spanned<AstInput>>> {
        let mut reads = vec![self.parse_input()?];
        if self.family == Family::Mtm {
            self.skip_newlines();
            while matches!(self.current().kind, TokenKind::Comma) {
                self.advance();
                reads.push(self.parse_input()?);
                self.skip_newlines();
            }
        }
        Some(reads)
    }

    fn parse_write_list(&mut self) -> Option<Vec<Spanned<String>>> {
        let mut writes = vec![self.parse_symbol("a write symbol")?];
        if self.family == Family::Mtm {
            self.skip_newlines();
            while matches!(self.current().kind, TokenKind::Comma) {
                // stop if the next comma belongs to a later transition? TM rows use one transition
                self.advance();
                writes.push(self.parse_symbol("a write symbol after `,`")?);
                self.skip_newlines();
            }
        }
        Some(writes)
    }

    fn parse_move_list(&mut self) -> Option<Vec<Spanned<String>>> {
        let mut moves = vec![self.parse_move()?];
        if self.family == Family::Mtm {
            self.skip_newlines();
            while matches!(self.current().kind, TokenKind::Comma) {
                self.advance();
                moves.push(self.parse_move()?);
                self.skip_newlines();
            }
        }
        Some(moves)
    }

    fn parse_move(&mut self) -> Option<Spanned<String>> {
        self.skip_newlines();
        let token = self.current().clone();
        let TokenKind::Identifier(value) = token.kind else {
            self.error("SYN001", "expected `L`, `R`, or `S`", token.span);
            return None;
        };
        if !matches!(value.as_str(), "L" | "R" | "S") {
            self.error("SYN001", "expected `L`, `R`, or `S`", token.span);
            return None;
        }
        self.advance();
        Some(Spanned {
            value,
            span: token.span,
        })
    }

    fn parse_input(&mut self) -> Option<Spanned<AstInput>> {
        self.skip_newlines();
        let token = self.current().clone();
        let value = match token.kind {
            TokenKind::Identifier(value) | TokenKind::String(value) => AstInput::Symbol(value),
            TokenKind::Epsilon => AstInput::Epsilon,
            _ => {
                self.error("SYN001", "expected a transition input", token.span);
                return None;
            }
        };
        self.advance();
        Some(Spanned {
            value,
            span: token.span,
        })
    }

    fn parse_destinations(&mut self) -> Option<Vec<Spanned<String>>> {
        self.skip_newlines();
        if !matches!(self.current().kind, TokenKind::LeftBracket) {
            return Some(vec![self.parse_identifier("a destination state")?]);
        }

        self.advance();
        if self.destination_list_is_unclosed() {
            self.error("SYN002", "unclosed `[`", self.current().span);
            return None;
        }
        let mut destinations = vec![self.parse_identifier("a destination state")?];
        loop {
            self.skip_newlines();
            match self.current().kind {
                TokenKind::Comma => {
                    self.advance();
                    if self.destination_list_is_unclosed() {
                        self.error("SYN002", "unclosed `[`", self.current().span);
                        return None;
                    }
                    destinations.push(self.parse_identifier("a destination state after `,`")?);
                }
                TokenKind::RightBracket => {
                    self.advance();
                    return Some(destinations);
                }
                TokenKind::Eof | TokenKind::RightBrace => {
                    self.error("SYN002", "unclosed `[`", self.current().span);
                    return None;
                }
                _ if self.starts_item() => {
                    self.error("SYN002", "unclosed `[`", self.current().span);
                    return None;
                }
                _ => {
                    self.error(
                        "SYN001",
                        "expected `,` or `]` in destination list",
                        self.current().span,
                    );
                    return None;
                }
            }
        }
    }

    fn parse_symbol(&mut self, expected: &str) -> Option<Spanned<String>> {
        self.skip_newlines();
        let token = self.current().clone();
        let value = match token.kind {
            TokenKind::Identifier(value) | TokenKind::String(value) => value,
            _ => {
                self.error("SYN001", format!("expected {expected}"), token.span);
                return None;
            }
        };
        self.advance();
        Some(Spanned {
            value,
            span: token.span,
        })
    }

    fn parse_identifier(&mut self, expected: &str) -> Option<Spanned<String>> {
        self.skip_newlines();
        let token = self.current().clone();
        let TokenKind::Identifier(value) = token.kind else {
            self.error("SYN001", format!("expected {expected}"), token.span);
            return None;
        };
        self.advance();
        Some(Spanned {
            value,
            span: token.span,
        })
    }

    fn current(&self) -> &Token {
        &self.tokens[self.position]
    }

    fn advance(&mut self) {
        if self.position + 1 < self.tokens.len() {
            self.position += 1;
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.current().kind, TokenKind::Newline) {
            self.advance();
        }
    }

    fn expect(
        &mut self,
        expected: &str,
        matches_expected: impl FnOnce(&TokenKind) -> bool,
    ) -> Option<Token> {
        self.skip_newlines();
        let token = self.current().clone();
        if matches_expected(&token.kind) {
            self.advance();
            Some(token)
        } else {
            self.error("SYN001", format!("expected {expected}"), token.span);
            None
        }
    }

    fn error(&mut self, code: &'static str, message: impl Into<String>, span: Span) {
        self.diagnostics
            .push(Diagnostic::error(code, message, span));
    }

    fn destination_list_is_unclosed(&mut self) -> bool {
        self.skip_newlines();
        matches!(self.current().kind, TokenKind::Eof | TokenKind::RightBrace) || self.starts_item()
    }

    fn starts_item(&self) -> bool {
        matches!(
            self.current().kind,
            TokenKind::Alphabet | TokenKind::Initial | TokenKind::Final
        ) || matches!(self.current().kind, TokenKind::Identifier(_))
            && self.next_non_newline_is_colon()
    }

    fn next_non_newline_is_colon(&self) -> bool {
        self.tokens
            .iter()
            .skip(self.position + 1)
            .find(|token| !matches!(token.kind, TokenKind::Newline))
            .is_some_and(|token| matches!(token.kind, TokenKind::Colon))
    }

    fn recover_item(&mut self) {
        while !matches!(
            self.current().kind,
            TokenKind::Newline | TokenKind::RightBrace | TokenKind::Eof
        ) && !self.starts_item()
        {
            self.advance();
        }
        if matches!(self.current().kind, TokenKind::Newline) {
            self.advance();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::AstItem;
    use crate::lexer::lex;

    #[test]
    fn parses_compact_state_rows_and_multiple_destinations() {
        let source = "enfa example { initial: q0 final: q2 q0: a=[q0, q1], eps=q2 }";
        let (tokens, lex_errors) = lex(source);
        assert!(lex_errors.is_empty());
        let ast = parse_tokens(&tokens).unwrap();
        assert_eq!(ast.name.value, "example");
        let state = ast
            .items
            .iter()
            .find_map(|item| match item {
                AstItem::State(state) => Some(state),
                _ => None,
            })
            .unwrap();
        assert_eq!(state.transitions.len(), 2);
        assert_eq!(state.transitions[0].destinations.len(), 2);
    }

    #[test]
    fn rejects_a_second_automaton() {
        let (tokens, _) = lex("dfa a {} nfa b {}");
        let errors = parse_tokens(&tokens).unwrap_err();
        assert_eq!(errors[0].code, "SYN001");
    }

    #[test]
    fn recovers_at_a_newline_and_reports_multiple_errors() {
        let (tokens, _) = lex("dfa x {\ninitial q0\nfinal q1\n}");
        let errors = parse_tokens(&tokens).unwrap_err();
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn reports_unclosed_braces_and_destination_lists() {
        for source in ["dfa x {", "nfa x { q0: a=[q1 }"] {
            let (tokens, _) = lex(source);
            let errors = parse_tokens(&tokens).unwrap_err();
            assert!(errors.iter().any(|error| error.code == "SYN002"));
        }
    }

    #[test]
    fn treats_newlines_as_trivia_inside_productions() {
        let source = "nfa x {\ninitial:\nq0\nq0:\na=q1\nq1: a=[q0,\nq1]\n}";
        let (tokens, lex_errors) = lex(source);
        assert!(lex_errors.is_empty());

        let ast = parse_tokens(&tokens).unwrap();
        let states = ast
            .items
            .iter()
            .filter_map(|item| match item {
                AstItem::State(state) => Some(state),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(states.len(), 2);
        assert_eq!(states[0].transitions[0].destinations[0].value, "q1");
        assert_eq!(states[1].transitions[0].destinations.len(), 2);
    }

    #[test]
    fn parses_a_bracketed_destination_list_after_a_newline() {
        let (tokens, lex_errors) = lex("nfa x { q0: a =\n[q1, q2] }");
        assert!(lex_errors.is_empty());

        let ast = parse_tokens(&tokens).unwrap();
        let state = ast
            .items
            .iter()
            .find_map(|item| match item {
                AstItem::State(state) => Some(state),
                _ => None,
            })
            .unwrap();
        assert_eq!(state.transitions[0].destinations.len(), 2);
    }

    #[test]
    fn reports_unclosed_destination_lists_at_item_boundaries() {
        for source in ["nfa x { q0: a=[q1\n}", "nfa x { q0: a=[q1 initial: q0 }"] {
            let (tokens, lex_errors) = lex(source);
            assert!(lex_errors.is_empty());

            let errors = parse_tokens(&tokens).unwrap_err();
            assert!(errors.iter().any(|error| error.code == "SYN002"));
        }
    }

    #[test]
    fn resumes_at_a_compact_declaration_after_an_unclosed_destination_list() {
        let (tokens, lex_errors) = lex("nfa x { q0: a=[q1 initial q0 }");
        assert!(lex_errors.is_empty());

        let errors = parse_tokens(&tokens).unwrap_err();
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].code, "SYN002");
        assert_eq!(errors[1].code, "SYN001");
    }
}
