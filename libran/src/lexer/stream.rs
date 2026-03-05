use std::{marker::PhantomPinned, num::NonZeroUsize, path::Path, pin::Pin};

use super::{
    ident::Ident,
    literal::Literal,
    span::{LineColumn, Span},
};

use crate::{
    diagnosis::{CompileError, CompileOk, CompileResult, CompileWarn, LexicalError},
    utils::Utf8Size,
};

#[derive(Debug, Eq, PartialEq, Clone)]
pub enum Delimiter {
    /// ( ... )
    Parenthesis,
    /// { ... }
    Brace,
    /// [ ... ]
    Bracket,
    /// ∅ ... ∅
    None,
}

impl Delimiter {
    pub fn from_start_char(c: char) -> Option<Self> {
        match c {
            '(' => Some(Delimiter::Parenthesis),
            '{' => Some(Delimiter::Brace),
            '[' => Some(Delimiter::Bracket),
            _ => None,
        }
    }

    pub fn from_end_char(c: char) -> Option<Self> {
        match c {
            ')' => Some(Delimiter::Parenthesis),
            '}' => Some(Delimiter::Brace),
            ']' => Some(Delimiter::Bracket),
            _ => None,
        }
    }

    pub fn start(&self) -> char {
        match self {
            Delimiter::Parenthesis => '(',
            Delimiter::Brace => '{',
            Delimiter::Bracket => '[',
            Delimiter::None => '∅',
        }
    }

    pub fn end(&self) -> char {
        match self {
            Delimiter::Parenthesis => ')',
            Delimiter::Brace => '}',
            Delimiter::Bracket => ']',
            Delimiter::None => '∅',
        }
    }
}

#[derive(Debug)]
pub struct Group {
    stream: TokenStream,
    delimiter: Delimiter,
}

impl Group {
    pub fn stream(&self) -> &TokenStream {
        &self.stream
    }

    pub fn delimiter(&self) -> &Delimiter {
        &self.delimiter
    }
}

#[derive(Debug)]
pub enum Token {
    Group(Group),
    Comment(String),
    Literal(Literal),
    Punct(char),
    Ident(Ident),
}

impl Token {
    fn parse(source: &[char]) -> Option<CompileResult<(Token, usize)>> {
        if let Some(t) = Token::parse_comment(source) {
            return Some(t);
        }

        if let Some(result) = Literal::parse(source) {
            return Some(result);
        }

        if let Some(t) = Token::parse_punct(source) {
            return Some(t);
        }

        if let Some(result) = Ident::parse(source) {
            return Some(result);
        }

        None
    }

    fn parse_punct(source: &[char]) -> Option<CompileResult<(Token, usize)>> {
        if let Some(&c) = source.first()
            && c.is_ascii_punctuation()
            && c != '@'
        {
            return Some(Ok(CompileOk::new((Token::Punct(c), 1))));
        }

        None
    }

    fn parse_comment(source: &[char]) -> Option<CompileResult<(Token, usize)>> {
        // 行注释
        if source.starts_with(&['/', '/']) {
            let mut size = 2usize;
            let mut comment = String::new();
            for &c in source.iter().skip(2) {
                if c == '\n' {
                    break;
                }
                size += 1;
                comment.push(c);
            }
            return Some(Ok(CompileOk::new((Token::Comment(comment), size))));
        }

        // 块注释，带嵌套
        if source.starts_with(&['/', '*']) {
            let mut size = 2usize;
            let mut comment = String::new();
            let mut iter = source.iter().skip(2);
            let mut recurse = 0usize;
            let mut closed = false;
            while let Some(&c) = iter.next() {
                size += 1;
                if c == '*' && recurse == 0 {
                    match iter.next() {
                        Some(&'/') => {
                            size += 1;
                            closed = true;
                            break;
                        }
                        Some(&next_c) => {
                            comment.push(c);
                            comment.push(next_c);
                            size += 1;
                        }
                        None => {
                            comment.push(c);
                        }
                    }
                } else if c == '/' {
                    match iter.next() {
                        Some(&'*') => {
                            recurse += 1;
                            comment.push_str("/*");
                            size += 1;
                        }
                        Some(&next_c) => {
                            comment.push(c);
                            comment.push(next_c);
                            size += 1;
                        }
                        None => {
                            comment.push(c);
                        }
                    }
                } else if c == '*' && recurse > 0 {
                    match iter.next() {
                        Some(&'/') => {
                            recurse -= 1;
                            comment.push_str("*/");
                            size += 1;
                        }
                        Some(&next_c) => {
                            comment.push(c);
                            comment.push(next_c);
                            size += 1;
                        }
                        None => {
                            comment.push(c);
                        }
                    }
                } else {
                    comment.push(c);
                }
            }

            if !closed {
                return Some(Err(CompileError::lexical(LexicalError::Expected(
                    "*/ to close block comment",
                    "".to_string(),
                ))));
            }

            return Some(Ok(CompileOk::new((Token::Comment(comment), size))));
        }

        None
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum WhiteSpace {
    Space,
    NewLine,
    None,
}

#[derive(Debug)]
pub struct TokenTree {
    token: Token,
    span: Span,
    leading_whitespace: WhiteSpace,
    trailing_whitespace: WhiteSpace,
}

impl TokenTree {
    pub fn token(&self) -> &Token {
        &self.token
    }

    pub fn span(&self) -> &Span {
        &self.span
    }

    pub fn leading_whitespace(&self) -> WhiteSpace {
        self.leading_whitespace
    }

    pub fn trailing_whitespace(&self) -> WhiteSpace {
        self.trailing_whitespace
    }
}

#[derive(Debug)]
pub struct TokenStream {
    tokens: Vec<TokenTree>,
}

impl IntoIterator for TokenStream {
    type Item = TokenTree;
    type IntoIter = std::vec::IntoIter<TokenTree>;

    fn into_iter(self) -> Self::IntoIter {
        self.tokens.into_iter()
    }
}

impl TokenStream {
    pub fn parse(file: &Path, source: String) -> CompileResult<Self> {
        let mut warnings: Vec<CompileWarn> = vec![];

        let mut parse_stack = vec![];
        let mut tokens_stack = vec![vec![]];
        let mut start_linecolumn_stack = vec![];
        let mut start_bytepos_stack = vec![];
        let mut ctx = LexerContext::new(file, source);

        for parse_result in ctx.as_mut().iter() {
            match parse_result.value {
                ParseResultInner::TokenTree(t, mut warns) => {
                    warnings.append(&mut warns);
                    tokens_stack.last_mut().unwrap().push(t)
                }
                ParseResultInner::GroupStart(delimiter) => {
                    parse_stack.push(delimiter);
                    tokens_stack.push(vec![]);
                    start_linecolumn_stack.push(parse_result.previous_state.position);
                    start_bytepos_stack.push(parse_result.previous_state.byte_position);
                }
                ParseResultInner::GroupEnd(delimiter) => match parse_stack.pop() {
                    Some(start) => {
                        if start != delimiter {
                            let span = Span {
                                file: file.to_string_lossy().to_string(),
                                start: parse_result.previous_state.position,
                                end: parse_result.current_state.position,
                                byte_range: parse_result.previous_state.byte_position
                                    ..parse_result.current_state.byte_position,
                            };
                            return Err(CompileError::lexical(
                                LexicalError::UnexpectedEndOfGroup {
                                    expected: Some(start.end()),
                                    found: delimiter.end(),
                                },
                            )
                            .with_span(span)
                            .with_warnings(warnings));
                        }

                        let tokens = tokens_stack.pop().unwrap();
                        let span = Span {
                            file: file.to_string_lossy().to_string(),
                            start: start_linecolumn_stack.pop().unwrap(),
                            end: parse_result.current_state.position,
                            byte_range: start_bytepos_stack.pop().unwrap()
                                ..parse_result.current_state.byte_position,
                        };
                        let trailing_whitespace = match parse_result.current_state.this_char() {
                            Some(c) => {
                                if c.is_whitespace() {
                                    WhiteSpace::Space
                                } else if c == '\n' {
                                    WhiteSpace::NewLine
                                } else {
                                    WhiteSpace::None
                                }
                            }
                            None => WhiteSpace::None,
                        };

                        let t = TokenTree {
                            token: Token::Group(Group {
                                stream: TokenStream { tokens },
                                delimiter,
                            }),
                            span,
                            leading_whitespace: tokens_stack
                                .last()
                                .unwrap()
                                .last()
                                .unwrap()
                                .trailing_whitespace(),
                            trailing_whitespace,
                        };
                        tokens_stack.last_mut().unwrap().push(t);
                    }
                    None => {
                        let span = Span {
                            file: file.to_string_lossy().to_string(),
                            start: parse_result.previous_state.position,
                            end: parse_result.current_state.position,
                            byte_range: parse_result.previous_state.byte_position
                                ..parse_result.current_state.byte_position,
                        };
                        return Err(CompileError::lexical(LexicalError::UnexpectedEndOfGroup {
                            expected: None,
                            found: delimiter.end(),
                        })
                        .with_span(span)
                        .with_warnings(warnings));
                    }
                },
                ParseResultInner::CompileError(e) => return Err(e.with_warnings(warnings)),
            }
        }

        Ok(CompileOk(
            TokenStream {
                tokens: tokens_stack.pop().unwrap(),
            },
            warnings,
        ))
    }
}

struct LexerContext {
    file: String,
    source_charlist: Vec<char>,

    _pin: PhantomPinned,
}

impl LexerContext {
    fn new(file: &Path, source: String) -> Pin<Box<Self>> {
        Box::pin(LexerContext {
            file: String::from(file.to_str().unwrap()),
            source_charlist: source.chars().collect(),
            _pin: PhantomPinned,
        })
    }

    fn iter(self: Pin<&mut Self>) -> LexerContextIter {
        LexerContextIter {
            file: self.file.clone(),
            current_state: LexerContextState {
                source_charlist: &self.source_charlist as *const Vec<char>,
                position: LineColumn {
                    line: NonZeroUsize::new(1).unwrap(),
                    column: NonZeroUsize::new(1).unwrap(),
                },
                char_position: 0,
                byte_position: 0,
                whitespace_last_time: WhiteSpace::None,
            },
            previous_state: None,
        }
    }
}

#[derive(Clone)]
struct LexerContextState {
    source_charlist: *const Vec<char>,
    position: LineColumn,
    char_position: usize,
    byte_position: usize,

    whitespace_last_time: WhiteSpace,
}

impl LexerContextState {
    fn this_char(&self) -> Option<char> {
        let source = unsafe { &*self.source_charlist };
        source.get(self.char_position).cloned()
    }
}

struct ParseResult {
    value: ParseResultInner,
    current_state: LexerContextState,
    previous_state: LexerContextState,
}

enum ParseResultInner {
    TokenTree(TokenTree, Vec<CompileWarn>),
    GroupStart(Delimiter),
    GroupEnd(Delimiter),
    CompileError(CompileError),
}

struct LexerContextIter {
    file: String,
    current_state: LexerContextState,
    previous_state: Option<LexerContextState>,
}

impl LexerContextIter {
    fn source_charlist(&self) -> &Vec<char> {
        unsafe { &*self.current_state.source_charlist }
    }

    fn next_char(&mut self) -> Option<char> {
        if self.current_state.char_position == self.source_charlist().len() {
            return None;
        }
        let c = *self
            .source_charlist()
            .get(self.current_state.char_position)
            .unwrap();
        if c == '\n' {
            self.current_state.position.line =
                NonZeroUsize::new(self.current_state.position.line.get() + 1).unwrap();
            self.current_state.position.column = NonZeroUsize::new(1).unwrap();
        } else {
            self.current_state.position.column =
                NonZeroUsize::new(self.current_state.position.column.get() + 1).unwrap();
        }
        self.current_state.char_position += 1;
        self.current_state.byte_position += c.utf8_size();
        Some(c)
    }

    fn rest_str(&self) -> &[char] {
        &self.source_charlist()[self.current_state.char_position..]
    }

    fn peek_char(&self, offset: usize) -> Option<char> {
        if self.current_state.char_position + offset == self.source_charlist().len() {
            return None;
        }
        Some(
            *self
                .source_charlist()
                .get(self.current_state.char_position + offset)
                .unwrap(),
        )
    }

    fn peek_char_unchecked(&self) -> char {
        *self
            .source_charlist()
            .get(self.current_state.char_position)
            .unwrap()
    }

    fn peek_whitespace(&mut self) -> WhiteSpace {
        if let Some(c) = self.peek_char(0) {
            if c.is_whitespace() {
                if c == '\n' {
                    WhiteSpace::NewLine
                } else {
                    WhiteSpace::Space
                }
            } else {
                WhiteSpace::None
            }
        } else {
            WhiteSpace::None
        }
    }

    fn skip_whitespace(&mut self) -> Vec<CompileWarn> {
        let mut warnings: Vec<CompileWarn> = vec![];

        // 记录“本行行尾空白”的开始位置（不含换行符本身）
        let mut trailing_ws_start: Option<LexerContextState> = None;
        let mut ended_on_eof = false;

        loop {
            let Some(c) = self.peek_char(0) else {
                ended_on_eof = true;
                break;
            };

            // BOM（U+FEFF）不是 is_whitespace()，但我们仍将其视作可跳过的“空白”并发出提示。
            if c == '\u{feff}' {
                let start_state = self.current_state.clone();
                self.next_char();
                self.current_state.whitespace_last_time = WhiteSpace::Space;
                let span = self.build_span_one_char_from(&start_state);
                warnings.push(
                    CompileWarn::new("BOM (U+FEFF) encountered; consider removing it")
                        .with_span(span),
                );
                continue;
            }

            let ws = self.peek_whitespace();
            if ws == WhiteSpace::None {
                break;
            }

            // 在消耗换行符之前，如果本行末尾有空白，给出 trailing whitespace 警告。
            if c == '\n' || c == '\r' {
                if let Some(start_state) = trailing_ws_start.take() {
                    let span = {
                        // 当前状态还在换行符处，end 正好是行尾空白的末尾。
                        let start = start_state.position;
                        let start_byte = start_state.byte_position;
                        self.build_span_with_start(start, start_byte)
                    };
                    warnings.push(
                        CompileWarn::new(
                            "trailing whitespace at end of line; consider removing it",
                        )
                        .with_span(span),
                    );
                }
            } else {
                // 非换行空白（space/tab/NBSP 等）：先做字符级别告警，再记录潜在的行尾空白起点。
                if trailing_ws_start.is_none() {
                    trailing_ws_start = Some(self.current_state.clone());
                }

                if c == '\t' {
                    let start_state = self.current_state.clone();
                    let span = self.build_span_one_char_from(&start_state);
                    warnings.push(
                        CompileWarn::new(
                            "tab character (\\t) used; consider replacing with spaces",
                        )
                        .with_span(span),
                    );
                }

                if c == '\u{00a0}' {
                    let start_state = self.current_state.clone();
                    let span = self.build_span_one_char_from(&start_state);
                    warnings.push(
                        CompileWarn::new(
                            "non-breaking space (U+00A0) used; consider replacing with a normal space",
                        )
                        .with_span(span),
                    );
                }
            }

            self.next_char();
            self.current_state.whitespace_last_time = ws;
        }

        // 文件结尾如果以空白结束，也算“行尾空白”；但如果是 token 间空白（后面还有 token），不能误报。
        if ended_on_eof {
            if let Some(start_state) = trailing_ws_start.take() {
                let span = {
                    let start = start_state.position;
                    let start_byte = start_state.byte_position;
                    self.build_span_with_start(start, start_byte)
                };
                warnings.push(
                    CompileWarn::new("trailing whitespace at end of file; consider removing it")
                        .with_span(span),
                );
            }
        }

        warnings
    }

    fn build_parse_result(
        &mut self,
        token: Token,
        span: Span,
        warnings: Vec<CompileWarn>,
    ) -> Option<ParseResult> {
        Some(ParseResult {
            value: ParseResultInner::TokenTree(
                TokenTree {
                    token,
                    span,
                    leading_whitespace: self.current_state.whitespace_last_time,
                    trailing_whitespace: self.peek_whitespace(),
                },
                warnings,
            ),
            current_state: self.current_state.clone(),
            previous_state: self.previous_state.clone().unwrap(),
        })
    }

    fn build_span_with_start(&self, start: LineColumn, start_byte: usize) -> Span {
        Span {
            file: self.file.clone(),
            start,
            end: self.current_state.position,
            byte_range: start_byte..self.current_state.byte_position,
        }
    }

    fn build_span_one_char_from(&self, start_state: &LexerContextState) -> Span {
        let start = start_state.position;
        let start_byte = start_state.byte_position;
        let c = unsafe { &*start_state.source_charlist }
            .get(start_state.char_position)
            .cloned();

        let (end, end_byte) = if let Some(c) = c {
            let mut end = start;
            if c == '\n' {
                end.line = NonZeroUsize::new(end.line.get() + 1).unwrap();
                end.column = NonZeroUsize::new(1).unwrap();
            } else {
                end.column = NonZeroUsize::new(end.column.get() + 1).unwrap();
            }
            (end, start_byte + c.utf8_size())
        } else {
            (start, start_byte)
        };

        Span {
            file: self.file.clone(),
            start,
            end,
            byte_range: start_byte..end_byte,
        }
    }
}

impl Iterator for LexerContextIter {
    type Item = ParseResult;

    fn next(&mut self) -> Option<Self::Item> {
        let mut warnings: Vec<CompileWarn> = vec![];
        warnings.extend(self.skip_whitespace());

        self.peek_char(0)?;

        let previous_state = self.current_state.clone();
        self.previous_state = Some(previous_state.clone());

        let c = self.peek_char_unchecked();

        if let Some(deli) = Delimiter::from_start_char(c) {
            self.next_char();
            return Some(ParseResult {
                value: ParseResultInner::GroupStart(deli),
                current_state: self.current_state.clone(),
                previous_state,
            });
        } else if let Some(deli) = Delimiter::from_end_char(c) {
            self.next_char();
            return Some(ParseResult {
                value: ParseResultInner::GroupEnd(deli),
                current_state: self.current_state.clone(),
                previous_state,
            });
        }

        let (token, size, token_warns) = match Token::parse(self.rest_str()) {
            Some(Ok(ok)) => {
                let (t, sz) = ok.0;
                (t, sz, ok.1)
            }
            Some(Err(e)) => {
                let span = self.build_span_one_char_from(&previous_state);
                return Some(ParseResult {
                    value: ParseResultInner::CompileError(
                        e.attach_span_if_missing(span).with_warnings(warnings),
                    ),
                    current_state: self.current_state.clone(),
                    previous_state,
                });
            }
            None => {
                let span = self.build_span_one_char_from(&previous_state);
                return Some(ParseResult {
                    value: ParseResultInner::CompileError(
                        CompileError::lexical(LexicalError::InvalidCharacter(
                            self.peek_char_unchecked(),
                        ))
                        .with_span(span)
                        .with_warnings(warnings),
                    ),
                    current_state: self.current_state.clone(),
                    previous_state,
                });
            }
        };

        for _ in 0..size {
            self.next_char();
        }

        let token_span =
            self.build_span_with_start(previous_state.position, previous_state.byte_position);

        let mut token_warns = token_warns;
        for w in &mut token_warns {
            if w.span.is_none() {
                w.span = Some(token_span.clone());
            }
        }

        warnings.append(&mut token_warns);

        self.build_parse_result(token, token_span, warnings)
    }
}
