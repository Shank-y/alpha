//! Versioned, portable Alpha Core IR file codec. No host addresses or native instructions.
use super::{
    ast::{Binary, Unary},
    ir::{self, Builtin, Callable, Function, Instruction, Op, Program, Slot},
    value::{Type, Value},
};
use crate::Diagnostic;
use std::collections::{HashSet, VecDeque};

pub const MAGIC: &[u8; 8] = b"ALPHAC01";
const MAX_FILE: usize = 32 * 1024 * 1024;
const MAX_CODE: usize = 1_000_000;
fn bad(message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, format!("invalid Core IR: {}", message.into()))
}
fn ty_id(ty: Type) -> u8 {
    match ty {
        Type::Any => 0,
        Type::Integer => 1,
        Type::Number => 2,
        Type::Text => 3,
        Type::Boolean => 4,
        Type::List => 5,
        Type::Nothing => 6,
        Type::Map => 7,
    }
}
fn ty_from(n: u8) -> Result<Type, Diagnostic> {
    Ok(match n {
        0 => Type::Any,
        1 => Type::Integer,
        2 => Type::Number,
        3 => Type::Text,
        4 => Type::Boolean,
        5 => Type::List,
        6 => Type::Nothing,
        7 => Type::Map,
        _ => return Err(bad("unknown type tag")),
    })
}
fn bin_id(op: Binary) -> u8 {
    match op {
        Binary::Add => 0,
        Binary::Subtract => 1,
        Binary::Multiply => 2,
        Binary::Divide => 3,
        Binary::Modulo => 4,
        Binary::Equal => 5,
        Binary::NotEqual => 6,
        Binary::Greater => 7,
        Binary::GreaterEqual => 8,
        Binary::Less => 9,
        Binary::LessEqual => 10,
        Binary::And => 11,
        Binary::Or => 12,
        Binary::In => 13,
        Binary::Coalesce => 14,
    }
}
fn bin_from(n: u8) -> Result<Binary, Diagnostic> {
    Ok(match n {
        0 => Binary::Add,
        1 => Binary::Subtract,
        2 => Binary::Multiply,
        3 => Binary::Divide,
        4 => Binary::Modulo,
        5 => Binary::Equal,
        6 => Binary::NotEqual,
        7 => Binary::Greater,
        8 => Binary::GreaterEqual,
        9 => Binary::Less,
        10 => Binary::LessEqual,
        13 => Binary::In,
        _ => return Err(bad("unknown or unlowered binary opcode")),
    })
}
fn builtin_id(b: Builtin) -> u8 {
    b.id() - 1
}
fn builtin_from(n: u8) -> Result<Builtin, Diagnostic> {
    n.checked_add(1)
        .and_then(Builtin::from_id)
        .ok_or_else(|| bad("unknown builtin tag"))
}

fn verify_function(program: &Program, f: &Function) -> Result<(), Diagnostic> {
    let fail =
        |line, msg: &str| Diagnostic::new(line, format!("invalid Core IR in {}: {msg}", f.name));
    if f.params > 64
        || f.params > f.slots.len()
        || f.slots.len() > 4096
        || f.code.is_empty()
        || f.code.len() > MAX_CODE
    {
        return Err(fail(1, "function size or parameter count"));
    }
    let mut params = HashSet::new();
    if f.slots[..f.params]
        .iter()
        .any(|s| s.constant || !params.insert(s.name.as_str()))
    {
        return Err(fail(1, "invalid parameter metadata"));
    }
    let mut declared = vec![false; f.slots.len()];
    for ins in &f.code {
        let line = ins.line;
        if line == 0 || line > u32::MAX as usize {
            return Err(fail(1, "invalid source line"));
        }
        match &ins.op {
            Op::Push(Value::Decimal(n)) if !n.is_finite() => {
                return Err(fail(line, "non-finite constant"))
            }
            Op::Push(Value::Text(s)) if s.len() > 1_048_576 => {
                return Err(fail(line, "text literal too large"))
            }
            Op::Push(Value::List(_) | Value::Map(_)) => {
                return Err(fail(
                    line,
                    "collection constants must use constructor opcodes",
                ))
            }
            Op::Load(slot) | Op::Store(slot) | Op::Declare(slot) => {
                let s = f
                    .slots
                    .get(*slot)
                    .ok_or_else(|| fail(line, "invalid local slot"))?;
                if matches!(ins.op, Op::Store(_)) && s.constant {
                    return Err(fail(line, "store to constant"));
                }
                if matches!(ins.op, Op::Declare(_)) {
                    if *slot < f.params || declared[*slot] {
                        return Err(fail(
                            line,
                            "repeated declaration opcode or declaration of parameter",
                        ));
                    }
                    declared[*slot] = true;
                }
            }
            Op::Jump(target) | Op::JumpIfFalse(target) | Op::JumpIfTrue(target)
                if *target >= f.code.len() =>
            {
                return Err(fail(line, "jump outside function"))
            }
            Op::Call(Callable::User(id), n)
                if program
                    .functions
                    .get(*id)
                    .map_or(true, |target| target.params != *n) =>
            {
                return Err(fail(line, "invalid function call or arity"))
            }
            Op::Call(Callable::Builtin(b), n) if b.arity() != *n => {
                return Err(fail(line, "invalid builtin arity"))
            }
            Op::Binary(Binary::And | Binary::Or | Binary::Coalesce) => {
                return Err(fail(line, "logical operation must be lowered to branches"))
            }
            Op::Print(0) => return Err(fail(line, "empty PRINT")),
            Op::Print(n) | Op::MakeList(n) | Op::MakeMap(n) if *n > 256 => {
                return Err(fail(line, "operand count too large"))
            }
            Op::SetPath(n) if *n == 0 || *n > 64 => {
                return Err(fail(line, "invalid update path length"))
            }
            _ => {}
        }
    }
    if declared[f.params..].iter().any(|x| !*x) {
        return Err(fail(1, "local slot has no declaration opcode"));
    }
    // Verify operand heights along every reachable path, including loop backedges.
    let mut heights = vec![None; f.code.len()];
    let mut queue = VecDeque::new();
    heights[0] = Some(0usize);
    queue.push_back(0);
    while let Some(pc) = queue.pop_front() {
        let ins = &f.code[pc];
        let height = heights[pc].unwrap();
        let (take, give) = match ins.op {
            Op::Push(_) | Op::Load(_) => (0, 1),
            Op::Declare(_) | Op::Store(_) | Op::Pop | Op::Fail => (1, 0),
            Op::Dup => (1, 2),
            Op::MakeMap(n) => (2 * n, 1),
            Op::SetPath(n) => (n + 2, 1),
            Op::Unary(_) | Op::CheckRepeat | Op::AssertBoolean => (1, 1),
            Op::Binary(_) | Op::Index => (2, 1),
            Op::MakeList(n) | Op::Call(_, n) => (n, 1),
            Op::Print(n) => (n, 0),
            Op::Jump(_) => (0, 0),
            Op::JumpIfFalse(_) | Op::JumpIfTrue(_) => (1, 0),
            Op::Return => (1, 0),
        };
        let next = height
            .checked_sub(take)
            .ok_or_else(|| fail(ins.line, "operand stack underflow"))?
            + give;
        if next > 16_384 {
            return Err(fail(ins.line, "operand stack too deep"));
        }
        if matches!(ins.op, Op::Fail) {
            continue;
        }
        if matches!(ins.op, Op::Return) {
            if height != 1 {
                return Err(fail(ins.line, "RETURN must consume the only frame operand"));
            }
            continue;
        }
        let successors = match ins.op {
            Op::Jump(to) => [Some(to), None],
            Op::JumpIfFalse(to) | Op::JumpIfTrue(to) => [Some(to), Some(pc + 1)],
            _ => [Some(pc + 1), None],
        };
        for target in successors.into_iter().flatten() {
            let h = heights
                .get_mut(target)
                .ok_or_else(|| fail(ins.line, "control flow falls outside function"))?;
            match *h {
                Some(old) if old != next => {
                    return Err(fail(
                        ins.line,
                        "inconsistent operand stack height at branch merge",
                    ))
                }
                Some(_) => {}
                None => {
                    *h = Some(next);
                    queue.push_back(target);
                }
            }
        }
    }
    Ok(())
}
pub fn verify(program: &Program) -> Result<(), Diagnostic> {
    if program.version != ir::IR_VERSION
        || program.main.params != 0
        || program.functions.len() > 1024
    {
        return Err(bad("version, main parameters or function count"));
    }
    let mut names = HashSet::new();
    if program.functions.iter().any(|f| {
        f.name.is_empty() || Builtin::named(&f.name).is_some() || !names.insert(f.name.as_str())
    }) {
        return Err(bad("duplicate or reserved function name"));
    }
    let mut count = program.main.code.len();
    for f in &program.functions {
        count = count
            .checked_add(f.code.len())
            .ok_or_else(|| bad("too many instructions"))?;
    }
    if count > MAX_CODE {
        return Err(bad("too many instructions"));
    }
    verify_function(program, &program.main)?;
    for f in &program.functions {
        verify_function(program, f)?;
    }
    Ok(())
}
struct Writer(Vec<u8>);
impl Writer {
    fn u8(&mut self, n: u8) {
        self.0.push(n);
    }
    fn u16(&mut self, n: u16) {
        self.0.extend(n.to_le_bytes());
    }
    fn u32(&mut self, n: usize) -> Result<(), Diagnostic> {
        let n = u32::try_from(n).map_err(|_| bad("integer exceeds format width"))?;
        self.0.extend(n.to_le_bytes());
        Ok(())
    }
    fn string(&mut self, s: &str) -> Result<(), Diagnostic> {
        if s.len() > 1_048_576 {
            return Err(bad("string too large"));
        }
        self.u32(s.len())?;
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
    fn value(&mut self, v: &Value) -> Result<(), Diagnostic> {
        match v {
            Value::Nothing => self.u8(0),
            Value::Integer(i) => {
                self.u8(1);
                self.0.extend(i.to_le_bytes());
            }
            Value::Decimal(n) => {
                self.u8(2);
                self.0.extend(n.to_le_bytes());
            }
            Value::Text(s) => {
                self.u8(3);
                self.string(s)?;
            }
            Value::Boolean(b) => {
                self.u8(4);
                self.u8(u8::from(*b));
            }
            Value::List(_) | Value::Map(_) => {
                return Err(bad("collection constants must use constructor opcodes"))
            }
        }
        Ok(())
    }
    fn instruction(&mut self, ins: &Instruction) -> Result<(), Diagnostic> {
        self.u32(ins.line)?;
        match &ins.op {
            Op::Push(value) => {
                self.u8(0);
                self.value(value)?;
            }
            Op::Load(n) => {
                self.u8(1);
                self.u32(*n)?;
            }
            Op::Declare(n) => {
                self.u8(2);
                self.u32(*n)?;
            }
            Op::Store(n) => {
                self.u8(3);
                self.u32(*n)?;
            }
            Op::Pop => self.u8(4),
            Op::Unary(op) => {
                self.u8(5);
                self.u8(match op {
                    Unary::Negate => 0,
                    Unary::Not => 1,
                });
            }
            Op::Binary(op) => {
                self.u8(6);
                self.u8(bin_id(*op));
            }
            Op::Index => self.u8(7),
            Op::MakeList(n) => {
                self.u8(8);
                self.u32(*n)?;
            }
            Op::CheckRepeat => self.u8(9),
            Op::AssertBoolean => self.u8(10),
            Op::Jump(n) => {
                self.u8(11);
                self.u32(*n)?;
            }
            Op::JumpIfFalse(n) => {
                self.u8(12);
                self.u32(*n)?;
            }
            Op::JumpIfTrue(n) => {
                self.u8(13);
                self.u32(*n)?;
            }
            Op::Call(call, n) => {
                self.u8(14);
                match call {
                    Callable::User(id) => {
                        self.u8(0);
                        self.u32(*id)?;
                    }
                    Callable::Builtin(b) => {
                        self.u8(1);
                        self.u8(builtin_id(*b));
                    }
                }
                self.u32(*n)?;
            }
            Op::Print(n) => {
                self.u8(15);
                self.u32(*n)?;
            }
            Op::Return => self.u8(16),
            Op::MakeMap(n) => {
                self.u8(17);
                self.u32(*n)?;
            }
            Op::SetPath(n) => {
                self.u8(18);
                self.u32(*n)?;
            }
            Op::Dup => self.u8(19),
            Op::Fail => self.u8(20),
        }
        Ok(())
    }
    fn function(&mut self, f: &Function) -> Result<(), Diagnostic> {
        self.string(&f.name)?;
        self.u32(f.params)?;
        self.u8(ty_id(f.returns));
        self.u32(f.slots.len())?;
        for slot in &f.slots {
            self.string(&slot.name)?;
            self.u8(ty_id(slot.ty));
            self.u8(u8::from(slot.constant));
        }
        self.u32(f.code.len())?;
        for ins in &f.code {
            self.instruction(ins)?;
        }
        Ok(())
    }
}
pub fn encode(program: &Program) -> Result<Vec<u8>, Diagnostic> {
    verify(program)?;
    let mut writer = Writer(MAGIC.to_vec());
    writer.u16(program.version);
    writer.string(&program.name)?;
    writer.function(&program.main)?;
    writer.u32(program.functions.len())?;
    for f in &program.functions {
        writer.function(f)?;
    }
    if writer.0.len() > MAX_FILE {
        return Err(bad("compiled file exceeds 32 MiB"));
    }
    Ok(writer.0)
}
struct Reader<'a> {
    bytes: &'a [u8],
    i: usize,
    code_count: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Diagnostic> {
        let end = self.i.checked_add(n).ok_or_else(|| bad("invalid length"))?;
        let bytes = self
            .bytes
            .get(self.i..end)
            .ok_or_else(|| bad("truncated file"))?;
        self.i = end;
        Ok(bytes)
    }
    fn u8(&mut self) -> Result<u8, Diagnostic> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Diagnostic> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<usize, Diagnostic> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as usize)
    }
    fn count(&mut self, max: usize, label: &str) -> Result<usize, Diagnostic> {
        let count = self.u32()?;
        if count > max {
            return Err(bad(format!("{label} exceeds format limit")));
        }
        Ok(count)
    }
    fn string(&mut self) -> Result<String, Diagnostic> {
        let n = self.count(1_048_576, "string length")?;
        Ok(std::str::from_utf8(self.take(n)?)
            .map_err(|_| bad("invalid UTF-8"))?
            .to_owned())
    }
    fn bool(&mut self) -> Result<bool, Diagnostic> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(bad("invalid boolean tag")),
        }
    }
    fn value(&mut self) -> Result<Value, Diagnostic> {
        Ok(match self.u8()? {
            0 => Value::Nothing,
            1 => Value::Integer(i64::from_le_bytes(self.take(8)?.try_into().unwrap())),
            2 => {
                let n = f64::from_le_bytes(self.take(8)?.try_into().unwrap());
                if !n.is_finite() {
                    return Err(bad("non-finite decimal constant"));
                }
                Value::Decimal(n)
            }
            3 => Value::text(self.string()?),
            4 => Value::Boolean(self.bool()?),
            _ => return Err(bad("unknown value tag")),
        })
    }
    fn instruction(&mut self) -> Result<Instruction, Diagnostic> {
        let line = self.u32()?;
        let op = match self.u8()? {
            0 => Op::Push(self.value()?),
            1 => Op::Load(self.u32()?),
            2 => Op::Declare(self.u32()?),
            3 => Op::Store(self.u32()?),
            4 => Op::Pop,
            5 => Op::Unary(match self.u8()? {
                0 => Unary::Negate,
                1 => Unary::Not,
                _ => return Err(bad("unknown unary opcode")),
            }),
            6 => Op::Binary(bin_from(self.u8()?)?),
            7 => Op::Index,
            8 => Op::MakeList(self.u32()?),
            9 => Op::CheckRepeat,
            10 => Op::AssertBoolean,
            11 => Op::Jump(self.u32()?),
            12 => Op::JumpIfFalse(self.u32()?),
            13 => Op::JumpIfTrue(self.u32()?),
            14 => {
                let target = match self.u8()? {
                    0 => Callable::User(self.u32()?),
                    1 => Callable::Builtin(builtin_from(self.u8()?)?),
                    _ => return Err(bad("unknown call kind")),
                };
                Op::Call(target, self.u32()?)
            }
            15 => Op::Print(self.u32()?),
            16 => Op::Return,
            17 => Op::MakeMap(self.u32()?),
            18 => Op::SetPath(self.u32()?),
            19 => Op::Dup,
            20 => Op::Fail,
            _ => return Err(bad("unknown opcode")),
        };
        Ok(Instruction { line, op })
    }
    fn function(&mut self) -> Result<Function, Diagnostic> {
        let name = self.string()?;
        let params = self.count(64, "parameter count")?;
        let returns = ty_from(self.u8()?)?;
        let count = self.count(4096, "slot count")?;
        let mut slots = Vec::new();
        for _ in 0..count {
            slots.push(Slot {
                name: self.string()?,
                ty: ty_from(self.u8()?)?,
                constant: self.bool()?,
            });
        }
        let count = self.count(MAX_CODE, "instruction count")?;
        self.code_count = self
            .code_count
            .checked_add(count)
            .ok_or_else(|| bad("too many instructions"))?;
        if self.code_count > MAX_CODE {
            return Err(bad("too many instructions"));
        }
        if count > self.bytes.len().saturating_sub(self.i) / 5 {
            return Err(bad("truncated instructions"));
        }
        let mut code = Vec::new();
        for _ in 0..count {
            code.push(self.instruction()?);
        }
        Ok(Function {
            name,
            params,
            returns,
            slots,
            code,
        })
    }
}
pub fn decode(bytes: &[u8]) -> Result<Program, Diagnostic> {
    if bytes.len() > MAX_FILE {
        return Err(bad("compiled file exceeds 32 MiB"));
    }
    let mut reader = Reader {
        bytes,
        i: 0,
        code_count: 0,
    };
    if reader.take(MAGIC.len())? != MAGIC {
        return Err(bad("invalid file signature"));
    }
    let version = reader.u16()?;
    if version != ir::IR_VERSION {
        return Err(bad("unsupported version"));
    }
    let name = reader.string()?;
    let main = reader.function()?;
    let count = reader.count(1024, "function count")?;
    let mut functions = Vec::new();
    for _ in 0..count {
        functions.push(reader.function()?);
    }
    if reader.i != bytes.len() {
        return Err(bad("trailing bytes"));
    }
    let program = Program {
        version,
        name,
        main,
        functions,
    };
    verify(&program)?;
    Ok(program)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_malformed_expanded_opcodes() {
        let original = super::super::compile("Let m is {\"x\":1}\nSet m.x to 2\nShow m").unwrap();
        let mut p = original.clone();
        let i = p
            .main
            .code
            .iter()
            .position(|i| matches!(i.op, Op::MakeMap(_)))
            .unwrap();
        p.main.code[i].op = Op::MakeMap(257);
        assert!(verify(&p).is_err());
        let mut p = original.clone();
        let i = p
            .main
            .code
            .iter()
            .position(|i| matches!(i.op, Op::SetPath(_)))
            .unwrap();
        for n in [0, 65, 64] {
            p.main.code[i].op = Op::SetPath(n);
            assert!(verify(&p).is_err());
        }
        let mut p = original.clone();
        p.main.code[0].op = Op::Fail;
        assert!(verify(&p).is_err());
        let mut p = original;
        p.main.code[0].op = Op::Dup;
        assert!(verify(&p).is_err());
    }
    #[test]
    fn rejects_malformed_control_flow() {
        let original = super::super::compile("LET X = 1\nPRINT X").unwrap();
        let mut p = original.clone();
        p.main.code[0].op = Op::Jump(99999);
        assert!(verify(&p).is_err());
        let mut p = original.clone();
        p.main.code[0].op = Op::Pop;
        assert!(verify(&p).is_err());
        let mut p = original.clone();
        p.main.code[0].op = Op::Call(Callable::User(999), 0);
        assert!(verify(&p).is_err());
        let mut p = original;
        p.main.slots[0].constant = true;
        p.main.code[2].op = Op::Store(0);
        assert!(verify(&p).is_err());
    }
}
