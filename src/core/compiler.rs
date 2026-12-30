use super::{
    ast::{Binary, Expr, ExprKind, Param, Stmt, StmtKind, Unary},
    ir::{self, Builtin, Callable, Function, Instruction, Op, Slot},
    value::{Type, Value},
};
use crate::Diagnostic;
use std::collections::HashMap;
type Signatures = HashMap<String, (usize, Vec<Param>, Type)>;
// Infer the broad existing type from an explicit literal schema; leave
// dynamic or differently typed union schemas as ANY, and always check the value.
fn schema_type(e: &Expr) -> Type {
    match &e.kind {
        ExprKind::Literal(Value::Text(t)) => match t.to_ascii_uppercase().as_str() {
            "INTEGER" => Type::Integer,
            "NUMBER" => Type::Number,
            "TEXT" => Type::Text,
            "BOOLEAN" => Type::Boolean,
            "LIST" => Type::List,
            "MAP" => Type::Map,
            "NOTHING" => Type::Nothing,
            _ => Type::Any,
        },
        ExprKind::Map(pairs) => {
            let key = |name: &str| {
                pairs.iter().any(|(k,_)|matches!(&k.kind,ExprKind::Literal(Value::Text(t)) if t.as_ref()==name))
            };
            if key("list") {
                Type::List
            } else if key("map") || key("record") {
                Type::Map
            } else {
                Type::Any
            }
        }
        _ => Type::Any,
    }
}

#[derive(Default)]
struct LoopJumps {
    breaks: Vec<usize>,
    continues: Vec<usize>,
}
struct Compiler<'a> {
    signatures: &'a Signatures,
    func: Function,
    scopes: Vec<HashMap<String, usize>>,
    loops: Vec<LoopJumps>,
}
impl<'a> Compiler<'a> {
    fn new(signatures: &'a Signatures, name: String, returns: Type) -> Self {
        Self {
            signatures,
            func: Function {
                name,
                params: 0,
                returns,
                slots: vec![],
                code: vec![],
            },
            scopes: vec![HashMap::new()],
            loops: vec![],
        }
    }
    fn emit(&mut self, op: Op, line: usize) -> usize {
        let idx = self.func.code.len();
        self.func.code.push(Instruction { op, line });
        idx
    }
    fn pc(&self) -> usize {
        self.func.code.len()
    }
    fn patch(&mut self, at: usize, target: usize) {
        match &mut self.func.code[at].op {
            Op::Jump(n) | Op::JumpIfFalse(n) | Op::JumpIfTrue(n) => *n = target,
            _ => unreachable!("only jumps are patched"),
        }
    }
    fn slot(
        &mut self,
        name: String,
        ty: Type,
        constant: bool,
        line: usize,
        visible: bool,
    ) -> Result<usize, Diagnostic> {
        let scope = self.scopes.last_mut().unwrap();
        if visible && scope.contains_key(&name) {
            return Err(Diagnostic::new(
                line,
                format!("duplicate variable {name} in this scope"),
            ));
        }
        if self.func.slots.len() >= 4096 {
            return Err(Diagnostic::new(
                line,
                "too many local bindings (maximum 4096 per function)",
            ));
        }
        let id = self.func.slots.len();
        self.func.slots.push(Slot {
            name: name.clone(),
            ty,
            constant,
        });
        if visible {
            scope.insert(name, id);
        }
        Ok(id)
    }
    fn hidden(&mut self, hint: &str, ty: Type, line: usize) -> Result<usize, Diagnostic> {
        self.slot(
            format!("${hint}_{}", self.func.slots.len()),
            ty,
            false,
            line,
            false,
        )
    }
    fn resolve(&self, name: &str, line: usize) -> Result<usize, Diagnostic> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.get(name).copied())
            .ok_or_else(|| Diagnostic::new(line, format!("unknown variable {name}")))
    }
    fn assignment_slot(&self, name: &str, line: usize) -> Result<usize, Diagnostic> {
        let id = self.resolve(name, line)?;
        if self.func.slots[id].constant {
            return Err(Diagnostic::new(
                line,
                format!("cannot assign to constant {name}"),
            ));
        }
        Ok(id)
    }
    fn known_type(&self, e: &Expr) -> Type {
        match &e.kind {
            ExprKind::Literal(v) => match v {
                Value::Integer(_) => Type::Integer,
                Value::Decimal(_) => Type::Number,
                Value::Text(_) => Type::Text,
                Value::Boolean(_) => Type::Boolean,
                Value::List(_) => Type::List,
                Value::Map(_) => Type::Map,
                Value::Nothing => Type::Nothing,
            },
            ExprKind::Name(n) => self
                .resolve(n, e.line)
                .map_or(Type::Any, |i| self.func.slots[i].ty),
            ExprKind::List(_) => Type::List,
            ExprKind::Map(_) => Type::Map,
            ExprKind::Unary(Unary::Not, _) => Type::Boolean,
            ExprKind::Unary(Unary::Negate, x) => match self.known_type(x) {
                t @ (Type::Integer | Type::Number) => t,
                _ => Type::Any,
            },
            ExprKind::Binary(op, l, r) => {
                let (a, b) = (self.known_type(l), self.known_type(r));
                match op {
                    Binary::Equal
                    | Binary::NotEqual
                    | Binary::Greater
                    | Binary::GreaterEqual
                    | Binary::Less
                    | Binary::LessEqual
                    | Binary::And
                    | Binary::Or
                    | Binary::In => Type::Boolean,
                    Binary::Coalesce if a == Type::Nothing => b,
                    Binary::Coalesce if a == b => a,
                    Binary::Divide => Type::Number,
                    Binary::Add
                        if a == b && matches!(a, Type::Text | Type::List | Type::Integer) =>
                    {
                        a
                    }
                    Binary::Subtract | Binary::Multiply | Binary::Modulo
                        if a == Type::Integer && b == Type::Integer =>
                    {
                        Type::Integer
                    }
                    Binary::Add | Binary::Subtract | Binary::Multiply | Binary::Modulo
                        if matches!(a, Type::Number | Type::Integer)
                            && matches!(b, Type::Number | Type::Integer) =>
                    {
                        Type::Number
                    }
                    _ => Type::Any,
                }
            }
            ExprKind::Index(a, _) if self.known_type(a) == Type::Text => Type::Text,
            ExprKind::Index(..) => Type::Any,
            ExprKind::Call(n, args) => {
                if let Some(b) = Builtin::named(n) {
                    match b {
                        Builtin::Length
                        | Builtin::Integer
                        | Builtin::Floor
                        | Builtin::Ceil
                        | Builtin::Round
                        | Builtin::Quotient => Type::Integer,
                        Builtin::Range
                        | Builtin::Sequence
                        | Builtin::Span
                        | Builtin::Append
                        | Builtin::Keys
                        | Builtin::Values
                        | Builtin::Sort
                        | Builtin::Split
                        | Builtin::Items => Type::List,
                        Builtin::Uppercase
                        | Builtin::Lowercase
                        | Builtin::Input
                        | Builtin::Text
                        | Builtin::Join
                        | Builtin::Trim
                        | Builtin::Replace
                        | Builtin::TypeOf => Type::Text,
                        Builtin::Sum
                        | Builtin::Product
                        | Builtin::Abs
                        | Builtin::Number
                        | Builtin::Power => Type::Number,
                        Builtin::Contains => Type::Boolean,
                        Builtin::Merge => Type::Map,
                        Builtin::Slice | Builtin::Reverse | Builtin::Remove => {
                            args.first().map_or(Type::Any, |a| self.known_type(a))
                        }
                        Builtin::Get | Builtin::Find => Type::Any,
                        Builtin::RequireSchema => args.get(1).map_or(Type::Any, schema_type),
                        Builtin::CheckSchema
                        | Builtin::ResultOk
                        | Builtin::ResultError
                        | Builtin::TryInvoke => Type::Map,
                        Builtin::FunctionRef => Type::Text,
                        Builtin::Invoke | Builtin::InvokeNamed => Type::Any,
                        Builtin::FileRead | Builtin::JsonStringify | Builtin::CsvStringify => {
                            Type::Text
                        }
                        Builtin::FileWrite
                        | Builtin::FileReplace
                        | Builtin::XlsxWrite
                        | Builtin::DbExecute
                        | Builtin::BinaryRead
                        | Builtin::Bitwise => Type::Integer,
                        Builtin::DateOp
                        | Builtin::DecimalOp
                        | Builtin::TensorOp
                        | Builtin::Stats
                        | Builtin::TableOp => Type::Any,
                        Builtin::Collide => Type::Boolean,
                        Builtin::MotionStep | Builtin::ProcessRun => Type::Map,
                        Builtin::ProcessPipeline => Type::List,
                        Builtin::TensorCreate
                        | Builtin::CsvPage
                        | Builtin::RegexPage
                        | Builtin::XlsxRead => Type::Map,
                        Builtin::BarChart => Type::Text,
                        Builtin::BytesEncode | Builtin::BinaryPack => Type::Map,
                        Builtin::BytesDecode | Builtin::RegexReplace => Type::Text,
                        Builtin::Graphemes | Builtin::RegexFind => Type::List,
                        Builtin::CsvParse | Builtin::DbQuery | Builtin::DbTransaction => Type::List,
                        Builtin::HttpGet
                        | Builtin::HttpPost
                        | Builtin::HttpPage
                        | Builtin::JobEnqueue => Type::Map,
                        Builtin::JobComplete | Builtin::JobRetry | Builtin::JobCancel => {
                            Type::Boolean
                        }
                        Builtin::JobClaim => Type::Any,
                        Builtin::JsonParse | Builtin::HostExtension => Type::Any,
                    }
                } else {
                    self.signatures.get(n).map_or(Type::Any, |(_, _, t)| *t)
                }
            }
        }
    }
    fn known_mismatch(&self, e: &Expr, expected: Type) -> bool {
        if expected == Type::Any {
            return false;
        }
        if let ExprKind::Literal(v) = &e.kind {
            return !expected.accepts(v);
        }
        let actual = self.known_type(e);
        actual != Type::Any
            && actual != expected
            && !matches!(
                (actual, expected),
                (Type::Number, Type::Integer) | (Type::Integer, Type::Number)
            )
    }
    fn check_annotation(&self, e: &Expr, expected: Type, label: &str) -> Result<(), Diagnostic> {
        if self.known_mismatch(e, expected) {
            return Err(Diagnostic::new(
                e.line,
                format!(
                    "{label} {expected}, got {} (statically known type mismatch)",
                    self.known_type(e)
                ),
            ));
        }
        Ok(())
    }
    fn expression(&mut self, e: &Expr) -> Result<(), Diagnostic> {
        let line = e.line;
        match &e.kind {
            ExprKind::Literal(v) => {
                self.emit(Op::Push(v.clone()), line);
            }
            ExprKind::Name(name) => {
                let id = self.resolve(name, line)?;
                self.emit(Op::Load(id), line);
            }
            ExprKind::List(items) => {
                for e in items {
                    self.expression(e)?;
                }
                self.emit(Op::MakeList(items.len()), line);
            }
            ExprKind::Map(entries) => {
                for (key, value) in entries {
                    self.expression(key)?;
                    self.expression(value)?;
                }
                self.emit(Op::MakeMap(entries.len()), line);
            }
            ExprKind::Binary(Binary::Coalesce, left, right) => {
                self.expression(left)?;
                self.emit(Op::Dup, line);
                self.emit(Op::Push(Value::Nothing), line);
                self.emit(Op::Binary(Binary::Equal), line);
                let present = self.emit(Op::JumpIfFalse(0), line);
                self.emit(Op::Pop, line);
                self.expression(right)?;
                self.patch(present, self.pc());
            }
            ExprKind::Unary(op, inner) => {
                self.expression(inner)?;
                self.emit(Op::Unary(*op), line);
            }
            ExprKind::Binary(Binary::And, l, r) | ExprKind::Binary(Binary::Or, l, r) => {
                let is_and = matches!(e.kind, ExprKind::Binary(Binary::And, _, _));
                self.expression(l)?;
                let short = self.emit(
                    if is_and {
                        Op::JumpIfFalse(0)
                    } else {
                        Op::JumpIfTrue(0)
                    },
                    line,
                );
                self.expression(r)?;
                self.emit(Op::AssertBoolean, line);
                let end = self.emit(Op::Jump(0), line);
                self.patch(short, self.pc());
                self.emit(Op::Push(Value::Boolean(!is_and)), line);
                self.patch(end, self.pc());
            }
            ExprKind::Binary(op, l, r) => {
                self.expression(l)?;
                self.expression(r)?;
                self.emit(Op::Binary(*op), line);
            }
            ExprKind::Index(items, index) => {
                self.expression(items)?;
                self.expression(index)?;
                self.emit(Op::Index, line);
            }
            ExprKind::Call(name, args) => {
                let (call, arity) = if let Some(b) = Builtin::named(name) {
                    (Callable::Builtin(b), b.arity())
                } else if let Some((id, params, _)) = self.signatures.get(name) {
                    (Callable::User(*id), params.len())
                } else {
                    return Err(Diagnostic::new(line, format!("unknown function {name}")));
                };
                let required = self.signatures.get(name).map_or(arity, |(_, params, _)| {
                    params.iter().filter(|p| p.default.is_none()).count()
                });
                if args.len() < required || args.len() > arity {
                    return Err(Diagnostic::new(
                        line,
                        format!(
                            "{name} expects {} argument(s), received {}",
                            if required == arity {
                                arity.to_string()
                            } else {
                                format!("{required} to {arity}")
                            },
                            args.len()
                        ),
                    ));
                }
                if let Some(signature) = Builtin::named(name).and_then(Builtin::host_signature) {
                    for (i, (a, ty)) in args.iter().zip(signature.parameters).enumerate() {
                        self.check_annotation(
                            a,
                            *ty,
                            &format!("argument {} of {name} expects", i + 1),
                        )?;
                    }
                }
                if let Some((_, params, _)) = self.signatures.get(name) {
                    for (a, param) in args.iter().zip(params) {
                        self.check_annotation(
                            a,
                            param.ty,
                            &format!("parameter {} of {name} expects", param.name),
                        )?;
                    }
                }
                for a in args {
                    self.expression(a)?;
                }
                if let Some((_, params, _)) = self.signatures.get(name) {
                    for p in params.iter().skip(args.len()) {
                        self.emit(
                            Op::Push(p.default.clone().ok_or_else(|| {
                                Diagnostic::new(line, "missing required parameter")
                            })?),
                            line,
                        );
                    }
                }
                self.emit(Op::Call(call, arity), line);
            }
        }
        Ok(())
    }
    fn statements(&mut self, items: &[Stmt]) -> Result<(), Diagnostic> {
        for stmt in items {
            self.statement(stmt)?;
        }
        Ok(())
    }
    fn scoped(&mut self, items: &[Stmt]) -> Result<(), Diagnostic> {
        self.scopes.push(HashMap::new());
        self.statements(items)?;
        self.scopes.pop();
        Ok(())
    }
    fn finish_loop(&mut self, continue_pc: usize, end_pc: usize) {
        let jumps = self.loops.pop().unwrap();
        for at in jumps.breaks {
            self.patch(at, end_pc);
        }
        for at in jumps.continues {
            self.patch(at, continue_pc);
        }
    }
    fn statement(&mut self, s: &Stmt) -> Result<(), Diagnostic> {
        let line = s.line;
        match &s.kind {
            StmtKind::Declare {
                name,
                ty,
                constant,
                value,
            } => {
                self.check_annotation(value, *ty, &format!("{name} expects"))?;
                self.expression(value)?;
                let slot = self.slot(name.clone(), *ty, *constant, line, true)?;
                self.emit(Op::Declare(slot), line);
            }
            StmtKind::Assign { name, value } => {
                let slot = self.assignment_slot(name, line)?;
                self.check_annotation(value, self.func.slots[slot].ty, &format!("{name} expects"))?;
                self.expression(value)?;
                self.emit(Op::Store(slot), line);
            }
            StmtKind::SetPath { name, path, value } => {
                let slot = self.assignment_slot(name, line)?;
                self.emit(Op::Load(slot), line);
                for index in path {
                    self.expression(index)?;
                }
                self.expression(value)?;
                self.emit(Op::SetPath(path.len()), line);
                self.emit(Op::Store(slot), line);
            }
            StmtKind::Assert { condition, message } => {
                self.expression(condition)?;
                let ok = self.emit(Op::JumpIfTrue(0), line);
                if let Some(msg) = message {
                    self.expression(msg)?;
                } else {
                    self.emit(Op::Push(Value::text("assertion failed")), line);
                }
                self.emit(Op::Fail, line);
                self.patch(ok, self.pc());
            }
            StmtKind::Fail(value) => {
                self.expression(value)?;
                self.emit(Op::Fail, line);
            }
            StmtKind::Update { name, op, value } => {
                let slot = self.assignment_slot(name, line)?;
                self.emit(Op::Load(slot), line);
                self.expression(value)?;
                self.emit(Op::Binary(*op), line);
                self.emit(Op::Store(slot), line);
            }
            StmtKind::Print(args) => {
                for e in args {
                    self.expression(e)?;
                }
                self.emit(Op::Print(args.len()), line);
            }
            StmtKind::Evaluate(e) => {
                self.expression(e)?;
                self.emit(Op::Pop, line);
            }
            StmtKind::Return(value) => {
                if let Some(e) = value {
                    self.check_annotation(
                        e,
                        self.func.returns,
                        &format!("{} must return", self.func.name),
                    )?;
                    self.expression(e)?;
                } else {
                    if !self.func.returns.accepts(&Value::Nothing) {
                        return Err(Diagnostic::new(
                            line,
                            format!(
                                "{} must return {}, got NOTHING",
                                self.func.name, self.func.returns
                            ),
                        ));
                    }
                    self.emit(Op::Push(Value::Nothing), line);
                }
                self.emit(Op::Return, line);
            }
            StmtKind::If {
                condition,
                then_body,
                else_body,
            } => {
                self.expression(condition)?;
                let false_jump = self.emit(Op::JumpIfFalse(0), line);
                self.scoped(then_body)?;
                let end = self.emit(Op::Jump(0), line);
                self.patch(false_jump, self.pc());
                self.scoped(else_body)?;
                self.patch(end, self.pc());
            }
            StmtKind::Choose {
                value,
                cases,
                otherwise,
            } => {
                let slot = self.hidden("CHOOSE", Type::Any, line)?;
                self.expression(value)?;
                self.emit(Op::Declare(slot), line);
                let mut ends = Vec::new();
                for (test, body) in cases {
                    self.emit(Op::Load(slot), line);
                    self.expression(test)?;
                    self.emit(Op::Binary(Binary::Equal), line);
                    let skip = self.emit(Op::JumpIfFalse(0), line);
                    self.scoped(body)?;
                    ends.push(self.emit(Op::Jump(0), line));
                    self.patch(skip, self.pc());
                }
                self.scoped(otherwise)?;
                for end in ends {
                    self.patch(end, self.pc());
                }
            }
            StmtKind::While { condition, body } => {
                let begin = self.pc();
                self.expression(condition)?;
                let exit = self.emit(Op::JumpIfFalse(0), line);
                self.loops.push(LoopJumps::default());
                self.scoped(body)?;
                self.emit(Op::Jump(begin), line);
                let end = self.pc();
                self.patch(exit, end);
                self.finish_loop(begin, end);
            }
            StmtKind::Repeat { count, body } => {
                let remaining = self.hidden("REMAINING", Type::Integer, line)?;
                self.expression(count)?;
                self.emit(Op::CheckRepeat, line);
                self.emit(Op::Declare(remaining), line);
                let begin = self.pc();
                self.emit(Op::Load(remaining), line);
                self.emit(Op::Push(Value::Integer(0)), line);
                self.emit(Op::Binary(Binary::Greater), line);
                let exit = self.emit(Op::JumpIfFalse(0), line);
                self.loops.push(LoopJumps::default());
                self.scoped(body)?;
                let cont = self.pc();
                self.emit(Op::Load(remaining), line);
                self.emit(Op::Push(Value::Integer(1)), line);
                self.emit(Op::Binary(Binary::Subtract), line);
                self.emit(Op::Store(remaining), line);
                self.emit(Op::Jump(begin), line);
                let end = self.pc();
                self.patch(exit, end);
                self.finish_loop(cont, end);
            }
            StmtKind::ForEach { name, items, body } => {
                let list = self.hidden("ITEMS", Type::List, line)?;
                let index = self.hidden("INDEX", Type::Integer, line)?;
                self.expression(items)?;
                self.emit(Op::Call(Callable::Builtin(Builtin::Items), 1), line);
                self.emit(Op::Declare(list), line);
                self.emit(Op::Push(Value::Integer(0)), line);
                self.emit(Op::Declare(index), line);
                let begin = self.pc();
                self.emit(Op::Load(index), line);
                self.emit(Op::Load(list), line);
                self.emit(Op::Call(Callable::Builtin(Builtin::Length), 1), line);
                self.emit(Op::Binary(Binary::Less), line);
                let exit = self.emit(Op::JumpIfFalse(0), line);
                self.loops.push(LoopJumps::default());
                self.scopes.push(HashMap::new());
                let item = self.slot(name.clone(), Type::Any, false, line, true)?;
                self.emit(Op::Load(list), line);
                self.emit(Op::Load(index), line);
                self.emit(Op::Index, line);
                self.emit(Op::Declare(item), line);
                self.statements(body)?;
                self.scopes.pop();
                let cont = self.pc();
                self.emit(Op::Load(index), line);
                self.emit(Op::Push(Value::Integer(1)), line);
                self.emit(Op::Binary(Binary::Add), line);
                self.emit(Op::Store(index), line);
                self.emit(Op::Jump(begin), line);
                let end = self.pc();
                self.patch(exit, end);
                self.finish_loop(cont, end);
            }
            StmtKind::Break | StmtKind::Continue => {
                if self.loops.is_empty() {
                    return Err(Diagnostic::new(
                        line,
                        "BREAK and CONTINUE are only valid inside a loop",
                    ));
                }
                let j = self.emit(Op::Jump(0), line);
                let current = self.loops.last_mut().unwrap();
                if matches!(s.kind, StmtKind::Break) {
                    current.breaks.push(j);
                } else {
                    current.continues.push(j);
                }
            }
        }
        Ok(())
    }
    fn finish(mut self, line: usize) -> Function {
        self.emit(Op::Push(Value::Nothing), line);
        self.emit(Op::Return, line);
        self.func
    }
}
fn definitely_returns(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Return(_) | StmtKind::Fail(_) => true,
        StmtKind::Choose {
            cases, otherwise, ..
        } => definitely_returns(otherwise) && cases.iter().all(|(_, b)| definitely_returns(b)),
        StmtKind::If {
            then_body,
            else_body,
            ..
        } => definitely_returns(then_body) && definitely_returns(else_body),
        _ => false,
    })
}
pub fn compile(source: &str) -> Result<ir::Program, Diagnostic> {
    compile_ast(&super::parser::parse(source)?)
}
pub fn compile_ast(program: &super::ast::Program) -> Result<ir::Program, Diagnostic> {
    let linked = super::library::link(program)?;
    let program = linked.as_ref();
    let mut signatures = Signatures::new();
    if program.functions.len() > 1024 {
        return Err(Diagnostic::new(1, "maximum 1024 functions"));
    }
    for (i, f) in program.functions.iter().enumerate() {
        let mut seen_default = false;
        for p in &f.params {
            if let Some(v) = &p.default {
                if !p.ty.accepts(v) || matches!(v, Value::List(_) | Value::Map(_)) {
                    return Err(Diagnostic::new(
                        f.line,
                        "default parameter must be a compatible scalar literal",
                    ));
                }
                seen_default = true;
            } else if seen_default {
                return Err(Diagnostic::new(
                    f.line,
                    "required parameter cannot follow a default",
                ));
            }
        }
        if Builtin::named(&f.name).is_some()
            || signatures
                .insert(f.name.clone(), (i, f.params.clone(), f.returns))
                .is_some()
        {
            return Err(Diagnostic::new(
                f.line,
                format!("duplicate or reserved function {}", f.name),
            ));
        }
    }
    let mut main = Compiler::new(&signatures, "<main>".to_owned(), Type::Any);
    main.statements(&program.body)?;
    let main = main.finish(1);
    let mut functions = Vec::new();
    for f in &program.functions {
        if !matches!(f.returns, Type::Any | Type::Nothing) && !definitely_returns(&f.body) {
            return Err(Diagnostic::new(
                f.line,
                format!("function {} must RETURN on all paths", f.name),
            ));
        }
        let mut c = Compiler::new(&signatures, f.name.clone(), f.returns);
        for param in &f.params {
            c.slot(param.name.clone(), param.ty, false, f.line, true)?;
            c.func.params += 1;
        }
        c.statements(&f.body)?;
        functions.push(c.finish(f.line));
    }
    let result = ir::Program {
        version: ir::IR_VERSION,
        name: program.name.clone(),
        main,
        functions,
    };
    super::bytecode::verify(&result)?;
    Ok(result)
}
