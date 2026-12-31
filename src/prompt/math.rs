//! Bounded, exact decimal expressions for prompt pages. Independently
//! evaluate using fixed-point integers before emitting actual Alpha decimal
//! operations. Inexact intermediate values are rejected, never rounded.
use super::Token;
use crate::Diagnostic;
pub(super) const S: i128 = 1_000_000;
const LIMIT: i128 = 1_000_000_000_000 * S;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Number(i128),
    Binary(Op, Box<Expr>, Box<Expr>),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}
fn err(line: usize, msg: &str) -> Diagnostic {
    Diagnostic::new(line, msg)
}
fn binary(op: Op, a: Expr, b: Expr) -> Expr {
    Expr::Binary(op, Box::new(a), Box::new(b))
}
fn decimal(x: i128) -> String {
    let n = x.abs();
    let sign = if x < 0 { "-" } else { "" };
    let whole = n / S;
    let fraction = n % S;
    if fraction == 0 {
        format!("{sign}{whole}")
    } else {
        format!(
            "{sign}{whole}.{}",
            format!("{fraction:06}").trim_end_matches('0')
        )
    }
}
fn parse_num(s: &str) -> Option<i128> {
    let s = s.trim_end_matches(['.', ',', '?', '!']);
    let (negative, digits) = s.strip_prefix('-').map_or((false, s), |t| (true, t));
    let (head, frac) = digits.split_once('.').unwrap_or((digits, ""));
    if head.is_empty()
        || !head.bytes().all(|c| c.is_ascii_digit())
        || frac.len() > 6
        || !frac.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let value = head
        .parse::<i128>()
        .ok()?
        .checked_mul(S)?
        .checked_add(if frac.is_empty() {
            0
        } else {
            frac.parse::<i128>().ok()? * 10i128.pow(6 - frac.len() as u32)
        })?;
    (value <= LIMIT).then_some(if negative { -value } else { value })
}
fn digit_word(s: &str) -> Option<i128> {
    Some(match s {
        "zero" => 0,
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None,
    })
}
fn number_words(tokens: &[String]) -> Option<i128> {
    let words = tokens.iter().flat_map(|s| s.split('-')).collect::<Vec<_>>();
    if words.is_empty() {
        return None;
    }
    let mut total = 0i128;
    let mut small = 0i128;
    let mut hundred = false;
    for (i, w) in words.iter().enumerate() {
        match *w {
            "hundred" if i == 1 && (1..=9).contains(&small) && !hundred => {
                total = small * 100;
                small = 0;
                hundred = true;
            }
            "and" if hundred && small == 0 && i + 1 < words.len() => {}
            val => {
                let n = digit_word(val)?;
                if small == 0 {
                    small = n;
                } else if small >= 20 && small % 10 == 0 && (1..=9).contains(&n) {
                    small += n;
                } else {
                    return None;
                }
            }
        }
    }
    Some((total + small) * S)
}
// Parse a single exact nonnegative quantity atom, not an arbitrary expression.
pub(super) fn quantity_atom(words: &[String]) -> Option<i128> {
    let amount = if words.len() == 1 {
        parse_num(&words[0]).or_else(|| number_words(words))
    } else {
        number_words(words)
    }?;
    (0..=LIMIT).contains(&amount).then_some(amount)
}
impl Op {
    fn name(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Div => "div",
        }
    }
    fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
        }
    }
}
impl Expr {
    pub fn exact(&self, line: usize) -> Result<i128, Diagnostic> {
        let value = match self {
            Self::Number(n) => Some(*n),
            Self::Binary(op, a, b) => {
                let (a, b) = (a.exact(line)?, b.exact(line)?);
                match op {
                    Op::Add => a.checked_add(b),
                    Op::Sub => a.checked_sub(b),
                    Op::Mul => a.checked_mul(b).filter(|v| v % S == 0).map(|v| v / S),
                    Op::Div => a
                        .checked_mul(S)
                        .filter(|v| b != 0 && v % b == 0)
                        .map(|v| v / b),
                }
            }
        };
        value.filter(|n| n.abs() <= LIMIT).ok_or_else(|| {
            err(
                line,
                "Result exceeds the exact six-decimal range, or division by zero",
            )
        })
    }
    pub fn result(&self, line: usize) -> Result<String, Diagnostic> {
        Ok(decimal(self.exact(line)?))
    }
    pub fn canonical(&self) -> String {
        format!("calculate expression {}", self.infix())
    }
    fn infix(&self) -> String {
        match self {
            Self::Number(n) => decimal(*n),
            Self::Binary(op, a, b) => format!("( {} {} {} )", a.infix(), op.symbol(), b.infix()),
        }
    }
    pub fn expression(&self, line: usize) -> Result<String, Diagnostic> {
        Ok(match self {
            Self::Number(n) => super::emit::quote(&decimal(*n))?,
            Self::Binary(op, a, b) => {
                let rendered = self.result(line)?;
                let scale = rendered.split_once('.').map_or(0, |(_, f)| f.len());
                format!(
                    "decimal_op(\"{}\",{},{},{scale})",
                    op.name(),
                    a.expression(line)?,
                    b.expression(line)?
                )
            }
        })
    }
}
struct Parser<'a> {
    tokens: &'a [String],
    pos: usize,
}
impl Parser<'_> {
    fn peek(&self) -> &str {
        self.tokens.get(self.pos).map(String::as_str).unwrap_or("")
    }
    fn expr(&mut self, min: u8) -> Option<Expr> {
        let mut left = if self.peek() == "(" {
            self.pos += 1;
            let x = self.expr(0)?;
            if self.peek() != ")" {
                return None;
            }
            self.pos += 1;
            x
        } else {
            let start = self.pos;
            if let Some(n) = parse_num(self.peek()) {
                self.pos += 1;
                Expr::Number(n)
            } else {
                while digit_word(self.peek()).is_some()
                    || self.peek() == "hundred"
                    || self.peek() == "and"
                    || self.peek().contains('-')
                        && self.peek().split('-').all(|s| digit_word(s).is_some())
                {
                    self.pos += 1;
                }
                if self.pos == start {
                    return None;
                }
                Expr::Number(number_words(&self.tokens[start..self.pos])?)
            }
        };
        loop {
            let (op, prec) = match self.peek() {
                "+" | "plus" => (Op::Add, 1),
                "-" | "minus" => (Op::Sub, 1),
                "*" | "times" | "multiply" | "multiplied" => (Op::Mul, 2),
                "/" | "divided" => (Op::Div, 2),
                _ => break,
            };
            if prec < min {
                break;
            }
            let by = matches!(self.peek(), "divided" | "multiplied");
            self.pos += 1;
            if by {
                if self.peek() != "by" {
                    return None;
                }
                self.pos += 1;
            }
            let right = self.expr(prec + 1)?;
            left = binary(op, left, right);
        }
        Some(left)
    }
}
fn parse_expression(tokens: &[String]) -> Option<Expr> {
    if tokens.is_empty() || tokens.len() > 48 {
        return None;
    }
    let mut parser = Parser { tokens, pos: 0 };
    let e = parser.expr(0)?;
    (parser.pos == tokens.len()).then_some(e)
}
pub fn parse(tokens: &[Token], line: usize) -> Result<Option<Expr>, Diagnostic> {
    if tokens.iter().any(|t| t.quoted) {
        return Ok(None);
    }
    // Split compact mathematical delimiters only inside the arithmetic
    // parser. Do not rewrite quoted content, dates or ordinary prose.
    let words = tokens
        .iter()
        .flat_map(|t| {
            t.text
                .trim_end_matches([',', '?', '!'])
                .replace('(', " ( ")
                .replace(')', " ) ")
                .replace('+', " + ")
                .replace('*', " * ")
                .replace('/', " / ")
                .replace('%', " percent ")
                .split_whitespace()
                .map(str::to_ascii_lowercase)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let w = |i| words.get(i).map(String::as_str).unwrap_or("");
    let percent_start = match (w(0), w(1)) {
        ("show" | "display" | "calculate", _) => Some(1),
        ("what", "is") | ("work", "out") => Some(2),
        _ => None,
    };
    if let Some(i) = percent_start {
        if words.len() == i + 4 && w(i + 1) == "percent" && w(i + 2) == "of" {
            let rate = parse_num(w(i)).ok_or_else(|| err(line, "Supply a numeric percentage"))?;
            let base =
                parse_num(w(i + 3)).ok_or_else(|| err(line, "Supply a numeric base amount"))?;
            let expr = binary(
                Op::Div,
                binary(Op::Mul, Expr::Number(rate), Expr::Number(base)),
                Expr::Number(100 * S),
            );
            expr.exact(line)?;
            return Ok(Some(expr));
        }
    }
    let (op, rest) = match (w(0), w(1), w(2), w(3), w(4)) {
        ("multiply", _, _, _, _) => (Some(Op::Mul), &words[1..]),
        ("divide", _, _, _, _) => (Some(Op::Div), &words[1..]),
        ("show" | "display", "the", "result", "of", "dividing") => (Some(Op::Div), &words[5..]),
        ("what", "is", _, _, _) | ("work", "out", _, _, _) => (None, &words[2..]),
        ("calculate", "expression", _, _, _) => (None, &words[2..]),
        ("calculate", _, _, _, _)
            if words[1..].iter().any(|s| {
                matches!(
                    s.as_str(),
                    "+" | "-" | "*" | "/" | "plus" | "minus" | "times"
                )
            }) =>
        {
            (None, &words[1..])
        }
        ("display" | "show" | "calculate", "the", "average", "of", _)
        | ("display" | "show" | "calculate", "average", "of", _, _) => {
            let start = if w(1) == "the" { 4 } else { 3 };
            let values = words[start..]
                .iter()
                .filter(|s| s.as_str() != "and")
                .map(|s| parse_num(s))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| err(line, "Use explicit decimal values for average"))?;
            if !(2..=16).contains(&values.len()) {
                return Err(err(line, "Average requires 2–16 values"));
            }
            let sum = values
                .iter()
                .copied()
                .map(Expr::Number)
                .reduce(|a, b| binary(Op::Add, a, b))
                .unwrap();
            let e = binary(Op::Div, sum, Expr::Number(values.len() as i128 * S));
            e.exact(line)?;
            return Ok(Some(e));
        }
        _ => return Ok(None),
    };
    let expr = if let Some(op) = op {
        let i = rest
            .iter()
            .position(|s| s == "by")
            .ok_or_else(|| err(line, "Specify both operands using by"))?;
        let a = parse_expression(&rest[..i]);
        let b = parse_expression(&rest[i + 1..]);
        a.zip(b).map(|(a, b)| binary(op, a, b))
    } else {
        parse_expression(rest)
    };
    let e = expr.ok_or_else(|| {
        err(
            line,
            "Specify a bounded numeric expression with explicit operators",
        )
    })?;
    if matches!(e, Expr::Number(_)) {
        return Err(err(line, "Specify an arithmetic operation"));
    }
    e.exact(line)?;
    Ok(Some(e))
}
