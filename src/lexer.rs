use crate::{
    semantics::{lookup_word, Keyword},
    Diagnostic,
};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Keyword(Keyword),
    Atom(String),
    Literal(String),
}
impl Token {
    pub fn keyword(&self) -> Option<Keyword> {
        if let Self::Keyword(k) = self {
            Some(*k)
        } else {
            None
        }
    }
    pub fn spelling(&self) -> &str {
        match self {
            Self::Keyword(k) => k.spelling(),
            Self::Atom(s) | Self::Literal(s) => s,
        }
    }
}
pub fn lex(line: &str, number: usize) -> Result<Vec<Token>, Diagnostic> {
    let mut chars = line.chars().peekable();
    let mut out = Vec::new();
    let err = |s: &str| Diagnostic::new(number, s);
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        if c == '#' {
            break;
        }
        if c == '"' {
            let mut result = String::new();
            let mut closed = false;
            while let Some(c) = chars.next() {
                if c == '"' {
                    closed = true;
                    break;
                }
                if c == '\\' {
                    let escaped = chars.next().ok_or_else(|| err("unterminated escape"))?;
                    result.push(match escaped {
                        '"' => '"',
                        '\\' => '\\',
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        _ => return Err(err("unsupported escape; use \", \\\\, \\n, \\r or \\t")),
                    });
                } else {
                    result.push(c);
                }
            }
            if !closed {
                return Err(err("unterminated quoted text"));
            }
            if chars
                .peek()
                .is_some_and(|c| !c.is_whitespace() && *c != '#')
            {
                return Err(err("expected whitespace after literal"));
            }
            out.push(Token::Literal(result));
        } else {
            let mut atom = String::from(c);
            while chars
                .peek()
                .is_some_and(|c| !c.is_whitespace() && *c != '#')
            {
                atom.push(chars.next().unwrap());
            }
            if !atom
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return Err(Diagnostic::new(
                    number,
                    format!("invalid token {atom}; quote literal text"),
                ));
            }
            if let Some(k) = lookup_word(&atom) {
                out.push(Token::Keyword(k));
            } else {
                out.push(Token::Atom(atom.to_ascii_uppercase()));
            }
        }
    }
    Ok(out)
}
