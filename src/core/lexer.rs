//! Core lexing uses the same binary-keyed keyword dictionary as the web grammar.
use crate::{
    semantics::{lookup_word, Keyword},
    Diagnostic,
};
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Word(Keyword),
    Ident(String),
    Integer(i64),
    MinMagnitude,
    Decimal(f64),
    Literal(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Not,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    LBrace,
    RBrace,
    Colon,
    Dot,
    Coalesce,
}
impl Token {
    pub fn key(&self) -> Option<Keyword> {
        if let Self::Word(k) = self {
            Some(*k)
        } else {
            None
        }
    }
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Ident(s) => Some(s),
            // Domain-specific web words are contextual identifiers in the core, not reserved commands.
            Self::Word(k) if !k.category().starts_with("core ") && *k != Keyword::Text => {
                Some(k.spelling())
            }
            _ => None,
        }
    }
    pub fn describe(&self) -> String {
        match self {
            Self::Word(k) => k.spelling().to_owned(),
            Self::Ident(s) => s.clone(),
            t => format!("{t:?}"),
        }
    }
}
#[derive(Debug, Clone)]
pub struct Line {
    pub number: usize,
    pub indent: usize,
    pub tokens: Vec<Token>,
}
pub fn lex(source: &str) -> Result<Vec<Line>, Diagnostic> {
    if source.len() > 1_048_576 {
        return Err(Diagnostic::new(1, "source exceeds 1 MiB compiler limit"));
    }
    let mut result = Vec::new();
    let mut pending: Option<Line> = None;
    let mut delimiters = Vec::new();
    for (i, raw) in source.lines().enumerate() {
        let number = i + 1;
        if raw.trim().is_empty() || raw.trim_start().starts_with('#') {
            continue;
        }
        let prefix = raw
            .chars()
            .take_while(|c| c.is_whitespace())
            .collect::<String>();
        if prefix.bytes().any(|b| b != b' ') {
            return Err(Diagnostic::new(number, "use spaces for indentation"));
        }
        let mut chars = raw[prefix.len()..].chars().peekable();
        let mut tokens = Vec::new();
        let previous = pending.as_ref().map_or(0, |l| l.tokens.len());
        let err = |msg: &str| Diagnostic::new(number, msg);
        while let Some(c) = chars.next() {
            if c.is_whitespace() {
                continue;
            }
            if c == '#' {
                break;
            }
            if previous + tokens.len() >= 4096 {
                return Err(err("too many tokens on one line"));
            }
            let t =
                match c {
                    '"' => {
                        let mut text = String::new();
                        let mut closed = false;
                        while let Some(c) = chars.next() {
                            if c == '"' {
                                closed = true;
                                break;
                            }
                            if c == '\\' {
                                text.push(
                                    match chars.next().ok_or_else(|| err("unterminated escape"))? {
                                        '"' => '"',
                                        '\\' => '\\',
                                        'n' => '\n',
                                        'r' => '\r',
                                        't' => '\t',
                                        _ => return Err(err("unsupported string escape")),
                                    },
                                );
                            } else {
                                text.push(c);
                            }
                        }
                        if !closed {
                            return Err(err("unterminated quoted text"));
                        }
                        Token::Literal(text)
                    }
                    '0'..='9' => {
                        let mut number_text = String::from(c);
                        let mut dot = false;
                        while let Some(&next) = chars.peek() {
                            if next.is_ascii_digit() {
                                number_text.push(chars.next().unwrap());
                            } else if next == '.' && !dot {
                                dot = true;
                                number_text.push(chars.next().unwrap());
                            } else {
                                break;
                            }
                        }
                        if chars
                            .peek()
                            .is_some_and(|c| c.is_ascii_alphabetic() || *c == '_' || *c == '.')
                        {
                            return Err(err("invalid numeric literal"));
                        }
                        if dot {
                            if number_text.ends_with('.') {
                                return Err(err("decimal literal requires fractional digits"));
                            }
                            let value = number_text
                                .parse::<f64>()
                                .map_err(|_| err("invalid decimal literal"))?;
                            if !value.is_finite() {
                                return Err(err("decimal literal is not finite"));
                            }
                            Token::Decimal(value)
                        } else {
                            if number_text == "9223372036854775808" {
                                Token::MinMagnitude
                            } else {
                                Token::Integer(number_text.parse::<i64>().map_err(|_| {
                                    err("integer literal exceeds signed 64-bit range")
                                })?)
                            }
                        }
                    }
                    'a'..='z' | 'A'..='Z' | '_' => {
                        let mut word = String::from(c);
                        while chars
                            .peek()
                            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
                        {
                            word.push(chars.next().unwrap());
                        }
                        if let Some(k) = lookup_word(&word) {
                            Token::Word(k)
                        } else {
                            Token::Ident(word.to_ascii_uppercase())
                        }
                    }
                    '+' => Token::Plus,
                    '-' => Token::Minus,
                    '*' => Token::Star,
                    '/' => Token::Slash,
                    '%' => Token::Percent,
                    '(' => Token::LParen,
                    ')' => Token::RParen,
                    '[' => Token::LBracket,
                    ']' => Token::RBracket,
                    ',' => Token::Comma,
                    '{' => Token::LBrace,
                    '}' => Token::RBrace,
                    ':' => Token::Colon,
                    '.' => Token::Dot,
                    '?' if chars.peek() == Some(&'?') => {
                        chars.next();
                        Token::Coalesce
                    }

                    '=' => {
                        if chars.peek() == Some(&'=') {
                            chars.next();
                            Token::Eq
                        } else {
                            Token::Assign
                        }
                    }
                    '!' => {
                        if chars.peek() == Some(&'=') {
                            chars.next();
                            Token::Ne
                        } else {
                            Token::Not
                        }
                    }
                    '<' => {
                        if chars.peek() == Some(&'=') {
                            chars.next();
                            Token::Le
                        } else {
                            Token::Lt
                        }
                    }
                    '>' => {
                        if chars.peek() == Some(&'=') {
                            chars.next();
                            Token::Ge
                        } else {
                            Token::Gt
                        }
                    }
                    '&' if chars.peek() == Some(&'&') => {
                        chars.next();
                        Token::And
                    }
                    '|' if chars.peek() == Some(&'|') => {
                        chars.next();
                        Token::Or
                    }
                    _ => {
                        return Err(Diagnostic::new(
                            number,
                            format!("unexpected character {c:?}; quote literal text"),
                        ))
                    }
                };
            match t {
                Token::LParen => delimiters.push(Token::RParen),
                Token::LBracket => delimiters.push(Token::RBracket),
                Token::LBrace => delimiters.push(Token::RBrace),
                Token::RParen | Token::RBracket | Token::RBrace
                    if delimiters.pop().as_ref() != Some(&t) =>
                {
                    return Err(err("unexpected or mismatched closing delimiter"));
                }
                _ => {}
            }
            tokens.push(t);
        }
        if let Some(line) = pending.as_mut() {
            line.tokens.extend(tokens);
        } else if !tokens.is_empty() {
            pending = Some(Line {
                number,
                indent: prefix.len(),
                tokens,
            });
        }
        if delimiters.is_empty() {
            if let Some(line) = pending.take() {
                result.push(line)
            }
        }
    }
    if let Some(line) = pending {
        return Err(Diagnostic::new(line.number, "expected closing delimiter"));
    }
    Ok(result)
}
