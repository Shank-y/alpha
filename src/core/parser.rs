use super::{
    ast::{Binary, Expr, ExprKind, Param, Stmt, StmtKind, Unary},
    lexer::{self, Line, Token},
    value::{Type, Value},
};
use crate::{
    semantics::Keyword::{self as K, *},
    Diagnostic,
};

fn key(t: Option<&Token>) -> Option<K> {
    t.and_then(Token::key)
}
fn data_type(k: K) -> Option<Type> {
    Some(match k {
        Any => Type::Any,
        Integer => Type::Integer,
        Number => Type::Number,
        Text => Type::Text,
        Boolean => Type::Boolean,
        List => Type::List,
        Map => Type::Map,
        Nothing => Type::Nothing,
        _ => return None,
    })
}
struct Cursor<'a> {
    tokens: &'a [Token],
    i: usize,
    line: usize,
    nodes: usize,
}
impl<'a> Cursor<'a> {
    fn new(tokens: &'a [Token], line: usize) -> Self {
        Self {
            tokens,
            i: 0,
            line,
            nodes: 0,
        }
    }
    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.i)
    }
    fn at(&self, n: usize) -> Option<K> {
        key(self.tokens.get(self.i + n))
    }
    fn next(&mut self) -> Option<&'a Token> {
        let t = self.peek()?;
        self.i += 1;
        Some(t)
    }
    fn take(&mut self, t: &Token) -> bool {
        if self.peek() == Some(t) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn word(&mut self, k: K) -> bool {
        if self.at(0) == Some(k) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn err(&self, s: impl Into<String>) -> Diagnostic {
        Diagnostic::new(self.line, s)
    }
    fn expect(&mut self, t: &Token, msg: &str) -> Result<(), Diagnostic> {
        if self.take(t) {
            Ok(())
        } else {
            Err(self.err(msg))
        }
    }
    fn finish(&self) -> Result<(), Diagnostic> {
        if let Some(t) = self.peek() {
            Err(self.err(format!("unexpected token {}", t.describe())))
        } else {
            Ok(())
        }
    }
    fn name(&mut self) -> Result<String, Diagnostic> {
        self.next()
            .and_then(Token::name)
            .map(str::to_owned)
            .ok_or_else(|| self.err("expected an identifier (not a reserved core keyword)"))
    }
    fn callable(&mut self) -> Result<String, Diagnostic> {
        let t = self
            .next()
            .ok_or_else(|| self.err("expected function name"))?;
        if let Some(name) = t.name() {
            return Ok(name.to_owned());
        }
        if let Some(k) = t.key() {
            if k.category() == "core builtin" || matches!(k, Integer | Number | Text) {
                return Ok(k.spelling().to_owned());
            }
        }
        Err(self.err("expected function name"))
    }
    fn ty(&mut self) -> Result<Type, Diagnostic> {
        self.next()
            .and_then(Token::key)
            .and_then(data_type)
            .ok_or_else(|| {
                self.err("expected type INTEGER, NUMBER, TEXT, BOOLEAN, LIST, MAP, NOTHING or ANY")
            })
    }
    fn binding(&mut self) -> Result<(), Diagnostic> {
        if self.take(&Token::Assign) || self.word(Be) || self.word(To) || self.word(Is) {
            Ok(())
        } else {
            Err(self.err("expected =, BE, TO or IS before value"))
        }
    }
    fn node(&mut self, kind: ExprKind) -> Result<Expr, Diagnostic> {
        self.nodes += 1;
        if self.nodes > 256 {
            return Err(self.err("expression is too complex (maximum 256 nodes per line)"));
        }
        Ok(Expr {
            kind,
            line: self.line,
        })
    }
    fn path_item(&mut self, depth: usize) -> Result<Option<Expr>, Diagnostic> {
        if self.take(&Token::LBracket) {
            let idx = self.expression(0, depth + 1)?;
            self.expect(&Token::RBracket, "expected ]")?;
            Ok(Some(idx))
        } else if self.take(&Token::Dot) {
            let field = match self.next() {
                Some(Token::Ident(n)) => n.to_ascii_lowercase(),
                Some(Token::Word(k)) => k.spelling().to_ascii_lowercase(),
                _ => return Err(self.err("expected a field name after .")),
            };
            Ok(Some(self.node(ExprKind::Literal(Value::text(field)))?))
        } else {
            Ok(None)
        }
    }
    fn path(&mut self) -> Result<Vec<Expr>, Diagnostic> {
        let mut path = Vec::new();
        while let Some(idx) = self.path_item(0)? {
            path.push(idx);
            if path.len() > 64 {
                return Err(self.err("maximum update path length is 64"));
            }
        }
        Ok(path)
    }
    fn expression(&mut self, min: u8, depth: usize) -> Result<Expr, Diagnostic> {
        if depth > 64 {
            return Err(self.err("maximum expression nesting exceeded"));
        }
        let mut lhs = self.prefix(depth)?;
        loop {
            if let Some(idx) = self.path_item(depth)? {
                lhs = self.node(ExprKind::Index(Box::new(lhs), Box::new(idx)))?;
                continue;
            }
            let Some((op, prec, count)) = self.infix() else {
                break;
            };
            if prec < min {
                break;
            }
            self.i += count;
            let rhs = self.expression(
                if op == Binary::Coalesce {
                    prec
                } else {
                    prec + 1
                },
                depth + 1,
            )?;
            lhs = self.node(ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)))?;
        }
        Ok(lhs)
    }
    fn prefix(&mut self, depth: usize) -> Result<Expr, Diagnostic> {
        let t = self
            .next()
            .ok_or_else(|| self.err("expected an expression"))?
            .clone();
        let kind = match t {
            Token::Integer(n) => ExprKind::Literal(Value::Integer(n)),
            Token::Decimal(n) => ExprKind::Literal(Value::Decimal(n)),
            Token::Literal(s) => ExprKind::Literal(Value::text(s)),
            Token::Word(True) => ExprKind::Literal(Value::Boolean(true)),
            Token::Word(False) => ExprKind::Literal(Value::Boolean(false)),
            Token::Word(Nothing) => ExprKind::Literal(Value::Nothing),
            Token::Minus | Token::Word(Minus) => {
                if self.take(&Token::MinMagnitude) {
                    ExprKind::Literal(Value::Integer(i64::MIN))
                } else {
                    ExprKind::Unary(Unary::Negate, Box::new(self.expression(6, depth + 1)?))
                }
            }
            Token::MinMagnitude => {
                return Err(self.err("integer literal exceeds signed 64-bit range"))
            }
            Token::Not | Token::Word(Not) => {
                ExprKind::Unary(Unary::Not, Box::new(self.expression(3, depth + 1)?))
            }
            Token::LParen => {
                let e = self.expression(0, depth + 1)?;
                self.expect(&Token::RParen, "expected )")?;
                return Ok(e);
            }
            Token::LBracket => ExprKind::List(self.delimited(Token::RBracket, depth + 1)?),
            Token::LBrace => {
                let mut entries = Vec::new();
                if !self.take(&Token::RBrace) {
                    loop {
                        let key = self.expression(0, depth + 1)?;
                        self.expect(&Token::Colon, "expected : between map key and value")?;
                        let value = self.expression(0, depth + 1)?;
                        entries.push((key, value));
                        if self.take(&Token::RBrace) {
                            break;
                        }
                        self.expect(&Token::Comma, "expected , or } in map")?;
                        if self.take(&Token::RBrace) {
                            break;
                        }
                    }
                }
                ExprKind::Map(entries)
            }
            Token::Word(Numbers) if self.at(0) == Some(From) => {
                if !self.word(From) {
                    return Err(self.err("expected NUMBERS FROM start TO end"));
                }
                let start = self.expression(0, depth + 1)?;
                if !self.word(To) {
                    return Err(self.err("expected TO after range start"));
                }
                let end = self.expression(6, depth + 1)?;
                ExprKind::Call("SEQUENCE".into(), vec![start, end])
            }
            Token::Word(Call) => {
                let name = self.callable()?;
                let args = if self.take(&Token::LParen) {
                    self.delimited(Token::RParen, depth + 1)?
                } else if self.word(With) {
                    self.arguments(depth + 1)?
                } else {
                    vec![]
                };
                ExprKind::Call(name, args)
            }
            other => {
                if let Some(name) = other.name() {
                    let name = name.to_owned();
                    if self.take(&Token::LParen) {
                        ExprKind::Call(name, self.delimited(Token::RParen, depth + 1)?)
                    } else if super::ir::Builtin::named(&name).is_some() && self.word(Of) {
                        ExprKind::Call(name, vec![self.expression(6, depth + 1)?])
                    } else {
                        ExprKind::Name(name)
                    }
                } else if other.key().is_some_and(|k| {
                    k.category() == "core builtin" || matches!(k, Integer | Number | Text)
                }) {
                    let name = other.key().unwrap().spelling().to_owned();
                    if self.word(Of) {
                        ExprKind::Call(name, vec![self.expression(6, depth + 1)?])
                    } else {
                        self.expect(&Token::LParen, "expected ( or OF after builtin name")?;
                        ExprKind::Call(name, self.delimited(Token::RParen, depth + 1)?)
                    }
                } else {
                    return Err(self.err(format!("unexpected {} in expression", other.describe())));
                }
            }
        };
        self.node(kind)
    }
    fn arguments(&mut self, depth: usize) -> Result<Vec<Expr>, Diagnostic> {
        let mut args = vec![self.expression(0, depth + 1)?];
        while self.take(&Token::Comma) {
            args.push(self.expression(0, depth + 1)?);
        }
        Ok(args)
    }
    fn delimited(&mut self, end: Token, depth: usize) -> Result<Vec<Expr>, Diagnostic> {
        if self.take(&end) {
            return Ok(vec![]);
        }
        let mut args = Vec::new();
        loop {
            args.push(self.expression(0, depth + 1)?);
            if self.take(&end) {
                break;
            }
            self.expect(&Token::Comma, "expected closing delimiter or comma")?;
            if self.take(&end) {
                break;
            }
        }
        Ok(args)
    }
    fn infix(&self) -> Option<(Binary, u8, usize)> {
        let t = self.peek()?;
        let result = match t {
            Token::Coalesce => (Binary::Coalesce, 0, 1),
            Token::Word(Or) if self.at(1) == Some(Default) => (Binary::Coalesce, 0, 2),
            Token::Word(In) => (Binary::In, 3, 1),
            Token::Or | Token::Word(Or) => (Binary::Or, 1, 1),
            Token::And | Token::Word(And) => (Binary::And, 2, 1),
            Token::Eq => (Binary::Equal, 3, 1),
            Token::Word(Equals) => (Binary::Equal, 3, 1 + usize::from(self.at(1) == Some(To))),
            Token::Ne => (Binary::NotEqual, 3, 1),
            Token::Gt | Token::Word(Above) => (Binary::Greater, 3, 1),
            Token::Lt | Token::Word(Below) => (Binary::Less, 3, 1),
            Token::Ge => (Binary::GreaterEqual, 3, 1),
            Token::Le => (Binary::LessEqual, 3, 1),
            Token::Word(K::Equal) => (Binary::Equal, 3, 1 + usize::from(self.at(1) == Some(To))),
            Token::Word(Greater) if self.at(1) == Some(Than) => (Binary::Greater, 3, 2),
            Token::Word(Less) if self.at(1) == Some(Than) => (Binary::Less, 3, 2),
            Token::Word(At) if self.at(1) == Some(Least) => (Binary::GreaterEqual, 3, 2),
            Token::Word(At) if self.at(1) == Some(Most) => (Binary::LessEqual, 3, 2),
            Token::Word(Is) => {
                let (op, n) = match (self.at(1), self.at(2)) {
                    (Some(Not), Some(K::Equal)) => {
                        (Binary::NotEqual, 3 + usize::from(self.at(3) == Some(To)))
                    }
                    (Some(Not), _) => (Binary::NotEqual, 2),
                    (Some(Above), _) => (Binary::Greater, 2),
                    (Some(Below), _) => (Binary::Less, 2),
                    (Some(Greater), Some(Than)) => (Binary::Greater, 3),
                    (Some(Less), Some(Than)) => (Binary::Less, 3),
                    (Some(At), Some(Least)) => (Binary::GreaterEqual, 3),
                    (Some(At), Some(Most)) => (Binary::LessEqual, 3),
                    (Some(K::Equal), _) => (Binary::Equal, 2 + usize::from(self.at(2) == Some(To))),
                    _ => (Binary::Equal, 1),
                };
                (op, 3, n)
            }
            Token::Plus | Token::Word(Plus) => (Binary::Add, 4, 1),
            Token::Minus | Token::Word(Minus) => (Binary::Subtract, 4, 1),
            Token::Star | Token::Word(Times) => (Binary::Multiply, 5, 1),
            Token::Word(Multiply) if self.at(1) == Some(By) => (Binary::Multiply, 5, 2),
            Token::Slash => (Binary::Divide, 5, 1),
            Token::Word(Divided | Divide) if self.at(1) == Some(By) => (Binary::Divide, 5, 2),
            Token::Percent | Token::Word(Modulo) => (Binary::Modulo, 5, 1),
            _ => return None,
        };
        Some(result)
    }
}
fn expr(tokens: &[Token], line: usize) -> Result<Expr, Diagnostic> {
    let mut c = Cursor::new(tokens, line);
    let e = c.expression(0, 0)?;
    c.finish()?;
    Ok(e)
}
fn exprs(tokens: &[Token], line: usize) -> Result<Vec<Expr>, Diagnostic> {
    let mut c = Cursor::new(tokens, line);
    let e = c.arguments(0)?;
    c.finish()?;
    Ok(e)
}
struct Parser {
    lines: Vec<Line>,
    i: usize,
}
impl Parser {
    fn body(&mut self, parent: usize, line: usize, depth: usize) -> Result<Vec<Stmt>, Diagnostic> {
        if depth > 64 {
            return Err(Diagnostic::new(line, "maximum block nesting exceeded"));
        }
        let level = self
            .lines
            .get(self.i)
            .filter(|l| l.indent > parent)
            .map(|l| l.indent)
            .ok_or_else(|| Diagnostic::new(line, "expected indented block"))?;
        self.block(level, depth)
    }
    fn block(&mut self, level: usize, depth: usize) -> Result<Vec<Stmt>, Diagnostic> {
        let mut result = Vec::new();
        while let Some(line) = self.lines.get(self.i).cloned() {
            if line.indent < level {
                break;
            }
            if line.indent > level {
                return Err(Diagnostic::new(line.number, "unexpected indentation"));
            }
            self.i += 1;
            result.push(self.statement(&line, depth)?);
        }
        Ok(result)
    }
    fn conditional(
        &mut self,
        line: &Line,
        tokens: &[Token],
        depth: usize,
    ) -> Result<StmtKind, Diagnostic> {
        if depth > 64 {
            return Err(Diagnostic::new(
                line.number,
                "maximum conditional nesting exceeded",
            ));
        }
        // Inline actions and indented branches share the same ELSE handling.
        let mut nesting = 0usize;
        let mut inline = None;
        for (pos, t) in tokens.iter().enumerate() {
            match t {
                Token::LParen | Token::LBracket | Token::LBrace => nesting += 1,
                Token::RParen | Token::RBracket | Token::RBrace => {
                    nesting = nesting.saturating_sub(1)
                }
                _ if nesting == 0
                    && pos > 0
                    && tokens.get(pos - 1) != Some(&Token::Dot)
                    && matches!(
                        t.key(),
                        Some(
                            Return
                                | Show
                                | Print
                                | Display
                                | Set
                                | Add
                                | Subtract
                                | Break
                                | Continue
                                | Assert
                                | Fail
                        )
                    ) =>
                {
                    inline = Some(pos);
                    break;
                }
                _ => {}
            }
        }
        let (condition, then_body) = if let Some(pos) = inline.filter(|&p| p > 0) {
            let end = if key(tokens.get(pos - 1)) == Some(Then) {
                pos - 1
            } else {
                pos
            };
            let condition = expr(&tokens[..end], line.number)?;
            let instruction = Line {
                number: line.number,
                indent: line.indent,
                tokens: tokens[pos..].to_vec(),
            };
            (condition, vec![self.statement(&instruction, depth + 1)?])
        } else {
            let tokens = if key(tokens.last()) == Some(Then) {
                &tokens[..tokens.len() - 1]
            } else {
                tokens
            };
            (
                expr(tokens, line.number)?,
                self.body(line.indent, line.number, depth + 1)?,
            )
        };
        let mut else_body = vec![];
        if let Some(next) = self.lines.get(self.i).cloned() {
            if next.indent == line.indent
                && matches!(key(next.tokens.first()), Some(Else | Otherwise))
            {
                self.i += 1;
                if key(next.tokens.get(1)) == Some(If) {
                    let kind = self.conditional(&next, &next.tokens[2..], depth + 1)?;
                    else_body.push(Stmt {
                        kind,
                        line: next.number,
                    });
                } else {
                    if next.tokens.len() != 1 {
                        return Err(Diagnostic::new(
                            next.number,
                            "expected ELSE, OTHERWISE or ELSE IF condition",
                        ));
                    }
                    else_body = self.body(next.indent, next.number, depth + 1)?;
                }
            }
        }
        Ok(StmtKind::If {
            condition,
            then_body,
            else_body,
        })
    }
    fn choose(&mut self, l: &Line, tokens: &[Token], depth: usize) -> Result<StmtKind, Diagnostic> {
        if depth >= 64 {
            return Err(Diagnostic::new(l.number, "maximum block nesting exceeded"));
        }
        let value = expr(tokens, l.number)?;
        let level = self
            .lines
            .get(self.i)
            .filter(|line| line.indent > l.indent)
            .map(|line| line.indent)
            .ok_or_else(|| Diagnostic::new(l.number, "CHOOSE needs indented WHEN branches"))?;
        let mut cases = Vec::new();
        let mut otherwise = Vec::new();
        while let Some(branch) = self.lines.get(self.i).cloned() {
            if branch.indent < level {
                break;
            }
            if branch.indent != level {
                return Err(Diagnostic::new(
                    branch.number,
                    "unexpected CHOOSE indentation",
                ));
            }
            self.i += 1;
            match key(branch.tokens.first()) {
                Some(When) if otherwise.is_empty() => {
                    if cases.len() >= 256 {
                        return Err(Diagnostic::new(branch.number, "too many WHEN branches"));
                    }
                    let test = expr(&branch.tokens[1..], branch.number)?;
                    cases.push((test, self.body(level, branch.number, depth + 1)?));
                }
                Some(Otherwise) if otherwise.is_empty() && branch.tokens.len() == 1 => {
                    otherwise = self.body(level, branch.number, depth + 1)?;
                }
                _ => {
                    return Err(Diagnostic::new(
                        branch.number,
                        "expected WHEN expression or final OTHERWISE",
                    ))
                }
            }
        }
        if cases.is_empty() {
            return Err(Diagnostic::new(
                l.number,
                "CHOOSE needs at least one WHEN branch",
            ));
        }
        Ok(StmtKind::Choose {
            value,
            cases,
            otherwise,
        })
    }
    fn statement(&mut self, l: &Line, depth: usize) -> Result<Stmt, Diagnostic> {
        let line = l.number;
        let head = key(l.tokens.first());
        let mut c = Cursor::new(&l.tokens[1..], line);
        let err = |s: &str| Diagnostic::new(line, s);
        let kind = match head {
            Some(Let | Variable | Constant) => {
                let name = c.name()?;
                let ty = if c.word(As) { c.ty()? } else { Type::Any };
                c.binding()?;
                StmtKind::Declare {
                    name,
                    ty,
                    constant: head == Some(Constant),
                    value: expr(&c.tokens[c.i..], line)?,
                }
            }
            Some(k) if data_type(k).is_some() => {
                let ty = data_type(k).unwrap();
                let name = c.name()?;
                c.binding()?;
                StmtKind::Declare {
                    name,
                    ty,
                    constant: false,
                    value: expr(&c.tokens[c.i..], line)?,
                }
            }
            Some(Set) => {
                let name = c.name()?;
                let path = c.path()?;
                c.binding()?;
                let value = expr(&c.tokens[c.i..], line)?;
                if path.is_empty() {
                    StmtKind::Assign { name, value }
                } else {
                    StmtKind::SetPath { name, path, value }
                }
            }
            Some(Add | Subtract) => {
                let relation = if head == Some(Add) { To } else { From };
                if c.tokens.len() < 3 || key(c.tokens.get(c.tokens.len() - 2)) != Some(relation) {
                    return Err(err(
                        "expected ADD expression TO name or SUBTRACT expression FROM name",
                    ));
                }
                let end = c.tokens.len() - 2;
                let name = c.tokens[end + 1]
                    .name()
                    .ok_or_else(|| err("expected assignment target"))?
                    .to_owned();
                StmtKind::Update {
                    name,
                    op: if head == Some(Add) {
                        Binary::Add
                    } else {
                        Binary::Subtract
                    },
                    value: expr(&c.tokens[..end], line)?,
                }
            }
            Some(Print | Show | Display) => StmtKind::Print(exprs(c.tokens, line)?),
            Some(If) => self.conditional(l, c.tokens, depth)?,
            Some(Choose) => self.choose(l, c.tokens, depth)?,
            Some(Assert) => {
                let condition = c.expression(0, 0)?;
                let message = if c.take(&Token::Comma) {
                    Some(c.expression(0, 0)?)
                } else {
                    None
                };
                c.finish()?;
                StmtKind::Assert { condition, message }
            }
            Some(Fail) => StmtKind::Fail(expr(c.tokens, line)?),
            Some(While) => {
                let condition = expr(c.tokens, line)?;
                let body = self.body(l.indent, line, depth + 1)?;
                StmtKind::While { condition, body }
            }
            Some(Repeat) => {
                let args = if key(c.tokens.last()) == Some(Times) {
                    &c.tokens[..c.tokens.len() - 1]
                } else {
                    c.tokens
                };
                let count = expr(args, line)?;
                let body = self.body(l.indent, line, depth + 1)?;
                StmtKind::Repeat { count, body }
            }
            Some(For) => {
                let each = c.word(Each);
                let name = c.name()?;
                let items = if each {
                    if !c.word(In) {
                        return Err(err("expected IN after loop variable"));
                    }
                    expr(&c.tokens[c.i..], line)?
                } else {
                    if !c.word(From) {
                        return Err(err("expected FOR name FROM start TO end [STEP amount]"));
                    }
                    let start = c.expression(0, 0)?;
                    if !c.word(To) {
                        return Err(err("expected TO after range start"));
                    }
                    let end = c.expression(0, 0)?;
                    let step = if c.word(Step) {
                        c.expression(0, 0)?
                    } else {
                        Expr {
                            kind: ExprKind::Literal(Value::Integer(1)),
                            line,
                        }
                    };
                    c.finish()?;
                    Expr {
                        kind: ExprKind::Call("SPAN".into(), vec![start, end, step]),
                        line,
                    }
                };
                let body = self.body(l.indent, line, depth + 1)?;
                StmtKind::ForEach { name, items, body }
            }
            Some(Break | Continue) => {
                c.finish()?;
                if head == Some(Break) {
                    StmtKind::Break
                } else {
                    StmtKind::Continue
                }
            }
            Some(Return) => {
                if c.tokens.is_empty() {
                    StmtKind::Return(None)
                } else {
                    StmtKind::Return(Some(expr(c.tokens, line)?))
                }
            }
            Some(Call) => StmtKind::Evaluate(expr(&l.tokens, line)?),
            Some(Function | Program) => {
                return Err(err("FUNCTION and PROGRAM declarations are top-level only"))
            }
            Some(Else | Otherwise) => {
                return Err(err(
                    "ELSE or OTHERWISE requires a preceding IF at the same indentation",
                ))
            }
            _ if l.tokens.first().and_then(Token::name).is_some()
                && l.tokens.get(1) == Some(&Token::Assign) =>
            {
                let name = l.tokens[0].name().unwrap().to_owned();
                StmtKind::Assign {
                    name,
                    value: expr(&l.tokens[2..], line)?,
                }
            }
            _ => {
                return Err(Diagnostic::new(
                    line,
                    format!(
                        "unknown or misplaced instruction {}",
                        l.tokens[0].describe()
                    ),
                ))
            }
        };
        Ok(Stmt { kind, line })
    }
    fn function(&mut self, l: &Line) -> Result<super::ast::Function, Diagnostic> {
        let mut c = Cursor::new(&l.tokens[1..], l.number);
        let name = c.name()?;
        let parenthesized = c.take(&Token::LParen);
        let with = !parenthesized && c.word(With);
        let mut params = Vec::new();
        if parenthesized || with {
            let empty = parenthesized && c.take(&Token::RParen);
            if !empty {
                loop {
                    let name = c.name()?;
                    let ty = if c.word(As) { c.ty()? } else { Type::Any };
                    if params.len() >= 64 {
                        return Err(c.err("maximum 64 function parameters"));
                    }
                    let default = if c.word(Default) {
                        let e = c.expression(0, 0)?;
                        let ExprKind::Literal(v) = e.kind else {
                            return Err(c.err("default parameter must be a scalar literal"));
                        };
                        if !ty.accepts(&v) {
                            return Err(c.err("default parameter type mismatch"));
                        }
                        Some(v)
                    } else {
                        None
                    };
                    if default.is_none() && params.iter().any(|p: &Param| p.default.is_some()) {
                        return Err(c.err("required parameter cannot follow a default"));
                    }
                    params.push(Param { name, ty, default });
                    if !c.take(&Token::Comma) {
                        break;
                    }
                }
                if parenthesized {
                    c.expect(&Token::RParen, "expected ) after function parameters")?;
                }
            }
        }
        let returns = if c.word(Returns) { c.ty()? } else { Type::Any };
        c.finish()?;
        let body = self.body(l.indent, l.number, 1)?;
        Ok(super::ast::Function {
            name,
            params,
            returns,
            body,
            line: l.number,
        })
    }
}
pub fn parse(source: &str) -> Result<super::ast::Program, Diagnostic> {
    let mut p = Parser {
        lines: lexer::lex(source)?,
        i: 0,
    };
    let mut program = super::ast::Program {
        name: "Untitled".to_owned(),
        imports: vec![],
        body: vec![],
        functions: vec![],
    };
    let mut has_program = false;
    let mut started = false;
    while let Some(l) = p.lines.get(p.i).cloned() {
        if l.indent != 0 {
            return Err(Diagnostic::new(
                l.number,
                "unexpected indentation at program level",
            ));
        }
        p.i += 1;
        match key(l.tokens.first()) {
            Some(Program) => {
                if has_program || started || !program.imports.is_empty() {
                    return Err(Diagnostic::new(
                        l.number,
                        "PROGRAM must appear once before other declarations",
                    ));
                }
                let mut c = Cursor::new(&l.tokens[1..], l.number);
                c.word(Name);
                program.name = match c.next() {
                    Some(Token::Literal(s)) => s.clone(),
                    Some(t) => t
                        .name()
                        .map(str::to_owned)
                        .ok_or_else(|| c.err("expected program name"))?,
                    None => return Err(c.err("expected program name")),
                };
                c.finish()?;
                has_program = true;
            }
            Some(Function) => {
                started = true;
                program.functions.push(p.function(&l)?);
            }
            Some(Import) if matches!(l.tokens.get(1), Some(Token::Literal(_))) => {
                if started {
                    return Err(Diagnostic::new(
                        l.number,
                        "IMPORT must precede functions and statements",
                    ));
                }
                let [_, Token::Literal(module)] = l.tokens.as_slice() else {
                    return Err(Diagnostic::new(
                        l.number,
                        "IMPORT expects exactly one quoted module name",
                    ));
                };
                program.imports.push(super::ast::Import {
                    module: module.clone(),
                    line: l.number,
                });
            }
            _ => {
                started = true;
                program.body.push(p.statement(&l, 0)?);
            }
        }
    }
    Ok(program)
}
