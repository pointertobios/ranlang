fn utf8char_size(c: char) -> usize {
    let code = c as u32;
    if code <= 0x7F {
        1
    } else if code <= 0x7FF {
        2
    } else if code <= 0xFFFF {
        3
    } else {
        4
    }
}

pub trait Utf8Size {
    fn utf8_size(&self) -> usize;
}

impl Utf8Size for char {
    fn utf8_size(&self) -> usize {
        utf8char_size(*self)
    }
}

pub enum LineEnd {
    CR,
    LF,
    CRLF,
}

pub fn replace_with_lf(s: String) -> (String, bool) {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();

    let mut saw_lf = false;
    let mut saw_cr = false;
    let mut saw_crlf = false;

    while let Some(c) = chars.next() {
        if c == '\r' {
            if let Some(&'\n') = chars.peek() {
                chars.next(); // consume '\n'
                saw_crlf = true;
            } else {
                saw_cr = true;
            }
            result.push('\n');
        } else if c == '\n' {
            saw_lf = true;
            result.push('\n');
        } else {
            result.push(c);
        }
    }

    let kinds = (saw_lf as u8) + (saw_cr as u8) + (saw_crlf as u8);
    let is_not_mixed = kinds <= 1;

    (result, is_not_mixed)
}
