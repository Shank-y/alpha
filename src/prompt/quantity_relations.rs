//! Bounded relational arithmetic over fully consumed English clauses.
//! Each relation produces an ordinary exact expression for the existing
//! compiler and verifier, rather than inserting a precomputed answer.
use super::{
    math::{quantity_atom, Expr, Op, S},
    Clause, Token,
};
use crate::Diagnostic;
use std::collections::BTreeSet;

#[derive(Clone)]
struct Cursor<'a> {
    words: &'a [String],
    at: usize,
}
impl Cursor<'_> {
    fn peek(&self) -> &str {
        self.words.get(self.at).map(String::as_str).unwrap_or("")
    }
    fn eat(&mut self, phrase: &[&str]) -> bool {
        let end = self.at + phrase.len();
        if self
            .words
            .get(self.at..end)
            .is_some_and(|w| w.iter().zip(phrase).all(|(a, b)| a == b))
        {
            self.at = end;
            true
        } else {
            false
        }
    }
    fn any(&mut self, choices: &[&[&str]]) -> bool {
        choices.iter().any(|p| self.eat(p))
    }
    fn one(&mut self, choices: &[&str]) -> bool {
        let ok = choices.contains(&self.peek());
        if ok {
            self.at += 1;
        }
        ok
    }
    fn amount(&mut self) -> Option<i128> {
        // Longest bounded number atom, without swallowing a conjunction.
        for len in (1..=5).rev() {
            if let Some(value) = self
                .words
                .get(self.at..self.at + len)
                .and_then(quantity_atom)
            {
                self.at += len;
                return Some(value);
            }
        }
        None
    }
    fn count(&mut self) -> Option<i128> {
        let n = self.amount()?;
        (n > 0 && n % S == 0).then_some(n)
    }
    fn boundary(&mut self) {
        self.one(&[".", ","]);
    }
    fn done(&mut self) -> bool {
        self.one(&[".", "?", "!"]);
        self.at == self.words.len()
    }
    fn units(&mut self) -> Option<&'static str> {
        let u = match self.peek() {
            "rupee" | "rupees" | "inr" => "rupees",
            "dollar" | "dollars" | "usd" => "dollars",
            "pound" | "pounds" | "gbp" => "pounds",
            "litre" | "litres" | "liter" | "liters" => "litres",
            "kilogram" | "kilograms" | "kg" => "kilograms",
            "piece" | "pieces" | "item" | "items" => "items",
            _ => return None,
        };
        self.at += 1;
        Some(u)
    }
    fn period(&mut self) -> Option<&'static str> {
        let u = match self.peek() {
            "day" | "days" => "day",
            "week" | "weeks" => "week",
            "month" | "months" => "month",
            "hour" | "hours" => "hour",
            "year" | "years" => "year",
            _ => return None,
        };
        self.at += 1;
        Some(u)
    }
    fn request(&mut self) -> bool {
        self.one(&["please"]);
        self.one(&["show", "find", "calculate", "display", "compute"])
            || self.any(&[
                &["tell", "me"],
                &["give", "me"],
                &["what", "is"],
                &["work", "out"],
            ])
    }
    fn request_total(&mut self) -> bool {
        if self.eat(&["how", "much", "in", "total"]) {
            return true;
        }
        if !self.request() {
            return false;
        }
        self.one(&["the", "a"]);
        if self.one(&["combined", "overall"]) {
            self.one(&["total", "sum", "expense", "cost", "amount"])
        } else {
            self.one(&["total", "sum"])
        }
    }
    fn request_share(&mut self) -> bool {
        if self.eat(&["what", "does", "each", "owe"]) {
            return true;
        }
        if self.eat(&["how", "much"]) {
            return self.any(&[&["per", "person"], &["does", "each", "owe"]]);
        }
        if !self.request() {
            return false;
        }
        if self.eat(&["what", "each", "owes"]) {
            return true;
        }
        self.one(&["the", "a"]);
        self.one(&["amount", "cost", "share"])
            && self.any(&[&["per", "person"], &["for", "each", "person"]])
    }
    fn request_percentage(&mut self) -> bool {
        if self.eat(&["what", "percentage", "is", "that"]) {
            return true;
        }
        if self.eat(&["convert"]) {
            self.one(&["it", "that"]);
            if !self.one(&["to", "into", "as"]) {
                return false;
            }
        } else if self.eat(&["show", "it", "as"]) {
            // Explicit conversion relation.
        } else if !self.request() {
            return false;
        }
        self.one(&["a", "the"]);
        self.one(&["percentage", "percent"])
    }
    fn cost_name(&mut self) -> Option<(String, Option<String>)> {
        self.one(&["my", "the", "our"]);
        // Cadence is a modifier on the fact, not a separate operand.
        let cadence = self.peek().to_owned();
        let cadence = self
            .one(&["monthly", "weekly", "daily", "annual"])
            .then_some(cadence);
        let label = self.peek();
        // Nominal categories, not arbitrary executable or imperative text.
        if ![
            "rent",
            "internet",
            "electricity",
            "water",
            "food",
            "travel",
            "books",
            "groceries",
            "fuel",
            "transport",
            "utilities",
            "salary",
            "wages",
            "insurance",
            "supplies",
            "fees",
            "phone",
            "maintenance",
            "medicine",
            "school",
            "parking",
            "tax",
            "costs",
            "expenses",
        ]
        .contains(&label)
        {
            return None;
        }
        let name = label.to_owned();
        self.at += 1;
        self.one(&["is", "was", "costs"]).then_some((name, cadence))
    }
}
fn op(kind: Op, a: Expr, b: Expr) -> Expr {
    Expr::Binary(kind, Box::new(a), Box::new(b))
}
fn n(value: i128) -> Expr {
    Expr::Number(value)
}

fn aggregate(mut c: Cursor<'_>) -> Option<(Expr, Option<&'static str>)> {
    let mut names = BTreeSet::new();
    let mut operands = Vec::new();
    let mut unit = None;
    let mut cadence: Option<String> = None;
    loop {
        if operands.len() == 16 {
            return None;
        }
        let (name, period) = c.cost_name()?;
        if let Some(period) = period {
            if cadence.as_ref().is_some_and(|first| *first != period) {
                return None;
            }
            // A period qualifier on a later fact cannot retroactively qualify
            // earlier unqualified amounts.
            if cadence.is_none() && !operands.is_empty() {
                return None;
            }
            cadence = Some(period);
        }
        if !names.insert(name) {
            return None;
        }
        operands.push(n(c.amount()?));
        let u = c.units();
        if operands.len() == 1 {
            unit = u
        } else if unit != u {
            return None;
        }
        if c.eat(&[","]) {
            c.eat(&["and"]);
        } else if !c.eat(&["and"]) {
            break;
        }
    }
    c.boundary();
    if operands.len() < 2 || !c.request_total() || !c.done() {
        return None;
    }
    Some((operands.into_iter().reduce(|a, b| op(Op::Add, a, b))?, unit))
}
fn rate(mut c: Cursor<'_>) -> Option<(Expr, Option<&'static str>)> {
    c.eat(&["if"]);
    if !c.eat(&["i"]) {
        return None;
    }
    let action = c.peek().to_owned();
    if !c.one(&["save", "earn", "spend", "use", "produce", "buy", "sell"]) {
        return None;
    }
    let value = c.amount()?;
    let unit = c.units()?;
    if !c.one(&["per", "each"]) {
        return None;
    }
    let per = c.period()?;
    if !c.eat(&["for"]) {
        return None;
    }
    let count = c.count()?;
    if c.period()? != per {
        return None;
    }
    c.boundary();
    let mut generic_cursor = c.clone();
    let generic = generic_cursor.request_total();
    if generic {
        c = generic_cursor;
    }
    let specific = !generic
        && ((matches!(action.as_str(), "save" | "earn")
            && c.eat(&["how", "much", "do", "i", "have"]))
            || (c.any(&[&["how", "much", "do", "i"], &["how", "much", "will", "i"]])
                && c.eat(&[action.as_str()])));
    if !(generic || specific) || !c.done() {
        return None;
    }
    Some((op(Op::Mul, n(value), n(count)), Some(unit)))
}
fn split(mut c: Cursor<'_>) -> Option<(Expr, Option<&'static str>)> {
    c.eat(&["i", "have"]);
    c.one(&["a", "the"]);
    if !c.one(&["bill", "cost", "expense"]) || !c.eat(&["of"]) {
        return None;
    }
    let total = c.amount()?;
    let unit = c.units();
    if !c.eat(&["and"]) {
        return None;
    }
    let count = c.count()?;
    if !c.one(&["people", "persons", "friends"])
        || !c.any(&[&["will", "share", "equally"], &["share", "equally"]])
    {
        return None;
    }
    c.boundary();
    if !c.request_share() || !c.done() {
        return None;
    }
    Some((op(Op::Div, n(total), n(count)), unit))
}
fn percentage(mut c: Cursor<'_>) -> Option<(Expr, Option<&'static str>)> {
    c.one(&["the", "my"]);
    if !(c.eat(&["i", "got"])
        || (c.one(&["score", "grade", "result", "marks"]) && c.one(&["is", "was"])))
    {
        return None;
    }
    let part = c.amount()?;
    if !c.eat(&["out", "of"]) {
        return None;
    }
    let total = c.amount()?;
    if total == 0 || part > total {
        return None;
    }
    c.boundary();
    if !c.request_percentage() || !c.done() {
        return None;
    }
    Some((
        op(Op::Div, op(Op::Mul, n(part), n(100 * S)), n(total)),
        Some("Percent"),
    ))
}

/// No token is omitted, including punctuation and trailing action clauses.
/// Scope is whole-prompt arithmetic only; other requests use ordinary parsing.
pub(super) fn normalize(clauses: &[Clause]) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let mut words = Vec::new();
    for c in clauses {
        for t in &c.tokens {
            if t.quoted {
                return Ok(None);
            }
            let mut token = t.text.to_ascii_lowercase();
            let mut punctuation = Vec::new();
            while let Some(last) = token
                .chars()
                .last()
                .filter(|c| matches!(c, '.' | ',' | '?' | '!'))
            {
                punctuation.push(last.to_string());
                token.pop();
            }
            if !token.is_empty() {
                words.push(token)
            }
            words.extend(punctuation.into_iter().rev());
            if words.len() > 128 {
                return Ok(None);
            }
        }
    }
    let c = Cursor {
        words: &words,
        at: 0,
    };
    let Some((expr, unit)) = aggregate(c.clone())
        .or_else(|| rate(c.clone()))
        .or_else(|| split(c.clone()))
        .or_else(|| percentage(c))
    else {
        return Ok(None);
    };
    let line = clauses.first().map_or(1, |c| c.line);
    expr.exact(line)?;
    let mut output = vec![Clause {
        line,
        tokens: expr
            .canonical()
            .split_whitespace()
            .map(|s| Token {
                text: s.to_owned(),
                quoted: false,
            })
            .collect(),
    }];
    if let Some(unit) = unit {
        output.push(Clause {
            line,
            tokens: vec![
                Token {
                    text: "paragraph".into(),
                    quoted: false,
                },
                Token {
                    text: unit.into(),
                    quoted: true,
                },
            ],
        });
    }
    Ok(Some(output))
}
