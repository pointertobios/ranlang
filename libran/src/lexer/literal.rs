use std::fmt::Display;

use crate::diagnosis::{CompileError, CompileOk, CompileResult, CompileWarn, LexicalError};

use super::{is_ident_start_char, merge_ok_warns};

use super::stream::Token;

#[derive(Debug)]
pub struct LiteralString {
    value: String,
    raw: bool,
}

impl LiteralString {
    pub fn is_raw(&self) -> bool {
        self.raw
    }

    fn parse(source: &[char]) -> Option<CompileResult<(Token, usize)>> {
        let mut is_raw = false;

        let sharp_count = if let Some('"') = source.first() {
            0
        } else if let Some('r') = source.first() {
            is_raw = true;
            let sharp_count = if let Some('#') = source.get(1) {
                let mut cnt = 0;
                for &c in &source[1..] {
                    if c != '#' {
                        break;
                    }
                    cnt += 1;
                }
                cnt
            } else {
                0
            };
            if let Some('"') = source.get(1 + sharp_count) {
            } else {
                return None;
            }
            sharp_count
        } else {
            return None;
        };

        Self::parse_string(
            source,
            is_raw,
            sharp_count,
            if is_raw { 1 } else { 0 },
            |value, raw| Token::Literal(Literal::Str(LiteralString { value, raw })),
        )
    }

    fn parse_string(
        source: &[char],
        is_raw: bool,
        sharp_count: usize,
        attrchars_len: usize,
        token_constructor: fn(String, bool) -> Token,
    ) -> Option<CompileResult<(Token, usize)>> {
        if is_raw {
            let source_parse = &source[attrchars_len + sharp_count + 1..];

            let mut cursor = 0usize;
            let mut tail_sharp_count = 0;
            let mut eos = None;
            while cursor < source_parse.len() {
                if eos.is_some() {
                    if source_parse[cursor] == '#' {
                        tail_sharp_count += 1;
                    } else {
                        eos = None;
                    }
                    if tail_sharp_count == sharp_count {
                        cursor += 1;
                        break;
                    }
                } else if source_parse[cursor] == '"' {
                    eos = Some(cursor);
                    if sharp_count == 0 {
                        cursor += 1;
                        break;
                    }
                }
                cursor += 1;
            }

            if let Some(eos) = eos {
                let value = String::from_iter(&source_parse[..eos]);
                Some(Ok(CompileOk::new((
                    token_constructor(value, true),
                    attrchars_len + sharp_count + 1 + cursor,
                ))))
            } else {
                Some(Err(CompileError::lexical(LexicalError::Expected(
                    "closing quotes for raw string literal",
                    format!("\"{}", String::from_iter(&['#'].repeat(sharp_count))),
                ))))
            }
        } else {
            let mut source_parse = &source[attrchars_len + 1..];
            let mut consumed_len = attrchars_len + 1;

            let mut buf = String::new();

            while let Some(res) = Literal::parse_char(source_parse, |c| c != '"') {
                let (ch, char_size) = match res {
                    Ok(ok) => ok.0,
                    Err(e) => return Some(Err(e)),
                };
                buf.push(ch);
                source_parse = &source_parse[char_size..];
                consumed_len += char_size;
            }

            if let Some('"') = source_parse.first() {
                consumed_len += 1;

                Some(Ok(CompileOk::new((
                    token_constructor(buf, false),
                    consumed_len,
                ))))
            } else {
                Some(Err(CompileError::lexical(LexicalError::Expected(
                    "\" to close string literal",
                    "".to_string(),
                ))))
            }
        }
    }
}

impl Display for LiteralString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{}\"", self.value.clone())
    }
}

#[derive(Debug)]
pub struct ByteString {
    value: Vec<u8>,
    raw: bool,
}

impl ByteString {
    pub fn is_raw(&self) -> bool {
        self.raw
    }

    fn parse(source: &[char]) -> Option<CompileResult<(Token, usize)>> {
        if !(source.starts_with(&['b']) || source.starts_with(&['r', 'b'])) {
            return None;
        }

        let is_raw = source[..2].contains(&'r');

        let attrchars_len = if is_raw { 2 } else { 1 };
        let sharp_count = {
            let leading_source = if is_raw { &source[2..] } else { &source[1..] };
            if let Some('"') = leading_source.first() {
                0
            } else {
                let mut len = 0usize;
                for &ch in leading_source.iter() {
                    if ch == '"' {
                        break;
                    } else if ch != '#' {
                        return None;
                    }
                    len += 1;
                }
                len
            }
        };

        LiteralString::parse_string(source, is_raw, sharp_count, attrchars_len, |value, raw| {
            Token::Literal(Literal::ByteStr(ByteString {
                value: value.into_bytes(),
                raw,
            }))
        })
    }
}

impl Display for ByteString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "b\"{}\"", String::from_utf8_lossy(&self.value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrySys {
    Binary,
    Octal,
    Decimal,
    Hexadecimal,
}

impl CarrySys {
    fn radix(&self) -> u32 {
        match self {
            CarrySys::Binary => 2,
            CarrySys::Octal => 8,
            CarrySys::Decimal => 10,
            CarrySys::Hexadecimal => 16,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LiteralInteger {
    value: u128,
    /// false -> +, true -> -
    sign: bool,
    carry_system: CarrySys,
}

impl LiteralInteger {
    fn parse(source: &[char]) -> Option<CompileResult<(Token, usize)>> {
        if source.is_empty() {
            return None;
        }

        let mut sign_size = 0usize;

        let (source, sign) = if source[0] == '-' || source[0] == '+' {
            sign_size += 1;
            (&source[1..], source[0] == '-')
        } else {
            (source, false)
        };

        if source.is_empty() {
            return None;
        }

        if !source.starts_with(&['0', 'x'])
            && !source.starts_with(&['0', 'o'])
            && !source.starts_with(&['0', 'b'])
            && !source.first().unwrap().is_ascii_digit()
        {
            return None;
        }

        let mut size = 2usize;

        let (carry_system, mut source_parse) = if source.starts_with(&['0', 'b']) {
            (CarrySys::Binary, &source[2..])
        } else if source.starts_with(&['0', 'o']) {
            (CarrySys::Octal, &source[2..])
        } else if source.starts_with(&['0', 'x']) {
            (CarrySys::Hexadecimal, &source[2..])
        } else {
            size = 0;
            (CarrySys::Decimal, source)
        };

        let mut value = 0u128;
        let mut digits_consumed = 0usize;

        while let Some(&ch) = source_parse.first() {
            let Some(num) = Self::parse_digit(ch, carry_system) else {
                break;
            };
            if let Some(new_value) = value.checked_mul(carry_system.radix() as u128) {
                value = new_value;
            } else {
                return Some(Err(CompileError::lexical(LexicalError::IntegerOverflow(
                    String::from_iter(&source[..size]),
                ))));
            }

            if let Some(new_value) = value.checked_add(num) {
                value = new_value;
            } else {
                return Some(Err(CompileError::lexical(LexicalError::IntegerOverflow(
                    String::from_iter(&source[..size]),
                ))));
            }
            digits_consumed += 1;
            size += 1;
            source_parse = &source_parse[1..];
        }

        if carry_system != CarrySys::Decimal && digits_consumed == 0 {
            return Some(Err(CompileError::lexical(LexicalError::Expected(
                "at least one digit after base prefix",
                String::from_iter(&source[..size]),
            ))));
        }

        if sign && value & (1 << 127) != 0 {
            return Some(Err(CompileError::lexical(LexicalError::IntegerOverflow(
                String::from("-") + &String::from_iter(&source[..size]),
            ))));
        }

        let mut ok = CompileOk::new((
            Token::Literal(Literal::Integer(LiteralInteger {
                value,
                sign,
                carry_system,
            })),
            sign_size + size,
        ));

        // 十进制整数前导零提示（不改变词法接受性）。
        if carry_system == CarrySys::Decimal && digits_consumed > 1 {
            if source.first() == Some(&'0') {
                ok.push_warning(CompileWarn::new(
                    "decimal integer literal has leading zeros; consider removing them",
                ));
            }
        }

        Some(Ok(ok))
    }

    fn parse_digit(source: char, carry_system: CarrySys) -> Option<u128> {
        source.to_digit(carry_system.radix()).map(|x| x as u128)
    }
}

impl Display for LiteralInteger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let val = match self.carry_system {
            CarrySys::Binary => format!("0b{:b}", self.value),
            CarrySys::Octal => format!("0o{:o}", self.value),
            CarrySys::Decimal => format!("{}", self.value),
            CarrySys::Hexadecimal => format!("0x{:x}", self.value),
        };
        let val = if self.sign { format!("-{}", val) } else { val };
        write!(f, "{}", val)
    }
}

#[derive(Debug)]
pub struct LiteralFloat {
    value: f64,
    e_value: Option<isize>,
}

impl LiteralFloat {
    fn parse(
        preint: LiteralInteger,
        preintlen: usize,
        source: &[char],
    ) -> Option<CompileResult<(Token, usize)>> {
        assert_eq!(source.first(), Some(&'.'));

        if preint.carry_system != CarrySys::Decimal {
            return Some(Err(CompileError::lexical(LexicalError::Expected(
                "decimal integer before float point",
                preint.to_string(),
            ))));
        }

        let mut cursor = 1usize; // skip '.'
        let mut frac = String::new();
        while let Some(&c) = source.get(cursor) {
            if c.is_ascii_digit() {
                frac.push(c);
                cursor += 1;
            } else {
                break;
            }
        }

        if frac.is_empty() {
            return Some(Err(CompileError::lexical(LexicalError::Expected(
                "at least one digit after '.' in float literal",
                "".to_string(),
            ))));
        }

        let (e_value, exp_consumed, mut exp_warns) = match Self::parse_exponent(&source[cursor..]) {
            Some(Ok(ok)) => {
                let (e, consumed) = ok.0;
                (Some(e), consumed, ok.1)
            }
            Some(Err(e)) => return Some(Err(e)),
            None => (None, 0usize, vec![]),
        };
        cursor += exp_consumed;

        let mut mantissa_str = preint.value.to_string();
        if preint.sign {
            mantissa_str = format!("-{}", mantissa_str);
        }
        mantissa_str.push('.');
        mantissa_str.push_str(&frac);

        let value = mantissa_str.parse::<f64>().unwrap_or_else(|_| {
            if preint.sign {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }
        });

        let mut ok = CompileOk::new((
            Token::Literal(Literal::Float(LiteralFloat { value, e_value })),
            preintlen + cursor,
        ));
        ok.1.append(&mut exp_warns);
        Some(Ok(ok))
    }

    fn parse_exponent(source: &[char]) -> Option<CompileResult<(isize, usize)>> {
        let &c = source.first()?;
        if c != 'e' && c != 'E' {
            return None;
        }

        let mut cursor = 1usize;
        let mut sign: isize = 1;
        if let Some(&next) = source.get(cursor) {
            if next == '+' || next == '-' {
                sign = if next == '-' { -1 } else { 1 };
                cursor += 1;
            }
        }

        let mut digits = String::new();
        while let Some(&d) = source.get(cursor) {
            if d.is_ascii_digit() {
                digits.push(d);
                cursor += 1;
            } else {
                break;
            }
        }

        if digits.is_empty() {
            return Some(Err(CompileError::lexical(LexicalError::Expected(
                "digits in exponent",
                "".to_string(),
            ))));
        }

        let exp: isize = match digits.parse::<isize>() {
            Ok(v) => v,
            Err(_) => {
                return Some(Err(CompileError::lexical(LexicalError::Expected(
                    "valid exponent value",
                    digits,
                ))));
            }
        };

        let exp = exp * sign;
        let mut ok = CompileOk::new((exp, cursor));

        // 过大指数提示：f64 在极端指数下通常会溢出/下溢。
        if exp.saturating_abs() > 308 {
            ok.push_warning(CompileWarn::new(
                "exponent is very large; the float value may overflow or underflow",
            ));
        }

        Some(Ok(ok))
    }

    fn parse_exponent_only(
        preint: LiteralInteger,
        preintlen: usize,
        source: &[char],
    ) -> Option<CompileResult<(Token, usize)>> {
        if preint.carry_system != CarrySys::Decimal {
            return None;
        }

        let Some(result) = Self::parse_exponent(source) else {
            return None;
        };
        let ((e_value, consumed), exp_warns) = match result {
            Ok(ok) => (ok.0, ok.1),
            Err(e) => return Some(Err(e)),
        };

        let mut mantissa_str = preint.value.to_string();
        if preint.sign {
            mantissa_str = format!("-{}", mantissa_str);
        }
        let value = mantissa_str.parse::<f64>().unwrap_or_else(|_| {
            if preint.sign {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }
        });

        let mut ok = CompileOk::new((
            Token::Literal(Literal::Float(LiteralFloat {
                value,
                e_value: Some(e_value),
            })),
            preintlen + consumed,
        ));
        ok.1.extend(exp_warns);
        Some(Ok(ok))
    }
}

impl Display for LiteralFloat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(e_value) = self.e_value {
            write!(f, "{}e{}", self.value, e_value)
        } else {
            write!(f, "{}", self.value)
        }
    }
}

#[derive(Debug)]
pub enum Literal {
    Str(LiteralString),
    ByteStr(ByteString),
    Char(char),
    Integer(LiteralInteger),
    Float(LiteralFloat),
}

impl Literal {
    pub(super) fn parse(source: &[char]) -> Option<CompileResult<(Token, usize)>> {
        if let Some(result) = LiteralString::parse(source) {
            return Some(result);
        }

        if let Some(result) = ByteString::parse(source) {
            return Some(result);
        }

        if let Some(result) = Self::parse_char_literal(source) {
            return Some(result);
        }

        if let Some(result) = LiteralInteger::parse(source) {
            match result {
                Ok(ok_int) => {
                    let ((tok, size), int_warns) = (ok_int.0, ok_int.1);
                    let Token::Literal(Literal::Integer(litint)) = tok else {
                        unreachable!();
                    };

                    if litint.carry_system == CarrySys::Decimal {
                        if source.get(size) == Some(&'.') && source.get(size + 1) != Some(&'.') {
                            let next = source.get(size + 1).copied();

                            // 1) '.' 后面接数字：常规小数
                            if next.is_some_and(|c| c.is_ascii_digit()) {
                                if let Some(r) = LiteralFloat::parse(litint, size, &source[size..])
                                {
                                    return Some(r.map(|ok| merge_ok_warns(ok, int_warns)));
                                }
                            }

                            // 2) '.' 后面接标识符起始：应拆成 整数 '.' 标识符
                            if next.is_some_and(is_ident_start_char) {
                                return Some(Ok(CompileOk(
                                    (Token::Literal(Literal::Integer(litint)), size),
                                    int_warns,
                                )));
                            }

                            // 3) '.' 后面没有合法数字且没有歧义：把 `1.` 当作 `1.0`
                            let mut mantissa_str = litint.value.to_string();
                            if litint.sign {
                                mantissa_str = format!("-{}", mantissa_str);
                            }
                            let value = mantissa_str.parse::<f64>().unwrap_or_else(|_| {
                                if litint.sign {
                                    f64::NEG_INFINITY
                                } else {
                                    f64::INFINITY
                                }
                            });
                            return Some(Ok(CompileOk(
                                (
                                    Token::Literal(Literal::Float(LiteralFloat {
                                        value,
                                        e_value: None,
                                    })),
                                    size + 1,
                                ),
                                int_warns,
                            )));
                        }

                        if source.get(size).is_some_and(|c| *c == 'e' || *c == 'E') {
                            if let Some(r) =
                                LiteralFloat::parse_exponent_only(litint, size, &source[size..])
                            {
                                return Some(r.map(|ok| merge_ok_warns(ok, int_warns)));
                            }
                        }
                    }

                    return Some(Ok(CompileOk(
                        (Token::Literal(Literal::Integer(litint)), size),
                        int_warns,
                    )));
                }
                Err(e) => return Some(Err(e)),
            }
        }

        None
    }

    fn parse_char_literal(source: &[char]) -> Option<CompileResult<(Token, usize)>> {
        if let Some('\'') = source.first() {
        } else {
            return None;
        }

        let mut size = 1usize;
        match Self::parse_char(&source[1..], |c| c != '\'') {
            Some(Ok(ok)) => {
                let (c, char_size) = ok.0;
                size += char_size;
                if let Some('\'') = source.get(size) {
                    size += 1;
                    Some(Ok(CompileOk::new((Token::Literal(Literal::Char(c)), size))))
                } else {
                    Some(Err(CompileError::lexical(LexicalError::Expected(
                        "\'",
                        "character literal need only one code point.".to_string(),
                    ))))
                }
            }
            Some(Err(e)) => Some(Err(e)),
            None => Some(Err(CompileError::lexical(LexicalError::Expected(
                "A character",
                "".to_string(),
            )))),
        }
    }

    /// `filter` 过滤源字符串中的字符
    fn parse_char(
        source: &[char],
        filter: impl FnOnce(char) -> bool,
    ) -> Option<CompileResult<(char, usize)>> {
        let c = if let Some(&c) = source.first() {
            c
        } else {
            return None;
        };

        if !filter(c) {
            return None;
        }

        if c != '\\' {
            return Some(Ok(CompileOk::new((c, 1))));
        }

        let mut size = 2usize;

        let res = match source.get(1) {
            Some(&'n') => '\n',
            Some(&'r') => '\r',
            Some(&'t') => '\t',
            Some(&'0') => '\0',
            Some(&'\'') => '\'',
            Some(&'"') => '"',
            Some(&'\\') => '\\',
            Some(&'o') => {
                if source.len() < 5 {
                    return Some(Err(CompileError::lexical(LexicalError::Expected(
                        "three octal digits after \\o",
                        "".to_string(),
                    ))));
                }
                if let &[c1, c2, c3] = &source[2..5] {
                    let oct_str = format!("{}{}{}", c1, c2, c3);
                    match u8::from_str_radix(&oct_str, 8) {
                        Ok(byte) => {
                            size = 5;
                            byte as char
                        }
                        Err(_) => {
                            return Some(Err(CompileError::lexical(
                                LexicalError::InvalidCharacter(c1),
                            )));
                        }
                    }
                } else {
                    return Some(Err(CompileError::lexical(LexicalError::Expected(
                        "three octal digits after \\o",
                        "".to_string(),
                    ))));
                }
            }
            Some(&'x') => {
                if source.len() < 4 {
                    return Some(Err(CompileError::lexical(LexicalError::Expected(
                        "two hexadecimal digits after \\x",
                        "".to_string(),
                    ))));
                }
                if let &[c1, c2] = &source[2..4] {
                    let hex_str = format!("{}{}", c1, c2);
                    match u8::from_str_radix(&hex_str, 16) {
                        Ok(byte) => {
                            size = 4;
                            byte as char
                        }
                        Err(_) => {
                            return Some(Err(CompileError::lexical(
                                LexicalError::InvalidCharacter(c1),
                            )));
                        }
                    }
                } else {
                    return Some(Err(CompileError::lexical(LexicalError::Expected(
                        "two hexadecimal digits after \\x",
                        "".to_string(),
                    ))));
                }
            }
            Some(&'u') => {
                if let Some('{') = source.get(2) {
                } else {
                    return Some(Err(CompileError::lexical(LexicalError::Expected(
                        "'{' after \\u",
                        "".to_string(),
                    ))));
                }
                let mut end_brace_index = None;
                for (i, &c) in source.iter().skip(3).enumerate() {
                    if i == 6 {
                        break;
                    }
                    if c == '}' {
                        end_brace_index = Some(i + 3);
                        break;
                    }
                }
                let end_brace_index = if let Some(i) = end_brace_index {
                    i
                } else {
                    return Some(Err(CompileError::lexical(LexicalError::Expected(
                        "'}' to close unicode escape in next 6 characters",
                        "".to_string(),
                    ))));
                };
                let unicode_str: String = source[3..end_brace_index].iter().collect();
                match u32::from_str_radix(&unicode_str, 16) {
                    Ok(codepoint) => match std::char::from_u32(codepoint) {
                        Some(ch) => {
                            size = end_brace_index + 1;
                            ch
                        }
                        None => {
                            return Some(Err(CompileError::lexical(
                                LexicalError::InvalidUtf8CodePoint(format!("{:x}", codepoint)),
                            )));
                        }
                    },
                    Err(_) => {
                        return Some(Err(CompileError::lexical(
                            LexicalError::InvalidUtf8CodePoint(unicode_str),
                        )));
                    }
                }
            }
            Some(&other) => {
                return Some(Err(CompileError::lexical(LexicalError::InvalidCharacter(
                    other,
                ))));
            }
            None => {
                return Some(Err(CompileError::lexical(LexicalError::Expected(
                    "a character after backslash",
                    "".to_string(),
                ))));
            }
        };

        Some(Ok(CompileOk::new((res, size))))
    }
}

impl Display for Literal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Literal::Str(s) => s.to_string(),
                Literal::ByteStr(b) => b.to_string(),
                Literal::Char(c) => c.to_string(),
                Literal::Integer(i) => i.to_string(),
                Literal::Float(f) => f.to_string(),
            }
        )
    }
}
