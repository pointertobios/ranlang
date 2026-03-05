use std::{
    error::Error,
    fmt::Display,
    process::{ExitCode, Termination},
};

use crate::lexer::span::Span;

pub type CompileResult<T> = Result<CompileOk<T>, CompileError>;

#[derive(Debug, Clone)]
pub struct CompileError {
    pub span: Option<Span>,
    pub kind: CompileErrorKind,
    pub warns: Vec<CompileWarn>,
}

#[derive(Debug, Clone)]
pub enum CompileErrorKind {
    Fatal(String),
    Lexical(LexicalError),
}

impl CompileError {
    pub fn fatal(message: impl Into<String>) -> Self {
        Self {
            span: None,
            kind: CompileErrorKind::Fatal(message.into()),
            warns: vec![],
        }
    }

    pub fn lexical(err: LexicalError) -> Self {
        Self {
            span: None,
            kind: CompileErrorKind::Lexical(err),
            warns: vec![],
        }
    }

    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    pub fn attach_span_if_missing(mut self, span: Span) -> Self {
        if self.span.is_none() {
            self.span = Some(span);
        }
        self
    }

    pub fn with_warnings(mut self, warning: Vec<CompileWarn>) -> Self {
        self.warns.extend(warning);
        self
    }
}

impl Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.span {
            Some(span) => write!(f, "{:?} @ {:?}", self.kind, span),
            None => write!(f, "{:?}", self.kind),
        }
    }
}

impl Error for CompileError {}

#[derive(Debug, Clone)]
pub enum LexicalError {
    InvalidCharacter(char),
    InvalidUtf8CodePoint(String),
    UnexpectedEndOfGroup { expected: Option<char>, found: char },
    Expected(&'static str, String),
    IntegerOverflow(String),
}

#[derive(Debug, Clone)]
pub struct CompileWarn {
    pub span: Option<Span>,
    pub message: String,
}

impl CompileWarn {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            span: None,
            message: message.into(),
        }
    }

    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }
}

impl Display for CompileWarn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.span {
            Some(span) => write!(f, "{} @ {:?}", self.message, span),
            None => write!(f, "{}", self.message),
        }
    }
}

pub struct CompileOk<T>(pub T, pub Vec<CompileWarn>);

impl<T> CompileOk<T> {
    pub fn new(value: T) -> Self {
        CompileOk(value, vec![])
    }

    pub fn with_warning(mut self, warning: CompileWarn) -> Self {
        self.1.push(warning);
        self
    }

    pub fn push_warning(&mut self, warning: CompileWarn) {
        self.1.push(warning);
    }

    pub fn take(self, warning_vec: &mut Vec<CompileWarn>) -> T {
        warning_vec.extend(self.1);
        self.0
    }
}

impl<T> Termination for CompileOk<T> {
    fn report(self) -> std::process::ExitCode {
        ExitCode::SUCCESS
    }
}
