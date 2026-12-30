use crate::diagnostic::Span;
use crate::model::Family;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Spanned<T> {
    pub value: T,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AstAutomaton {
    pub kind: Spanned<Family>,
    pub name: Spanned<String>,
    pub items: Vec<AstItem>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AstItem {
    Alphabet {
        symbols: Vec<Spanned<String>>,
        span: Span,
    },
    Initial {
        state: Spanned<String>,
        span: Span,
    },
    Final {
        states: Vec<Spanned<String>>,
        span: Span,
    },
    OutputAlphabet {
        symbols: Vec<Spanned<String>>,
        span: Span,
    },
    StackAlphabet {
        symbols: Vec<Spanned<String>>,
        span: Span,
    },
    StackStart {
        symbol: Spanned<String>,
        span: Span,
    },
    AcceptMode {
        mode: Spanned<String>,
        span: Span,
    },
    AcceptStates {
        states: Vec<Spanned<String>>,
        span: Span,
    },
    RejectStates {
        states: Vec<Spanned<String>>,
        span: Span,
    },
    TapeAlphabet {
        symbols: Vec<Spanned<String>>,
        span: Span,
    },
    Blank {
        symbol: Spanned<String>,
        span: Span,
    },
    Tapes {
        count: Spanned<u32>,
        span: Span,
    },
    StateOutput {
        state: Spanned<String>,
        symbol: Spanned<String>,
        span: Span,
    },
    State(AstState),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AstState {
    pub name: Spanned<String>,
    pub transitions: Vec<AstTransition>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AstTransition {
    pub input: Spanned<AstInput>,
    pub destinations: Vec<Spanned<String>>,
    pub span: Span,
    pub output: Option<Spanned<String>>,
    pub pop: Option<Spanned<String>>,
    pub push: Option<Vec<Spanned<String>>>,
    pub reads: Vec<Spanned<AstInput>>,
    pub writes: Vec<Spanned<String>>,
    pub moves: Vec<Spanned<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AstInput {
    Symbol(String),
    Epsilon,
}
