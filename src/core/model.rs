//! Semantic document v1: editable high-level instructions shared by humans and AI.
use super::{
    ast::*,
    ir::Program as IrProgram,
    value::{Type, Value},
};
use crate::Diagnostic;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

const MAX: usize = 1_048_576;
const END_ID: usize = u32::MAX as usize;
type Result<T> = std::result::Result<T, Diagnostic>;
fn err(message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(0, message)
}
fn bad() -> Diagnostic {
    err("invalid Alpha semantic model syntax")
}

/// Stable capability catalog, shared with the compiler and binary codec.
pub use super::ir::CATALOG;

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    program: Program,
    next: usize,
}

#[derive(Debug, Clone)]
enum S {
    A(String),
    T(String),
    G(Vec<S>),
    L(Vec<S>),
}
impl S {
    fn atom(&self) -> Result<&str> {
        if let Self::A(a) = self {
            Ok(a)
        } else {
            Err(bad())
        }
    }
    fn group(&self) -> Result<&[S]> {
        if let Self::G(a) = self {
            Ok(a)
        } else {
            Err(bad())
        }
    }
    fn list(&self) -> Result<&[S]> {
        if let Self::L(a) = self {
            Ok(a)
        } else {
            Err(bad())
        }
    }
    fn id(&self) -> Result<usize> {
        let n = self.atom()?.parse::<usize>().map_err(|_| bad())?;
        if n >= END_ID {
            return Err(bad());
        }
        Ok(n)
    }
}
fn read(source: &str) -> Result<Vec<S>> {
    if source.len() > MAX {
        return Err(err("model exceeds 1 MiB limit"));
    }
    fn sequence(
        c: &mut std::iter::Peekable<std::str::Chars<'_>>,
        end: Option<char>,
        depth: usize,
    ) -> Result<Vec<S>> {
        if depth > 128 {
            return Err(err("model nesting limit exceeded"));
        }
        let mut nodes = Vec::new();
        while let Some(ch) = c.next() {
            if ch.is_whitespace() {
                continue;
            }
            if Some(ch) == end {
                return Ok(nodes);
            }
            nodes.push(match ch {
                '(' => S::G(sequence(c, Some(')'), depth + 1)?),
                '[' => S::L(sequence(c, Some(']'), depth + 1)?),
                ')' | ']' => return Err(bad()),
                '"' => {
                    let mut text = String::new();
                    loop {
                        match c.next().ok_or_else(bad)? {
                            '"' => break,
                            '\\' => text.push(match c.next().ok_or_else(bad)? {
                                'n' => '\n',
                                'r' => '\r',
                                't' => '\t',
                                '"' => '"',
                                '\\' => '\\',
                                _ => return Err(bad()),
                            }),
                            ch => text.push(ch),
                        }
                    }
                    S::T(text)
                }
                _ => {
                    let mut a = String::from(ch);
                    while c.peek().is_some_and(|ch| {
                        !ch.is_whitespace() && !matches!(ch, '(' | ')' | '[' | ']' | '"')
                    }) {
                        a.push(c.next().unwrap())
                    }
                    S::A(a)
                }
            });
        }
        if end.is_some() {
            Err(bad())
        } else {
            Ok(nodes)
        }
    }
    sequence(&mut source.chars().peekable(), None, 0)
}
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
fn name(s: &str) -> Result<String> {
    if !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(err("invalid identifier"));
    }
    let lines = super::lexer::lex(s)?;
    if lines.len() != 1 || lines[0].tokens.len() != 1 || lines[0].indent != 0 {
        return Err(err("invalid identifier"));
    }
    lines[0].tokens[0]
        .name()
        .map(str::to_owned)
        .ok_or_else(|| err(format!("invalid identifier {s}")))
}
fn ty(s: &str) -> Result<Type> {
    Ok(match s {
        "a" => Type::Any,
        "i" => Type::Integer,
        "n" => Type::Number,
        "t" => Type::Text,
        "b" => Type::Boolean,
        "l" => Type::List,
        "m" => Type::Map,
        "v" => Type::Nothing,
        _ => return Err(bad()),
    })
}
fn tag(t: Type) -> &'static str {
    match t {
        Type::Any => "a",
        Type::Integer => "i",
        Type::Number => "n",
        Type::Text => "t",
        Type::Boolean => "b",
        Type::List => "l",
        Type::Map => "m",
        Type::Nothing => "v",
    }
}
fn binding(s: &S) -> Result<Param> {
    let (n, t) = s.atom()?.split_once(':').unwrap_or((s.atom()?, "a"));
    Ok(Param {
        name: name(n)?,
        ty: ty(t)?,
        default: None,
    })
}
fn bin(s: &str) -> Result<Binary> {
    Ok(match s {
        "+" => Binary::Add,
        "-" => Binary::Subtract,
        "*" => Binary::Multiply,
        "/" => Binary::Divide,
        "%" => Binary::Modulo,
        "==" => Binary::Equal,
        "!=" => Binary::NotEqual,
        ">" => Binary::Greater,
        ">=" => Binary::GreaterEqual,
        "<" => Binary::Less,
        "<=" => Binary::LessEqual,
        "&" => Binary::And,
        "|" => Binary::Or,
        "in" => Binary::In,
        "??" => Binary::Coalesce,
        _ => return Err(bad()),
    })
}
fn op(b: Binary, human: bool) -> &'static str {
    match (b, human) {
        (Binary::Add, false) => "+",
        (Binary::Subtract, false) => "-",
        (Binary::Multiply, false) => "*",
        (Binary::Divide, false) => "/",
        (Binary::Modulo, false) => "%",
        (Binary::Equal, false) => "==",
        (Binary::NotEqual, false) => "!=",
        (Binary::Greater, false) => ">",
        (Binary::GreaterEqual, false) => ">=",
        (Binary::Less, false) => "<",
        (Binary::LessEqual, false) => "<=",
        (Binary::And, false) => "&",
        (Binary::Or, false) => "|",
        (Binary::In, false) => "in",
        (Binary::Coalesce, false) => "??",
        (Binary::Add, true) => "plus",
        (Binary::Subtract, true) => "minus",
        (Binary::Multiply, true) => "times",
        (Binary::Divide, true) => "divided by",
        (Binary::Modulo, true) => "modulo",
        (Binary::Equal, true) => "is",
        (Binary::NotEqual, true) => "is not",
        (Binary::Greater, true) => "is above",
        (Binary::GreaterEqual, true) => "is at least",
        (Binary::Less, true) => "is below",
        (Binary::LessEqual, true) => "is at most",
        (Binary::And, true) => "and",
        (Binary::Or, true) => "or",
        (Binary::In, true) => "in",
        (Binary::Coalesce, true) => "or default",
    }
}
fn expression(s: &S, id: usize, depth: usize, nodes: &mut usize) -> Result<Expr> {
    *nodes += 1;
    if depth > 64 || *nodes > 256 {
        return Err(err("expression limit exceeded"));
    }
    let mut ex = |s: &S| expression(s, id, depth + 1, nodes);
    let kind = match s {
        S::T(t) => ExprKind::Literal(Value::text(t)),
        S::A(a) => match a.as_str() {
            "true" => ExprKind::Literal(Value::Boolean(true)),
            "false" => ExprKind::Literal(Value::Boolean(false)),
            "~" => ExprKind::Literal(Value::Nothing),
            _ => {
                if let Ok(n) = a.parse::<i64>() {
                    if n < 0 && n != i64::MIN {
                        return Err(err("use (- value) for negative numbers"));
                    }
                    ExprKind::Literal(Value::Integer(n))
                } else if a.contains('.') {
                    let n = a.parse::<f64>().map_err(|_| bad())?;
                    if !n.is_finite() || n.is_sign_negative() {
                        return Err(bad());
                    }
                    ExprKind::Literal(Value::Decimal(n))
                } else {
                    ExprKind::Name(name(a)?)
                }
            }
        },
        S::L(xs) => ExprKind::List(xs.iter().map(&mut ex).collect::<Result<_>>()?),
        S::G(xs) => match xs.as_slice() {
            [S::A(o), a] if o == "-" || o == "!" => ExprKind::Unary(
                if o == "-" { Unary::Negate } else { Unary::Not },
                Box::new(ex(a)?),
            ),
            [S::A(o), n, args @ ..] if o == "@" || o == "$" => {
                let n = if o == "@" {
                    name(n.atom()?)?
                } else {
                    CATALOG
                        .get(n.id()?.checked_sub(1).ok_or_else(bad)?)
                        .ok_or_else(|| err("unknown capability ID"))?
                        .1
                        .to_owned()
                };
                ExprKind::Call(n, args.iter().map(&mut ex).collect::<Result<_>>()?)
            }
            [S::A(o), pairs @ ..] if o == "m" => {
                if !pairs.len().is_multiple_of(2) {
                    return Err(err("map requires key/value pairs"));
                }
                ExprKind::Map(
                    pairs
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|p| Ok((ex(&p[0])?, ex(&p[1])?)))
                        .collect::<Result<_>>()?,
                )
            }
            [S::A(o), a, b] if o == ":" => ExprKind::Index(Box::new(ex(a)?), Box::new(ex(b)?)),
            [S::A(o), a, b] => ExprKind::Binary(bin(o)?, Box::new(ex(a)?), Box::new(ex(b)?)),
            _ => return Err(bad()),
        },
    };
    Ok(Expr { kind, line: id })
}
fn expr(s: &S, id: usize) -> Result<Expr> {
    expression(s, id, 0, &mut 0)
}
fn block(s: &S) -> Result<Vec<Stmt>> {
    s.list()?
        .iter()
        .map(|s| {
            let xs = s.group()?;
            let (id, rest) = xs.split_first().ok_or_else(bad)?;
            stmt(id.id()?, rest)
        })
        .collect()
}
fn stmt(id: usize, xs: &[S]) -> Result<Stmt> {
    let (head, args) = xs.split_first().ok_or_else(bad)?;
    let kind = match (head.atom()?, args) {
        (o @ ("d" | "k"), [n, v]) => {
            let p = binding(n)?;
            StmtKind::Declare {
                name: p.name,
                ty: p.ty,
                constant: o == "k",
                value: expr(v, id)?,
            }
        }
        ("s", [n, v]) => StmtKind::Assign {
            name: name(n.atom()?)?,
            value: expr(v, id)?,
        },
        ("x", [n, p, v]) => {
            let mut nodes = 0;
            let path = p
                .list()?
                .iter()
                .map(|s| expression(s, id, 0, &mut nodes))
                .collect::<Result<Vec<_>>>()?;
            if path.is_empty() || path.len() > 64 {
                return Err(err("invalid update path length"));
            }
            StmtKind::SetPath {
                name: name(n.atom()?)?,
                path,
                value: expression(v, id, 0, &mut nodes)?,
            }
        }
        ("a", [v]) => StmtKind::Assert {
            condition: expr(v, id)?,
            message: None,
        },
        ("a", [v, m]) => StmtKind::Assert {
            condition: expr(v, id)?,
            message: Some(expr(m, id)?),
        },
        ("z", [v]) => StmtKind::Fail(expr(v, id)?),
        ("h", [v, branches, otherwise]) => {
            let mut cases = Vec::new();
            for branch in branches.list()? {
                let [test, b] = branch.group()? else {
                    return Err(bad());
                };
                cases.push((expr(test, id)?, nonempty(b)?));
            }
            if cases.is_empty() || cases.len() > 256 {
                return Err(err("CHOOSE requires 1–256 branches"));
            }
            StmtKind::Choose {
                value: expr(v, id)?,
                cases,
                otherwise: block(otherwise)?,
            }
        }
        ("u", [n, o, v]) => {
            let op = bin(o.atom()?)?;
            if !matches!(op, Binary::Add | Binary::Subtract) {
                return Err(bad());
            }
            StmtKind::Update {
                name: name(n.atom()?)?,
                op,
                value: expr(v, id)?,
            }
        }
        ("p", xs) if !xs.is_empty() => {
            let mut nodes = 0;
            StmtKind::Print(
                xs.iter()
                    .map(|s| expression(s, id, 0, &mut nodes))
                    .collect::<Result<_>>()?,
            )
        }
        ("e", [v]) => {
            let e = expr(v, id)?;
            if !matches!(e.kind, ExprKind::Call(..)) {
                return Err(bad());
            }
            StmtKind::Evaluate(e)
        }
        ("i", [v, a, b]) => StmtKind::If {
            condition: expr(v, id)?,
            then_body: nonempty(a)?,
            else_body: block(b)?,
        },
        ("w", [v, b]) => StmtKind::While {
            condition: expr(v, id)?,
            body: nonempty(b)?,
        },
        ("n", [v, b]) => StmtKind::Repeat {
            count: expr(v, id)?,
            body: nonempty(b)?,
        },
        ("g", [n, v, b]) => StmtKind::ForEach {
            name: name(n.atom()?)?,
            items: expr(v, id)?,
            body: nonempty(b)?,
        },
        ("b", []) => StmtKind::Break,
        ("c", []) => StmtKind::Continue,
        ("r", []) => StmtKind::Return(None),
        ("r", [v]) => StmtKind::Return(Some(expr(v, id)?)),
        _ => return Err(bad()),
    };
    Ok(Stmt { kind, line: id })
}
fn nonempty(s: &S) -> Result<Vec<Stmt>> {
    let b = block(s)?;
    if b.is_empty() {
        Err(err("empty block"))
    } else {
        Ok(b)
    }
}
fn function(id: usize, args: &[S]) -> Result<Function> {
    if let [n, p, t, b] = args {
        let params = p
            .list()?
            .iter()
            .map(|node| {
                if let S::G(parts) = node {
                    let [bind, default] = parts.as_slice() else {
                        return Err(bad());
                    };
                    let mut param = binding(bind)?;
                    let ExprKind::Literal(value) = expr(default, id)?.kind else {
                        return Err(err("default must be a scalar literal"));
                    };
                    if !param.ty.accepts(&value) {
                        return Err(err("default parameter type mismatch"));
                    }
                    param.default = Some(value);
                    Ok(param)
                } else {
                    binding(node)
                }
            })
            .collect::<Result<Vec<_>>>()?;
        if params.len() > 64 {
            return Err(err("too many parameters"));
        }
        Ok(Function {
            name: name(n.atom()?)?,
            params,
            returns: ty(t.atom()?)?,
            body: nonempty(b)?,
            line: id,
        })
    } else {
        Err(bad())
    }
}
fn children(k: &mut StmtKind) -> Vec<&mut Vec<Stmt>> {
    match k {
        StmtKind::If {
            then_body,
            else_body,
            ..
        } => vec![then_body, else_body],
        StmtKind::Choose {
            cases, otherwise, ..
        } => cases
            .iter_mut()
            .map(|(_, b)| b)
            .chain(std::iter::once(otherwise))
            .collect(),
        StmtKind::While { body, .. }
        | StmtKind::Repeat { body, .. }
        | StmtKind::ForEach { body, .. } => vec![body],
        _ => vec![],
    }
}
fn set_expr(e: &mut Expr, id: usize) {
    e.line = id;
    match &mut e.kind {
        ExprKind::List(xs) | ExprKind::Call(_, xs) => {
            for x in xs {
                set_expr(x, id)
            }
        }
        ExprKind::Map(pairs) => {
            for (k, v) in pairs {
                set_expr(k, id);
                set_expr(v, id);
            }
        }
        ExprKind::Unary(_, x) => set_expr(x, id),
        ExprKind::Binary(_, x, y) | ExprKind::Index(x, y) => {
            set_expr(x, id);
            set_expr(y, id)
        }
        _ => {}
    }
}
fn set_line(s: &mut Stmt, id: usize) {
    s.line = id;
    match &mut s.kind {
        StmtKind::Declare { value, .. }
        | StmtKind::Assign { value, .. }
        | StmtKind::Update { value, .. }
        | StmtKind::Evaluate(value)
        | StmtKind::Fail(value)
        | StmtKind::Return(Some(value)) => set_expr(value, id),
        StmtKind::SetPath { path, value, .. } => {
            for p in path {
                set_expr(p, id);
            }
            set_expr(value, id);
        }
        StmtKind::Assert { condition, message } => {
            set_expr(condition, id);
            if let Some(m) = message {
                set_expr(m, id);
            }
        }
        StmtKind::Choose { value, cases, .. } => {
            set_expr(value, id);
            for (test, _) in cases {
                set_expr(test, id);
            }
        }
        StmtKind::Print(xs) => {
            for x in xs {
                set_expr(x, id)
            }
        }
        StmtKind::If { condition, .. } | StmtKind::While { condition, .. } => {
            set_expr(condition, id)
        }
        StmtKind::Repeat { count, .. } => set_expr(count, id),
        StmtKind::ForEach { items, .. } => set_expr(items, id),
        _ => {}
    }
}
fn visit(b: &mut [Stmt], f: &mut impl FnMut(&mut Stmt) -> Result<()>) -> Result<()> {
    for s in b {
        f(s)?;
        for child in children(&mut s.kind) {
            visit(child, f)?
        }
    }
    Ok(())
}
fn validate(p: &mut Program, next: usize) -> Result<()> {
    if next == 0 || next >= END_ID {
        return Err(err("invalid next instruction ID"));
    }
    let mut seen = HashSet::new();
    let mut check = |id| {
        if id == 0 || id >= next || !seen.insert(id) {
            Err(err(format!("invalid or duplicate instruction @{id}")))
        } else {
            Ok(())
        }
    };
    for import in &p.imports {
        check(import.line)?;
    }
    for f in &mut p.functions {
        check(f.line)?;
        visit(&mut f.body, &mut |s| check(s.line))?;
    }
    visit(&mut p.body, &mut |s| check(s.line))?;
    // Round-trip through the ordinary grammar to enforce its structural and resource limits.
    let rendered = render(p, next);
    super::parse(&rendered).map_err(|d| err(format!("invalid generated English: {d}")))?;
    super::compiler::compile_ast(p)
        .map_err(|d| err(format!("Instruction @{}: {}", d.line, d.message)))?;
    Ok(())
}
fn annotation(raw: &str) -> Option<&str> {
    let (mut quoted, mut escaped) = (false, false);
    for (i, c) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if quoted && c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            quoted = !quoted
        } else if c == '#' && !quoted {
            return Some(raw[i + 1..].trim());
        }
    }
    None
}
impl Document {
    pub fn from_source(source: &str) -> Result<Self> {
        let mut program = super::parse(source)?;
        let mut hints = HashMap::new();
        let mut high = 1;
        let mut header = None;
        for (i, l) in source.lines().enumerate() {
            if let Some(c) = annotation(l) {
                if let Some(n) = c.strip_prefix("@id ") {
                    let id = n.parse::<usize>().map_err(|_| err("invalid @id"))?;
                    if id == 0 || id >= END_ID - 1 {
                        return Err(err("invalid @id"));
                    }
                    hints.insert(i + 1, id);
                    high = high.max(id + 1);
                } else if let Some(n) = c.strip_prefix("@alpha-next ") {
                    if header.is_some() {
                        return Err(err("duplicate @alpha-next"));
                    }
                    header = Some(n.parse::<usize>().map_err(|_| bad())?);
                }
            }
        }
        if header.is_some_and(|n| n == 0 || n >= END_ID || n < high) {
            return Err(err("invalid @alpha-next high water mark"));
        }
        let mut next = high.max(header.unwrap_or(1));
        let mut alloc = |line| -> Result<usize> {
            if let Some(id) = hints.remove(&line) {
                Ok(id)
            } else {
                let id = next;
                next = next.checked_add(1).ok_or_else(bad)?;
                Ok(id)
            }
        };
        for import in &mut program.imports {
            import.line = alloc(import.line)?;
        }
        for f in &mut program.functions {
            f.line = alloc(f.line)?;
            visit(&mut f.body, &mut |s| {
                let id = alloc(s.line)?;
                set_line(s, id);
                Ok(())
            })?;
        }
        visit(&mut program.body, &mut |s| {
            let id = alloc(s.line)?;
            set_line(s, id);
            Ok(())
        })?;
        if !hints.is_empty() {
            return Err(err("@id must annotate an instruction"));
        }
        validate(&mut program, next)?;
        Self::checked_size(Self { program, next })
    }
    /// Flatten a resolved project into a self-contained model. IDs are assigned
    /// deterministically within the flattened document, not back into source modules.
    pub fn from_program(mut program: Program) -> Result<Self> {
        let mut next = 1usize;
        let mut alloc = || {
            let id = next;
            next += 1;
            id
        };
        for import in &mut program.imports {
            import.line = alloc();
        }
        for f in &mut program.functions {
            f.line = alloc();
            visit(&mut f.body, &mut |s| {
                let id = alloc();
                set_line(s, id);
                Ok(())
            })?;
        }
        visit(&mut program.body, &mut |s| {
            let id = alloc();
            set_line(s, id);
            Ok(())
        })?;
        validate(&mut program, next)?;
        Self::checked_size(Self { program, next })
    }
    pub fn from_compact(source: &str) -> Result<Self> {
        let nodes = read(source)?;
        let [S::A(version), next, S::T(title), body @ ..] = nodes.as_slice() else {
            return Err(bad());
        };
        if version != "A1" {
            return Err(err("unsupported semantic model version"));
        }
        let next = next.id()?;
        let mut program = Program {
            name: title.clone(),
            imports: vec![],
            functions: vec![],
            body: vec![],
        };
        for node in body {
            let xs = node.group()?;
            let [id, head, tail @ ..] = xs else {
                return Err(bad());
            };
            let id = id.id()?;
            if head.atom()? == "f" {
                program.functions.push(function(id, tail)?)
            } else if head.atom()? == "j" {
                let [S::T(module)] = tail else {
                    return Err(bad());
                };
                if !program.functions.is_empty() || !program.body.is_empty() {
                    return Err(err("module imports must precede functions and statements"));
                }
                program.imports.push(Import {
                    module: module.clone(),
                    line: id,
                });
            } else {
                program.body.push(stmt(id, &xs[1..])?)
            }
        }
        validate(&mut program, next)?;
        Self::checked_size(Self { program, next })
    }
    fn checked_size(doc: Self) -> Result<Self> {
        if doc.compact().len() > MAX {
            Err(err("compact model exceeds 1 MiB limit"))
        } else {
            Ok(doc)
        }
    }
    pub fn compile(&self) -> Result<IrProgram> {
        super::compiler::compile_ast(&self.program)
    }
    pub fn english(&self) -> String {
        render(&self.program, self.next)
    }
    /// Human-readable display without identity metadata (not for ID-preserving edits).
    pub fn view(&self) -> String {
        self.english()
            .lines()
            .map(|line| line.rsplit_once(" # @").map_or(line, |(text, _)| text))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
    pub fn compact(&self) -> String {
        let mut out = format!("A1 {} {}\n", self.next, quote(&self.program.name));
        for import in &self.program.imports {
            writeln!(out, "({} j {})", import.line, quote(&import.module)).unwrap();
        }
        for f in &self.program.functions {
            writeln!(
                out,
                "({} f {} [{}] {} {})",
                f.line,
                f.name,
                f.params
                    .iter()
                    .map(|p| {
                        let bound = bind(p);
                        p.default.as_ref().map_or(bound.clone(), |v| {
                            format!(
                                "({bound} {})",
                                ex(
                                    &Expr {
                                        kind: ExprKind::Literal(v.clone()),
                                        line: f.line
                                    },
                                    false
                                )
                            )
                        })
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                tag(f.returns),
                compact_block(&f.body)
            )
            .unwrap();
        }
        for s in &self.program.body {
            writeln!(out, "{}", compact_stmt(s)).unwrap();
        }
        out
    }
    pub fn fingerprint(&self) -> String {
        let h = self.compact().bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        format!("{h:016x}")
    }
    /// Atomic, revision-checked edits of individual instructions. IDs survive replacement.
    pub fn patch(&self, source: &str) -> Result<Self> {
        let nodes = read(source)?;
        let [S::A(v), S::A(hash), edits @ ..] = nodes.as_slice() else {
            return Err(bad());
        };
        if v != "P1" || *hash != self.fingerprint() {
            return Err(err("stale or incompatible patch; read current fingerprint"));
        }
        let mut doc = self.clone();
        for edit in edits {
            let [S::A(op), anchor, tail @ ..] = edit.group()? else {
                return Err(bad());
            };
            let id = anchor.id()?;
            let new = match op.as_str() {
                "=" => Some(stmt(id, tail)?),
                "+" => {
                    let s = stmt(doc.next, tail)?;
                    doc.next += 1;
                    Some(s)
                }
                "-" if tail.is_empty() => None,
                _ => return Err(bad()),
            };
            if let Some(mut s) = new.clone() {
                if !children(&mut s.kind).is_empty() {
                    return Err(err(
                        "patch replacement/insertion must be a single non-block instruction",
                    ));
                }
            }
            if id == 0 && op == "+" {
                doc.program.body.push(new.unwrap());
                continue;
            }
            let mut found = edit_block(&mut doc.program.body, id, op, &new)?;
            for f in &mut doc.program.functions {
                if !found {
                    found = edit_block(&mut f.body, id, op, &new)?
                }
            }
            if !found {
                return Err(err(format!("unknown instruction @{id}")));
            }
        }
        validate(&mut doc.program, doc.next)?;
        Self::checked_size(doc)
    }
}
fn edit_block(b: &mut Vec<Stmt>, id: usize, op: &str, new: &Option<Stmt>) -> Result<bool> {
    if let Some(i) = b.iter().position(|s| s.line == id) {
        match op {
            "=" => {
                if !children(&mut b[i].kind).is_empty() {
                    return Err(err("cannot replace block with a leaf"));
                }
                b[i] = new.clone().unwrap()
            }
            "+" => b.insert(i + 1, new.clone().unwrap()),
            "-" => {
                b.remove(i);
            }
            _ => unreachable!(),
        }
        return Ok(true);
    }
    for s in b {
        for child in children(&mut s.kind) {
            if edit_block(child, id, op, new)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
fn bind(p: &Param) -> String {
    if p.ty == Type::Any {
        p.name.clone()
    } else {
        format!("{}:{}", p.name, tag(p.ty))
    }
}
fn ex(e: &Expr, h: bool) -> String {
    let seq = |xs: &[Expr]| {
        xs.iter()
            .map(|x| ex(x, h))
            .collect::<Vec<_>>()
            .join(if h { ", " } else { " " })
    };
    match &e.kind {
        ExprKind::Literal(v) => match v {
            Value::Text(t) => quote(t),
            Value::Decimal(n) => {
                let mut s = n.to_string();
                if !s.contains('.') {
                    s.push_str(".0")
                }
                s
            }
            Value::Boolean(b) => b.to_string(),
            Value::Nothing => if h { "nothing" } else { "~" }.to_owned(),
            _ => v.to_string(),
        },
        ExprKind::Name(n) => n.clone(),
        ExprKind::List(xs) => format!("[{}]", seq(xs)),
        ExprKind::Map(pairs) => {
            if h {
                format!(
                    "{{{}}}",
                    pairs
                        .iter()
                        .map(|(k, v)| format!("{}: {}", ex(k, h), ex(v, h)))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                let args = pairs
                    .iter()
                    .map(|(k, v)| format!("{} {}", ex(k, h), ex(v, h)))
                    .collect::<Vec<_>>()
                    .join(" ");
                if args.is_empty() {
                    "(m)".into()
                } else {
                    format!("(m {args})")
                }
            }
        }
        ExprKind::Unary(o, x) => {
            let a = ex(x, h);
            if h {
                format!(
                    "({} {a})",
                    if *o == Unary::Negate { "minus" } else { "not" }
                )
            } else {
                format!("({} {a})", if *o == Unary::Negate { "-" } else { "!" })
            }
        }
        ExprKind::Binary(o, a, b) => {
            if h {
                format!("({} {} {})", ex(a, h), op(*o, h), ex(b, h))
            } else {
                format!("({} {} {})", op(*o, h), ex(a, h), ex(b, h))
            }
        }
        ExprKind::Call(n, xs) => {
            if h {
                match (n.as_str(), xs.as_slice()) {
                    ("SEQUENCE", [a, b]) => {
                        format!("(numbers from {} to {})", ex(a, true), ex(b, true))
                    }
                    ("PRODUCT", [a]) => {
                        let arg = if matches!(&a.kind, ExprKind::Call(n, xs) if n == "SEQUENCE" && xs.len() == 2)
                        {
                            human_expr(a)
                        } else {
                            ex(a, true)
                        };
                        format!("(product of {arg})")
                    }
                    _ => format!("{n}({})", seq(xs)),
                }
            } else {
                let head = super::ir::Builtin::named(n)
                    .map_or_else(|| format!("@ {n}"), |b| format!("$ {}", b.id()));
                let args = seq(xs);
                format!(
                    "({head}{})",
                    if args.is_empty() {
                        args
                    } else {
                        format!(" {args}")
                    }
                )
            }
        }
        ExprKind::Index(a, b) => {
            if h {
                format!("{}[{}]", ex(a, h), ex(b, h))
            } else {
                format!("(: {} {})", ex(a, h), ex(b, h))
            }
        }
    }
}
fn human_expr(e: &Expr) -> String {
    let rendered = ex(e, true);
    if matches!(&e.kind, ExprKind::Binary(..) | ExprKind::Unary(..))
        || matches!(&e.kind, ExprKind::Call(n,xs) if (n=="PRODUCT" && xs.len()==1) || (n=="SEQUENCE" && xs.len()==2))
    {
        rendered[1..rendered.len() - 1].to_owned()
    } else {
        rendered
    }
}
fn compact_block(b: &[Stmt]) -> String {
    format!(
        "[{}]",
        b.iter().map(compact_stmt).collect::<Vec<_>>().join(" ")
    )
}
fn compact_stmt(s: &Stmt) -> String {
    let e = |v: &Expr| ex(v, false);
    let body = match &s.kind {
        StmtKind::Declare {
            name,
            ty,
            constant,
            value,
        } => format!(
            "{} {} {}",
            if *constant { "k" } else { "d" },
            bind(&Param {
                name: name.clone(),
                ty: *ty,
                default: None
            }),
            e(value)
        ),
        StmtKind::Assign { name, value } => format!("s {name} {}", e(value)),
        StmtKind::SetPath { name, path, value } => format!(
            "x {name} [{}] {}",
            path.iter().map(e).collect::<Vec<_>>().join(" "),
            e(value)
        ),
        StmtKind::Assert { condition, message } => {
            if let Some(m) = message {
                format!("a {} {}", e(condition), e(m))
            } else {
                format!("a {}", e(condition))
            }
        }
        StmtKind::Fail(v) => format!("z {}", e(v)),
        StmtKind::Choose {
            value,
            cases,
            otherwise,
        } => format!(
            "h {} [{}] {}",
            e(value),
            cases
                .iter()
                .map(|(test, body)| format!("({} {})", e(test), compact_block(body)))
                .collect::<Vec<_>>()
                .join(" "),
            compact_block(otherwise)
        ),
        StmtKind::Update { name, op: o, value } => {
            format!("u {name} {} {}", op(*o, false), e(value))
        }
        StmtKind::Print(xs) => format!("p {}", xs.iter().map(e).collect::<Vec<_>>().join(" ")),
        StmtKind::Evaluate(v) => format!("e {}", e(v)),
        StmtKind::If {
            condition,
            then_body,
            else_body,
        } => format!(
            "i {} {} {}",
            e(condition),
            compact_block(then_body),
            compact_block(else_body)
        ),
        StmtKind::While { condition, body } => {
            format!("w {} {}", e(condition), compact_block(body))
        }
        StmtKind::Repeat { count, body } => format!("n {} {}", e(count), compact_block(body)),
        StmtKind::ForEach { name, items, body } => {
            format!("g {name} {} {}", e(items), compact_block(body))
        }
        StmtKind::Break => "b".into(),
        StmtKind::Continue => "c".into(),
        StmtKind::Return(None) => "r".into(),
        StmtKind::Return(Some(v)) => format!("r {}", e(v)),
    };
    format!("({} {body})", s.line)
}
fn typed(n: &str, t: Type) -> String {
    if t == Type::Any {
        n.to_owned()
    } else {
        format!("{n} as {t}")
    }
}
fn render(p: &Program, next: usize) -> String {
    let mut out = format!("Program {} # @alpha-next {next}\n", quote(&p.name));
    for import in &p.imports {
        writeln!(
            out,
            "Import {} # @id {}",
            quote(&import.module),
            import.line
        )
        .unwrap();
    }
    for f in &p.functions {
        let mut head = format!("Function {}", f.name);
        if !f.params.is_empty() {
            write!(
                head,
                " with {}",
                f.params
                    .iter()
                    .map(|p| {
                        let mut param = typed(&p.name, p.ty);
                        if let Some(v) = &p.default {
                            write!(
                                param,
                                " default {}",
                                ex(
                                    &Expr {
                                        kind: ExprKind::Literal(v.clone()),
                                        line: f.line
                                    },
                                    true
                                )
                            )
                            .unwrap();
                        }
                        param
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            )
            .unwrap()
        }
        if f.returns != Type::Any {
            write!(head, " returns {}", f.returns).unwrap()
        }
        writeln!(out, "{head} # @id {}", f.line).unwrap();
        render_block(&f.body, 1, &mut out);
    }
    render_block(&p.body, 0, &mut out);
    out
}
fn render_block(b: &[Stmt], depth: usize, out: &mut String) {
    let indent = "    ".repeat(depth);
    let e = human_expr;
    for s in b {
        let head = match &s.kind {
            StmtKind::Declare {
                name,
                ty,
                constant,
                value,
            } => format!(
                "{} {} is {}",
                if *constant { "Constant" } else { "Let" },
                typed(name, *ty),
                e(value)
            ),
            StmtKind::Assign { name, value } => format!("Set {name} to {}", e(value)),
            StmtKind::SetPath { name, path, value } => format!(
                "Set {name}{} to {}",
                path.iter()
                    .map(|p| format!("[{}]", e(p)))
                    .collect::<String>(),
                e(value)
            ),
            StmtKind::Assert { condition, message } => {
                if let Some(m) = message {
                    format!("Assert {}, {}", e(condition), e(m))
                } else {
                    format!("Assert {}", e(condition))
                }
            }
            StmtKind::Fail(v) => format!("Fail {}", e(v)),
            StmtKind::Choose { value, .. } => format!("Choose {}", e(value)),
            StmtKind::Update { name, op, value } => {
                if *op == Binary::Add {
                    format!("Add {} to {name}", e(value))
                } else {
                    format!("Subtract {} from {name}", e(value))
                }
            }
            StmtKind::Print(xs) => {
                format!("Show {}", xs.iter().map(e).collect::<Vec<_>>().join(", "))
            }
            StmtKind::Evaluate(v) => match &v.kind {
                ExprKind::Call(n, xs) => format!(
                    "Call {n}({})",
                    xs.iter().map(e).collect::<Vec<_>>().join(", ")
                ),
                _ => unreachable!(),
            },
            StmtKind::If { condition, .. } => format!("If {}", e(condition)),
            StmtKind::While { condition, .. } => format!("While {}", e(condition)),
            StmtKind::Repeat { count, .. } => format!("Repeat {} times", e(count)),
            StmtKind::ForEach { name, items, .. } => {
                if let ExprKind::Call(n, args) = &items.kind {
                    if let ("SPAN", [a, b, step]) = (n.as_str(), args.as_slice()) {
                        format!("For {name} from {} to {} step {}", e(a), e(b), e(step))
                    } else {
                        format!("For each {name} in {}", e(items))
                    }
                } else {
                    format!("For each {name} in {}", e(items))
                }
            }
            StmtKind::Break => "Break".into(),
            StmtKind::Continue => "Continue".into(),
            StmtKind::Return(None) => "Return".into(),
            StmtKind::Return(Some(v)) => format!("Return {}", e(v)),
        };
        writeln!(out, "{indent}{head} # @id {}", s.line).unwrap();
        match &s.kind {
            StmtKind::If {
                then_body,
                else_body,
                ..
            } => {
                render_block(then_body, depth + 1, out);
                if !else_body.is_empty() {
                    writeln!(out, "{indent}Otherwise").unwrap();
                    render_block(else_body, depth + 1, out)
                }
            }
            StmtKind::Choose {
                cases, otherwise, ..
            } => {
                for (test, body) in cases {
                    writeln!(out, "{indent}    When {}", e(test)).unwrap();
                    render_block(body, depth + 2, out);
                }
                if !otherwise.is_empty() {
                    writeln!(out, "{indent}    Otherwise").unwrap();
                    render_block(otherwise, depth + 2, out);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::ForEach { body, .. }
            | StmtKind::Repeat { body, .. } => render_block(body, depth + 1, out),
            _ => {}
        }
    }
}
