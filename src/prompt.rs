//! Deterministic prompt front end. This is an opt-in language layer, not a
//! general-purpose AI model. The Alpha compiler remains the source of truth.
use crate::Diagnostic;

pub const MAX_PROMPT_BYTES: usize = 16_384;
pub const MAX_CLAUSES: usize = 128;
pub const MAX_TOKENS: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// Original text, including literal case and punctuation.
    pub text: String,
    pub quoted: bool,
}
impl Token {
    /// Only intended for matching grammar. Never rewrite user-visible literals.
    pub fn key(&self) -> String {
        if self.quoted {
            return self.text.clone();
        }
        self.text
            .trim_matches(|c: char| matches!(c, ',' | '.' | ':' | '!' | '?' | '(' | ')'))
            .to_ascii_lowercase()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clause {
    pub line: usize,
    pub tokens: Vec<Token>,
}
impl Clause {
    pub fn keys(&self) -> Vec<String> {
        self.tokens.iter().map(Token::key).collect()
    }
}

/// Bounded lexical analysis: newline/semicolon are separators only outside
/// quotation marks; Unicode literal text is preserved. English keyword
/// normalization is opt-in at the parser, not applied to literal text.
pub fn lex(input: &str) -> Result<Vec<Clause>, Diagnostic> {
    if input.len() > MAX_PROMPT_BYTES {
        return Err(Diagnostic::new(1, "Prompt exceeds 16 KiB"));
    }
    let mut out = Vec::new();
    let mut tokens = Vec::new();
    let mut word = String::new();
    let mut line = 1;
    let mut clause_line = 1;
    let mut token_count = 0;
    let mut quote = None;
    let mut escaped = false;

    fn push_word(tokens: &mut Vec<Token>, word: &mut String, quoted: bool) {
        if quoted || !word.is_empty() {
            tokens.push(Token {
                text: std::mem::take(word),
                quoted,
            });
        }
    }
    for c in input.chars() {
        if let Some(end) = quote {
            if escaped {
                if !matches!(c, '\\' | '"' | '\'' | '”' | '’') {
                    word.push('\\');
                }
                word.push(c);
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == end {
                push_word(&mut tokens, &mut word, true);
                quote = None;
            } else if c == '\n' || c == '\r' {
                return Err(Diagnostic::new(
                    line,
                    "Close the quoted text before the next line",
                ));
            } else {
                word.push(c);
            }
            continue;
        }
        match c {
            '\n' | ';' => {
                push_word(&mut tokens, &mut word, false);
                if !tokens.is_empty() {
                    token_count += tokens.len();
                    out.push(Clause {
                        line: clause_line,
                        tokens: std::mem::take(&mut tokens),
                    });
                }
                if c == '\n' {
                    line += 1;
                }
                clause_line = line;
            }
            c if c.is_whitespace() => push_word(&mut tokens, &mut word, false),
            '"' | '“' | '\'' | '‘' if word.is_empty() => {
                quote = Some(match c {
                    '“' => '”',
                    '‘' => '’',
                    other => other,
                });
            }
            c if c.is_control() => {
                return Err(Diagnostic::new(line, "Unexpected control character"))
            }
            _ => word.push(c),
        }
        if out.len() > MAX_CLAUSES || token_count + tokens.len() > MAX_TOKENS {
            return Err(Diagnostic::new(
                line,
                "Prompt exceeds the clause or token limit",
            ));
        }
    }
    if quote.is_some() {
        return Err(Diagnostic::new(line, "Unclosed quoted text"));
    }
    push_word(&mut tokens, &mut word, false);
    if !tokens.is_empty() {
        token_count += tokens.len();
        out.push(Clause {
            line: clause_line,
            tokens,
        });
    }
    if out.len() > MAX_CLAUSES || token_count > MAX_TOKENS {
        return Err(Diagnostic::new(
            line,
            "Prompt exceeds the clause or token limit",
        ));
    }
    if out.is_empty() {
        return Err(Diagnostic::new(1, "Describe what you want to build"));
    }
    Ok(out)
}

/// Only known introductory variants and common contextual typos; not a
/// spelling model. Literal content is never rewritten.
pub fn command_key(token: &Token) -> String {
    if token.quoted {
        return token.text.clone();
    }
    match token.key().as_str() {
        "than" | "thne" => "then".into(),
        "creat" | "craete" | "build" | "make" => "create".into(),
        "heding" | "headding" | "title" => "heading".into(),
        "subheading" | "sub-heading" | "subheding" => "subheading".into(),
        "spcae" | "spacing" => "space".into(),
        other => other.into(),
    }
}

/// CSS absolute units at 96 CSS pixels per inch, rounded to the closest pixel.
/// Reject rather than clamp out-of-range, negative, NaN, or unknown inputs.
/// This is CSS layout distance, not a physical-device measurement.
pub fn length_px(number: &str, unit: &str) -> Result<u32, Diagnostic> {
    let n: f64 = number
        .parse()
        .map_err(|_| Diagnostic::new(1, "Expected a nonnegative spacing number"))?;
    let scale = match unit.to_ascii_lowercase().as_str() {
        "" | "px" | "pixel" | "pixels" => 1.0,
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => 96.0 / 2.54,
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => 96.0 / 25.4,
        "in" | "inch" | "inches" => 96.0,
        "pt" | "point" | "points" => 96.0 / 72.0,
        _ => {
            return Err(Diagnostic::new(
                1,
                "Supported spacing units: px, cm, mm, in, pt",
            ))
        }
    };
    let value = n * scale;
    if !(0.0..=1024.0).contains(&value) {
        return Err(Diagnostic::new(
            1,
            "Spacing must be between 0 and 1024 CSS pixels",
        ));
    }
    Ok(value.round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_user_example_keeps_five_lines_and_literal_text() {
        let p = lex(
            "create A  page\nheading\nalpha works\nthan space 4 cm\nthan alpha is good sub heading",
        )
        .unwrap();
        assert_eq!(p.len(), 5);
        assert_eq!(p[2].tokens[0].text, "alpha");
        assert_eq!(command_key(&p[3].tokens[0]), "then");
        assert_eq!(length_px("4", "cm").unwrap(), 151);
        assert_eq!(p[4].line, 5);
    }
    #[test]
    fn preserve_quotes_and_literals() {
        let p = lex("Create a page; heading \"Hello; world!\"\nsubheading “India भारत”").unwrap();
        assert_eq!(p.len(), 3);
        assert_eq!(p[1].tokens[1].text, "Hello; world!");
        assert!(p[1].tokens[1].quoted);
        assert_eq!(p[2].tokens[1].text, "India भारत");
        assert_eq!(
            lex("heading Don't stop").unwrap()[0].tokens[1].text,
            "Don't"
        );
    }
    #[test]
    fn known_command_variants_are_contextual() {
        for synonym in ["create", "BUILD", "make", "craete", "creat"] {
            let t = lex(synonym).unwrap().remove(0).tokens.remove(0);
            assert_eq!(command_key(&t), "create");
            assert_eq!(t.text, synonym);
        }
        assert_eq!(
            command_key(&lex("\"build\"").unwrap()[0].tokens[0]),
            "build"
        );
    }
    #[test]
    fn spacing_units_and_rejections() {
        for (n, u, p) in [
            ("4", "cm", 151),
            ("40", "mm", 151),
            ("1", "in", 96),
            ("12", "pt", 16),
            ("4", "px", 4),
            ("0", "", 0),
        ] {
            assert_eq!(length_px(n, u).unwrap(), p);
        }
        for (n, u) in [
            ("-1", "px"),
            ("NaN", "px"),
            ("1e309", "px"),
            ("100000", "cm"),
            ("1", "vh"),
        ] {
            assert!(length_px(n, u).is_err());
        }
    }
    #[test]
    fn limits_and_diagnostics() {
        assert!(lex("").is_err());
        assert!(lex("Heading \"unterminated").is_err());
        assert!(lex(&"x".repeat(MAX_PROMPT_BYTES + 1)).is_err());
        assert!(lex(&"x\n".repeat(MAX_CLAUSES + 1)).is_err());
        assert!(lex(&"a ".repeat(MAX_TOKENS + 1)).is_err());
    }
}

/// Typed, bounded intent planning.
pub mod intent;

/// Exact module selection and safe reusable-source assembly.
pub mod selection;

/// Checked Core-source emission and hostless app compilation.
pub mod emit;

/// Typed interactive components and event linking.
pub mod interactive;
/// Typed page property contracts and their accepted value domains.
pub mod properties;
/// Context-bound editing and explicit ambiguity resolution.
pub mod revision;
/// User-approved project terms; no inferred or cross-session behavior data.
pub mod terminology;
/// Independent typed output checks.
pub mod verification;

/// Typed cards, tables and bounded arithmetic.
pub mod blocks;
mod calculator_roles;
mod content_roles;
mod generic_records;
mod interaction_roles;
pub mod math;
mod prose;
mod quantity_relations;
mod record_intent;
mod record_roles;
mod records;
mod text_records;

/// Composite local navigation, search, timer and form components.
pub mod components;
