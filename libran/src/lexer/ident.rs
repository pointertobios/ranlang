use std::fmt::Display;

use crate::diagnosis::{CompileError, CompileOk, CompileResult, CompileWarn, LexicalError};

use super::stream::Token;

#[derive(Debug)]
pub struct Ident {
    pub(super) name: String,
}

impl Ident {
    pub(super) fn parse(source: &[char]) -> Option<CompileResult<(Token, usize)>> {
        if source.is_empty() {
            return None;
        }

        let mut cursor = 0usize;
        let mut buf = String::new();

        // '@' 在注释外是非法字符；这里不把它当成标识符的一部分。
        if source[cursor] == '@' {
            return None;
        }

        if source.get(cursor..cursor + 2) == Some(&['r', '#']) {
            buf.push('r');
            buf.push('#');
            cursor += 2;
            if cursor >= source.len() {
                return Some(Err(CompileError::lexical(LexicalError::Expected(
                    "identifier after 'r#'",
                    "".to_string(),
                ))));
            }
        }

        let first = *source.get(cursor)?;
        if !Self::is_ident_start(first) {
            return None;
        }

        buf.push(first);
        cursor += 1;

        while let Some(&c) = source.get(cursor) {
            if Self::is_ident_continue(c) {
                buf.push(c);
                cursor += 1;
            } else {
                break;
            }
        }

        let mut ok = CompileOk::new((Token::Ident(Ident { name: buf.clone() }), cursor));

        if Self::is_mixed_script(&buf) {
            ok.push_warning(CompileWarn::new(
                "mixed-script identifier (may be visually confusing)",
            ));
        }
        if Self::has_confusable_chars(&buf) {
            ok.push_warning(CompileWarn::new(
                "identifier contains confusable Unicode characters",
            ));
        }

        Some(Ok(ok))
    }

    fn is_ident_start(c: char) -> bool {
        c == '_' || unicode_ident::is_xid_start(c)
    }

    fn is_ident_continue(c: char) -> bool {
        c == '_' || unicode_ident::is_xid_continue(c)
    }

    fn is_mixed_script(s: &str) -> bool {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Script {
            Latin,
            Greek,
            Cyrillic,
            Han,
            Hiragana,
            Katakana,
            Hangul,
            Other,
        }

        fn script_of(c: char) -> Option<Script> {
            // 忽略数字/下划线等“Common”字符
            if c == '_' || c.is_ascii_digit() {
                return None;
            }

            let u = c as u32;
            let s = if (0x0041..=0x007A).contains(&u)
                || (0x00C0..=0x024F).contains(&u)
                || (0x1E00..=0x1EFF).contains(&u)
            {
                Script::Latin
            } else if (0x0370..=0x03FF).contains(&u) || (0x1F00..=0x1FFF).contains(&u) {
                Script::Greek
            } else if (0x0400..=0x052F).contains(&u)
                || (0x2DE0..=0x2DFF).contains(&u)
                || (0xA640..=0xA69F).contains(&u)
            {
                Script::Cyrillic
            } else if (0x3400..=0x4DBF).contains(&u) || (0x4E00..=0x9FFF).contains(&u) {
                Script::Han
            } else if (0x3040..=0x309F).contains(&u) {
                Script::Hiragana
            } else if (0x30A0..=0x30FF).contains(&u) || (0x31F0..=0x31FF).contains(&u) {
                Script::Katakana
            } else if (0xAC00..=0xD7AF).contains(&u) || (0x1100..=0x11FF).contains(&u) {
                Script::Hangul
            } else {
                Script::Other
            };
            Some(s)
        }

        let mut seen: Vec<Script> = vec![];
        for ch in s.chars() {
            let Some(sc) = script_of(ch) else {
                continue;
            };
            if !seen.contains(&sc) {
                seen.push(sc);
                if seen.len() > 1 {
                    return true;
                }
            }
        }
        false
    }

    fn has_confusable_chars(s: &str) -> bool {
        // 启发式：覆盖一小组常见“看起来像 ASCII”的希腊/西里尔字符。
        fn is_confusable(c: char) -> bool {
            matches!(
                c,
                // Cyrillic
                'А' | 'В' | 'Е' | 'К' | 'М' | 'Н' | 'О' | 'Р' | 'С' | 'Т' | 'Х'
                    | 'а' | 'е' | 'о' | 'р' | 'с' | 'х' | 'у' | 'і' | 'ј'
                    // Greek
                    | 'Α' | 'Β' | 'Ε' | 'Ζ' | 'Η' | 'Ι' | 'Κ' | 'Μ' | 'Ν' | 'Ο'
                    | 'Ρ' | 'Τ' | 'Υ' | 'Χ'
                    | 'α' | 'ι' | 'ν' | 'ο' | 'ρ' | 'χ'
            )
        }

        s.chars().any(is_confusable)
    }
}

impl Display for Ident {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}
