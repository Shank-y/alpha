//! Portable deterministic stack VM. Explicit call frames, typed slots and metered execution.
use super::{
    ast::{Binary, Unary},
    collections as coll,
    host::{DeniedHost, Host},
    ir::{self, Builtin, Callable, Function, Op},
    value::Value,
};
use crate::Diagnostic;
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_steps: u64,
    pub max_host_calls: usize,
    pub max_call_depth: usize,
    pub max_stack_values: usize,
    pub max_value_items: usize,
    pub max_text_bytes: usize,
    pub max_output_bytes: usize,
    pub max_value_depth: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_steps: 1_000_000,
            max_host_calls: 32,
            max_call_depth: 128,
            max_stack_values: 16_384,
            max_value_items: 65_536,
            max_text_bytes: 1_048_576,
            max_output_bytes: 1_048_576,
            max_value_depth: 64,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Execution {
    pub output: String,
    pub return_value: Value,
    pub steps: u64,
    pub inputs_consumed: usize,
}
/// Deterministic VM counters; no wall-clock measurement or estimated heap bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExecutionProfile {
    pub instructions: u64,
    pub functions: std::collections::BTreeMap<String, u64>,
    pub peak_stack_values: usize,
    pub peak_call_depth: usize,
    pub peak_value_items: usize,
    pub peak_value_text_bytes: usize,
    pub scalar_validations: u64,
    pub host_calls: usize,
}
struct Frame {
    id: Option<usize>,
    pc: usize,
    base: usize,
    locals: Vec<Option<Value>>,
    recover: bool,
}
impl Frame {
    fn new(
        id: Option<usize>,
        func: &Function,
        base: usize,
        args: Vec<Value>,
    ) -> Result<Self, String> {
        if args.len() != func.params {
            return Err(format!("{} expects {} arguments", func.name, func.params));
        }
        let mut locals = vec![None; func.slots.len()];
        for (i, value) in args.into_iter().enumerate() {
            let slot = &func.slots[i];
            if !slot.ty.accepts(&value) {
                return Err(format!(
                    "parameter {} of {} expects {}, got {}",
                    slot.name,
                    func.name,
                    slot.ty,
                    value.type_name()
                ));
            }
            locals[i] = Some(value);
        }
        Ok(Self {
            id,
            pc: 0,
            base,
            locals,
            recover: false,
        })
    }
}
struct Vm<'a> {
    frames: Vec<Frame>,
    stack: Vec<Value>,
    output: String,
    inputs: &'a [String],
    host: &'a mut dyn Host,
    host_calls: usize,
    input_pos: usize,
    remaining: u64,
    limits: Limits,
    cancelled: Option<&'a std::sync::atomic::AtomicBool>,
    profile: Option<&'a mut ExecutionProfile>,
}
impl Vm<'_> {
    fn charge(&mut self, n: u64) -> Result<(), String> {
        if self
            .cancelled
            .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Relaxed))
        {
            return Err("execution cancelled".into());
        }
        self.remaining = self
            .remaining
            .checked_sub(n)
            .ok_or_else(|| "execution budget exhausted".to_owned())?;
        Ok(())
    }
    fn validate(&mut self, value: &Value) -> Result<(), String> {
        // Fast path: roots without children need no traversal allocation.
        // Preserve exactly the old logical resource charges and error order.
        if !matches!(value, Value::List(_) | Value::Map(_)) {
            if self.limits.max_value_items == 0 {
                return Err("value item limit exceeded".into());
            }
            self.charge(1)?;
            let bytes = match value {
                Value::Decimal(n) if !n.is_finite() => return Err("non-finite number".into()),
                Value::Text(s) => {
                    if s.len() > self.limits.max_text_bytes {
                        return Err("text size limit exceeded".into());
                    }
                    self.charge((s.len() / 64) as u64)?;
                    s.len()
                }
                _ => 0,
            };
            if let Some(p) = self.profile.as_deref_mut() {
                p.scalar_validations += 1;
                p.peak_value_items = p.peak_value_items.max(1);
                p.peak_value_text_bytes = p.peak_value_text_bytes.max(bytes);
            }
            return Ok(());
        }
        // Expand shared subvalues logically, so repeated nesting/aliases cannot evade resource limits.
        let mut pending = vec![(value, 0usize)];
        let mut items = 0usize;
        let mut bytes = 0usize;
        while let Some((v, depth)) = pending.pop() {
            if depth > self.limits.max_value_depth {
                return Err("value nesting limit exceeded".into());
            }
            items = items.checked_add(1).ok_or("value item limit exceeded")?;
            if items > self.limits.max_value_items {
                return Err("value item limit exceeded".into());
            }
            self.charge(1)?;
            match v {
                Value::Decimal(n) if !n.is_finite() => return Err("non-finite number".into()),
                Value::Text(s) => {
                    bytes = bytes
                        .checked_add(s.len())
                        .ok_or("text size limit exceeded")?;
                    if bytes > self.limits.max_text_bytes {
                        return Err("text size limit exceeded".into());
                    }
                    self.charge((s.len() / 64) as u64)?;
                }
                Value::Map(xs) => {
                    if xs.len()
                        > self
                            .limits
                            .max_value_items
                            .saturating_sub(items)
                            .saturating_sub(pending.len())
                    {
                        return Err("value item limit exceeded".into());
                    }
                    for (k, v) in xs.iter() {
                        bytes = bytes
                            .checked_add(k.len())
                            .ok_or("text size limit exceeded")?;
                        if bytes > self.limits.max_text_bytes {
                            return Err("text size limit exceeded".into());
                        }
                        self.charge(1 + (k.len() / 64) as u64)?;
                        pending.push((v, depth + 1));
                    }
                }
                Value::List(xs) => {
                    if xs.len()
                        > self
                            .limits
                            .max_value_items
                            .saturating_sub(items)
                            .saturating_sub(pending.len())
                    {
                        return Err("value item limit exceeded".into());
                    }
                    pending.extend(xs.iter().rev().map(|x| (x, depth + 1)));
                }
                _ => {}
            }
        }
        if let Some(p) = self.profile.as_deref_mut() {
            p.peak_value_items = p.peak_value_items.max(items);
            p.peak_value_text_bytes = p.peak_value_text_bytes.max(bytes);
        }
        Ok(())
    }
    fn push(&mut self, value: Value) -> Result<(), String> {
        if self.stack.len() >= self.limits.max_stack_values {
            return Err("operand stack limit exceeded".into());
        }
        self.validate(&value)?;
        self.stack.push(value);
        if let Some(p) = self.profile.as_deref_mut() {
            p.peak_stack_values = p.peak_stack_values.max(self.stack.len());
        }
        Ok(())
    }
    fn base(&self) -> usize {
        self.frames.last().unwrap().base
    }
    fn pop(&mut self) -> Result<Value, String> {
        if self.stack.len() <= self.base() {
            return Err("invalid IR: operand stack underflow".into());
        }
        Ok(self.stack.pop().unwrap())
    }
    fn peek(&self) -> Result<&Value, String> {
        if self.stack.len() <= self.base() {
            Err("invalid IR: operand stack underflow".into())
        } else {
            Ok(self.stack.last().unwrap())
        }
    }
    fn take(&mut self, n: usize) -> Result<Vec<Value>, String> {
        if n > self.stack.len().saturating_sub(self.base()) {
            return Err("invalid IR: operand stack underflow".into());
        }
        Ok(self.stack.split_off(self.stack.len() - n))
    }
    fn store(
        &mut self,
        f: &Function,
        id: usize,
        value: Value,
        declare: bool,
    ) -> Result<(), String> {
        let slot = f.slots.get(id).ok_or("invalid IR: local slot")?;
        let local = self
            .frames
            .last_mut()
            .unwrap()
            .locals
            .get_mut(id)
            .ok_or("invalid IR: local slot")?;
        if !declare {
            if slot.constant {
                return Err(format!("cannot assign to constant {}", slot.name));
            }
            if local.is_none() {
                return Err(format!("variable {} is uninitialized", slot.name));
            }
        }
        if !slot.ty.accepts(&value) {
            return Err(format!(
                "{} expects {}, got {}",
                slot.name,
                slot.ty,
                value.type_name()
            ));
        }
        *local = Some(value);
        Ok(())
    }
    fn jump(&mut self, f: &Function, target: usize) -> Result<(), String> {
        if target >= f.code.len() {
            return Err("invalid IR: jump outside function".into());
        }
        self.frames.last_mut().unwrap().pc = target;
        Ok(())
    }
    fn step(&mut self, p: &ir::Program, f: &Function, op: Op) -> Result<Option<Value>, String> {
        self.charge(1)?;
        match op {
            Op::Push(v) => self.push(v)?,
            Op::Load(id) => {
                let value = self
                    .frames
                    .last()
                    .unwrap()
                    .locals
                    .get(id)
                    .and_then(Clone::clone)
                    .ok_or_else(|| {
                        format!(
                            "variable {} is uninitialized",
                            f.slots.get(id).map_or("?", |s| s.name.as_str())
                        )
                    })?;
                self.push(value)?;
            }
            Op::Declare(id) => {
                let v = self.pop()?;
                self.store(f, id, v, true)?;
            }
            Op::Store(id) => {
                let v = self.pop()?;
                self.store(f, id, v, false)?;
            }
            Op::Pop => {
                self.pop()?;
            }
            Op::Unary(op) => {
                let v = self.pop()?;
                let result = unary(op, v)?;
                self.push(result)?;
            }
            Op::Binary(op) => {
                let b = self.pop()?;
                let a = self.pop()?;
                let result = binary(op, a, b, &self.limits)?;
                self.push(result)?;
            }
            Op::Index => {
                let i = self.pop()?;
                let v = self.pop()?;
                let result = coll::index(&v, &i)?;
                self.push(result)?;
            }
            Op::MakeList(n) => {
                let list = self.take(n)?;
                self.push(Value::list(list))?;
            }
            Op::MakeMap(n) => {
                let entries = self.take(n * 2)?;
                self.push(coll::make_map(entries)?)?;
            }
            Op::SetPath(n) => {
                let value = self.pop()?;
                let path = self.take(n)?;
                let root = self.pop()?;
                let updated = coll::set_path(root, &path, value, &self.limits)?;
                self.push(updated)?;
            }
            Op::Dup => {
                let value = self.peek()?.clone();
                self.push(value)?;
            }
            Op::Fail => {
                let message = self.pop()?;
                let message = coll::text(&message)?.to_owned();
                if let Some(index) = self.frames.iter().rposition(|frame| frame.recover) {
                    let base = self.frames[index].base;
                    self.frames.truncate(index);
                    self.stack.truncate(base);
                    self.push(super::schema::result(Value::Nothing, Some(message)))?;
                } else {
                    return Err(message);
                }
            }
            Op::CheckRepeat => {
                if !matches!(self.peek()?,Value::Integer(n) if *n>=0) {
                    return Err("REPEAT expects a nonnegative INTEGER".into());
                }
            }
            Op::AssertBoolean => {
                boolean(self.peek()?)?;
            }
            Op::Jump(target) => self.jump(f, target)?,
            Op::JumpIfFalse(target) => {
                if !boolean(&self.pop()?)? {
                    self.jump(f, target)?;
                }
            }
            Op::JumpIfTrue(target) => {
                if boolean(&self.pop()?)? {
                    self.jump(f, target)?;
                }
            }
            Op::Call(call, arity) => {
                let args = self.take(arity)?;
                match call {
                    Callable::Builtin(Builtin::FunctionRef) => {
                        let name = coll::text(&args[0])?.to_ascii_uppercase();
                        if name.starts_with("ALPHA_PRIVATE_") {
                            return Err("private project function is not a public callable".into());
                        }
                        if !p.functions.iter().any(|f| f.name == name) {
                            return Err(format!("unknown user function {name}"));
                        }
                        self.push(Value::text(name))?;
                    }
                    Callable::Builtin(
                        b @ (Builtin::Invoke | Builtin::InvokeNamed | Builtin::TryInvoke),
                    ) => {
                        let name = coll::text(&args[0])?.to_ascii_uppercase();
                        if name.starts_with("ALPHA_PRIVATE_") {
                            return Err("private project function is not a public callable".into());
                        }
                        let (id, func) = p
                            .functions
                            .iter()
                            .enumerate()
                            .find(|(_, f)| f.name == name)
                            .ok_or_else(|| format!("unknown user function {name}"))?;
                        self.charge(p.functions.len() as u64)?;
                        if self.frames.len() >= self.limits.max_call_depth {
                            return Err("call depth limit exceeded".into());
                        }
                        let values = if b == Builtin::InvokeNamed {
                            let Value::Map(named) = &args[1] else {
                                return Err("INVOKE_NAMED expects MAP".into());
                            };
                            let mut by_name = std::collections::BTreeMap::new();
                            for (k, v) in named.iter() {
                                if by_name.insert(k.to_ascii_uppercase(), v.clone()).is_some() {
                                    return Err("duplicate named argument".into());
                                }
                            }
                            let mut ordered = Vec::with_capacity(func.params);
                            for slot in &func.slots[..func.params] {
                                ordered.push(by_name.remove(&slot.name).ok_or_else(|| {
                                    format!("missing named argument {}", slot.name)
                                })?);
                            }
                            if !by_name.is_empty() {
                                return Err("unknown named argument".into());
                            }
                            ordered
                        } else {
                            let Value::List(values) = &args[1] else {
                                return Err("INVOKE expects LIST".into());
                            };
                            values.to_vec()
                        };
                        let mut frame = Frame::new(Some(id), func, self.stack.len(), values)?;
                        frame.recover = b == Builtin::TryInvoke;
                        self.frames.push(frame);
                    }
                    Callable::Builtin(b) => {
                        let result = self.builtin(b, args)?;
                        self.push(result)?;
                    }
                    Callable::User(id) => {
                        if self.frames.len() >= self.limits.max_call_depth {
                            return Err("call depth limit exceeded".into());
                        }
                        let func = p.functions.get(id).ok_or("invalid IR: function target")?;
                        let frame = Frame::new(Some(id), func, self.stack.len(), args)?;
                        self.frames.push(frame);
                    }
                }
            }
            Op::Print(n) => {
                let args = self.take(n)?;
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        self.append_output(" ")?;
                    }
                    self.append_output(&arg.to_string())?;
                }
                self.append_output("\n")?;
            }
            Op::Return => {
                let v = self.pop()?;
                if !f.returns.accepts(&v) {
                    return Err(format!(
                        "{} must return {}, got {}",
                        f.name,
                        f.returns,
                        v.type_name()
                    ));
                }
                let frame = self.frames.pop().unwrap();
                self.stack.truncate(frame.base);
                if self.frames.is_empty() {
                    return Ok(Some(v));
                }
                self.push(if frame.recover {
                    super::schema::result(v, None)
                } else {
                    v
                })?;
            }
        }
        Ok(None)
    }
    fn append_output(&mut self, text: &str) -> Result<(), String> {
        if text.len()
            > self
                .limits
                .max_output_bytes
                .saturating_sub(self.output.len())
        {
            return Err("output size limit exceeded".into());
        }
        self.charge((text.len() / 64) as u64)?;
        self.output.push_str(text);
        Ok(())
    }
    fn builtin(&mut self, b: Builtin, args: Vec<Value>) -> Result<Value, String> {
        if args.len() != b.arity() {
            return Err("invalid IR: builtin arity".into());
        }
        if let Some(signature) = b.host_signature() {
            if self.host_calls >= self.limits.max_host_calls {
                return Err("host call limit exceeded".into());
            }
            for (i, (arg, expected)) in args.iter().zip(signature.parameters).enumerate() {
                if !expected.accepts(arg) {
                    return Err(format!(
                        "host argument {} expects {}, got {}",
                        i + 1,
                        expected,
                        arg.type_name()
                    ));
                }
            }
            self.host_calls += 1;
            let result = self.host.call(b, &args)?;
            if !signature.returns.accepts(&result) {
                return Err("invalid host result type".into());
            }
            return Ok(result);
        }
        match b {
            Builtin::FunctionRef | Builtin::Invoke | Builtin::InvokeNamed | Builtin::TryInvoke => {
                Err("invalid IR: invocation requires VM dispatcher".into())
            }
            Builtin::CheckSchema | Builtin::RequireSchema => {
                let mismatch = super::schema::validate(&args[0], &args[1], || self.charge(1))?;
                if b == Builtin::RequireSchema {
                    if let Some(error) = mismatch {
                        return Err(format!("schema mismatch: {error}"));
                    }
                    Ok(args[0].clone())
                } else {
                    Ok(super::schema::result(args[0].clone(), mismatch))
                }
            }
            Builtin::ResultOk => Ok(super::schema::result(args[0].clone(), None)),
            Builtin::ResultError => Ok(super::schema::result(
                Value::Nothing,
                Some(coll::text(&args[0])?.to_owned()),
            )),
            Builtin::Length => match &args[0] {
                Value::List(xs) => Ok(Value::Integer(xs.len() as i64)),
                Value::Map(xs) => Ok(Value::Integer(xs.len() as i64)),
                Value::Text(s) => Ok(Value::Integer(s.chars().count() as i64)),
                v => Err(format!(
                    "LENGTH expects LIST, MAP or TEXT, got {}",
                    v.type_name()
                )),
            },
            Builtin::Range | Builtin::Sequence => {
                let start = integer(&args[0])?;
                let end = integer(&args[1])?;
                let inclusive = b == Builtin::Sequence;
                if end < start || (!inclusive && end == start) {
                    return Ok(Value::list(vec![]));
                }
                let len = end
                    .checked_sub(start)
                    .and_then(|n| n.checked_add(i64::from(inclusive)))
                    .ok_or("RANGE is too large")?;
                let len = usize::try_from(len).map_err(|_| "RANGE is too large")?;
                if len >= self.limits.max_value_items {
                    return Err("RANGE exceeds list size limit".into());
                }
                self.charge(len as u64)?;
                Ok(Value::list(
                    (0..len).map(|i| Value::Integer(start + i as i64)).collect(),
                ))
            }
            Builtin::Sum | Builtin::Product => {
                let Value::List(xs) = &args[0] else {
                    return Err(format!(
                        "{} expects LIST",
                        if b == Builtin::Sum { "SUM" } else { "PRODUCT" }
                    ));
                };
                let (mut total, op) = if b == Builtin::Sum {
                    (Value::Integer(0), Binary::Add)
                } else {
                    (Value::Integer(1), Binary::Multiply)
                };
                for x in xs.iter() {
                    self.charge(1)?;
                    if x.numeric().is_none() {
                        return Err(format!(
                            "{} expects numeric list items",
                            if b == Builtin::Sum { "SUM" } else { "PRODUCT" }
                        ));
                    }
                    total = binary(op, total, x.clone(), &self.limits)?;
                }
                Ok(total)
            }
            Builtin::Append => {
                let Value::List(xs) = &args[0] else {
                    return Err("APPEND expects LIST as first argument".into());
                };
                if xs.len() >= self.limits.max_value_items {
                    return Err("list size limit exceeded".into());
                }
                let mut result = xs.to_vec();
                result.push(args[1].clone());
                Ok(Value::list(result))
            }
            Builtin::Abs => match args[0] {
                Value::Integer(n) => n
                    .checked_abs()
                    .map(Value::Integer)
                    .ok_or_else(|| "integer overflow".into()),
                Value::Decimal(n) => finite(n.abs()),
                _ => Err("ABS expects a number".into()),
            },
            Builtin::Uppercase | Builtin::Lowercase => {
                let Value::Text(s) = &args[0] else {
                    return Err("UPPERCASE and LOWERCASE expect TEXT".into());
                };
                Ok(Value::text(if b == Builtin::Uppercase {
                    s.to_uppercase()
                } else {
                    s.to_lowercase()
                }))
            }
            Builtin::Input => {
                let input = self
                    .inputs
                    .get(self.input_pos)
                    .ok_or("INPUT requires another host-provided value")?;
                if input.len() > self.limits.max_text_bytes {
                    return Err("input text size limit exceeded".into());
                }
                self.input_pos += 1;
                Ok(Value::text(input))
            }
            Builtin::Text => Ok(Value::text(args[0].to_string())),
            Builtin::Number => match &args[0] {
                Value::Integer(_) | Value::Decimal(_) => Ok(args[0].clone()),
                Value::Text(s) => {
                    let s = s.trim();
                    if let Ok(i) = s.parse::<i64>() {
                        Ok(Value::Integer(i))
                    } else {
                        finite(
                            s.parse::<f64>()
                                .map_err(|_| "NUMBER expects numeric text")?,
                        )
                    }
                }
                _ => Err("NUMBER expects a numeric value or numeric TEXT".into()),
            },
            Builtin::Integer => match &args[0] {
                Value::Integer(_) => Ok(args[0].clone()),
                Value::Decimal(n)
                    if n.fract() == 0.0
                        && *n >= i64::MIN as f64
                        && *n < 9_223_372_036_854_775_808.0 =>
                {
                    Ok(Value::Integer(*n as i64))
                }
                Value::Text(s) => s
                    .trim()
                    .parse::<i64>()
                    .map(Value::Integer)
                    .map_err(|_| "INTEGER expects signed 64-bit integer text".into()),
                _ => Err("INTEGER requires an exact signed 64-bit integer".into()),
            },
            Builtin::Keys | Builtin::Values => {
                let Value::Map(xs) = &args[0] else {
                    return Err("KEYS and VALUES expect MAP".into());
                };
                Ok(Value::list(if b == Builtin::Keys {
                    xs.keys().map(Value::text).collect()
                } else {
                    xs.values().cloned().collect()
                }))
            }
            Builtin::Get => Ok(coll::lookup(&args[0], &args[1])?.unwrap_or(Value::Nothing)),
            Builtin::Contains => Ok(Value::Boolean(coll::contains(&args[0], &args[1])?)),
            Builtin::Remove => coll::remove(&args[0], &args[1]),
            Builtin::Merge => {
                let [Value::Map(a), Value::Map(b)] = args.as_slice() else {
                    return Err("MERGE expects two maps".into());
                };
                let mut result = (**a).clone();
                result.extend(b.iter().map(|(k, v)| (k.clone(), v.clone())));
                Ok(Value::map(result))
            }
            Builtin::Slice => coll::slice(&args[0], &args[1], &args[2]),
            Builtin::Split => {
                let (s, sep) = (coll::text(&args[0])?, coll::text(&args[1])?);
                if sep.is_empty() {
                    return Err("SPLIT separator must not be empty".into());
                }
                let mut xs = Vec::new();
                for piece in s.split(sep) {
                    if xs.len() + 1 >= self.limits.max_value_items {
                        return Err("SPLIT exceeds list size limit".into());
                    }
                    self.charge(1)?;
                    xs.push(Value::text(piece));
                }
                Ok(Value::list(xs))
            }
            Builtin::Join => {
                let Value::List(xs) = &args[0] else {
                    return Err("JOIN expects LIST".into());
                };
                let sep = coll::text(&args[1])?;
                let mut s = String::new();
                for (i, v) in xs.iter().enumerate() {
                    let part = coll::text(v)?;
                    let additional = part
                        .len()
                        .checked_add(if i > 0 { sep.len() } else { 0 })
                        .ok_or("text size limit exceeded")?;
                    if additional > self.limits.max_text_bytes.saturating_sub(s.len()) {
                        return Err("text size limit exceeded".into());
                    }
                    if i > 0 {
                        s.push_str(sep);
                    }
                    s.push_str(part);
                }
                Ok(Value::text(s))
            }
            Builtin::Trim => Ok(Value::text(coll::text(&args[0])?.trim())),
            Builtin::Replace => {
                let (s, from, to) = (
                    coll::text(&args[0])?,
                    coll::text(&args[1])?,
                    coll::text(&args[2])?,
                );
                if from.is_empty() {
                    return Err("REPLACE search text must not be empty".into());
                }
                let n = s.matches(from).count();
                let size =
                    s.len() as u128 - n as u128 * from.len() as u128 + n as u128 * to.len() as u128;
                if size > self.limits.max_text_bytes as u128 {
                    return Err("text size limit exceeded".into());
                }
                self.charge(n as u64)?;
                Ok(Value::text(s.replace(from, to)))
            }
            Builtin::Reverse => match &args[0] {
                Value::List(xs) => Ok(Value::list(xs.iter().rev().cloned().collect())),
                Value::Text(s) => Ok(Value::text(s.chars().rev().collect::<String>())),
                _ => Err("REVERSE expects LIST or TEXT".into()),
            },
            Builtin::Sort => {
                let Value::List(xs) = &args[0] else {
                    return Err("SORT expects LIST".into());
                };
                let numeric = xs.iter().all(|v| v.numeric().is_some());
                if !numeric && !xs.iter().all(|v| matches!(v, Value::Text(_))) {
                    return Err("SORT expects a list of numbers or a list of text".into());
                }
                self.charge(
                    (xs.len() as u64)
                        .saturating_mul((usize::BITS - xs.len().leading_zeros()) as u64),
                )?;
                let mut copy = xs.to_vec();
                copy.sort_by(|a, b| {
                    if numeric {
                        numeric_cmp(a, b).unwrap()
                    } else {
                        coll::text(a).unwrap().cmp(coll::text(b).unwrap())
                    }
                });
                Ok(Value::list(copy))
            }
            Builtin::TypeOf => Ok(Value::text(args[0].type_name())),
            Builtin::Span => {
                let v = coll::span(
                    integer(&args[0])?,
                    integer(&args[1])?,
                    integer(&args[2])?,
                    &self.limits,
                )?;
                if let Value::List(xs) = &v {
                    self.charge(xs.len() as u64)?;
                }
                Ok(v)
            }
            Builtin::Items => coll::iterable(&args[0], &self.limits),
            Builtin::Floor | Builtin::Ceil | Builtin::Round => {
                if let Value::Integer(n) = args[0] {
                    return Ok(Value::Integer(n));
                }
                let n = args[0].numeric().ok_or("rounding expects a number")?;
                let n = match b {
                    Builtin::Floor => n.floor(),
                    Builtin::Ceil => n.ceil(),
                    _ => n.round(),
                };
                if n < i64::MIN as f64 || n >= 9_223_372_036_854_775_808.0 {
                    return Err("integer overflow".into());
                }
                Ok(Value::Integer(n as i64))
            }
            Builtin::Power => {
                if let (Value::Integer(a), Value::Integer(b)) = (&args[0], &args[1]) {
                    if *b >= 0 {
                        if *b > u32::MAX as i64 {
                            return match *a {
                                0 => Ok(Value::Integer(0)),
                                1 => Ok(Value::Integer(1)),
                                -1 => Ok(Value::Integer(if b % 2 == 0 { 1 } else { -1 })),
                                _ => Err("integer overflow".into()),
                            };
                        }
                        return a
                            .checked_pow(*b as u32)
                            .map(Value::Integer)
                            .ok_or_else(|| "integer overflow".into());
                    }
                }
                finite(
                    args[0]
                        .numeric()
                        .ok_or("POWER expects numbers")?
                        .powf(args[1].numeric().ok_or("POWER expects numbers")?),
                )
            }
            Builtin::Quotient => {
                let (a, b) = (integer(&args[0])?, integer(&args[1])?);
                if b == 0 {
                    return Err("division by zero".into());
                }
                a.checked_div(b)
                    .map(Value::Integer)
                    .ok_or_else(|| "integer overflow".into())
            }
            Builtin::Find => {
                let pos = match &args[0] {
                    Value::List(xs) => xs.iter().position(|v| equal(v, &args[1])),
                    Value::Text(s) => s
                        .find(coll::text(&args[1])?)
                        .map(|i| s[..i].chars().count()),
                    _ => return Err("FIND expects LIST or TEXT".into()),
                };
                Ok(pos.map_or(Value::Nothing, |i| Value::Integer(i as i64)))
            }
            Builtin::Collide => super::physics::collide(&args[0], &args[1]),
            Builtin::MotionStep => super::physics::motion(&args[0], &args[1]),
            Builtin::TensorCreate
            | Builtin::TensorOp
            | Builtin::Stats
            | Builtin::TableOp
            | Builtin::BarChart => super::numeric::execute(b, &args, |n| self.charge(n)),
            Builtin::DateOp
            | Builtin::DecimalOp
            | Builtin::BytesEncode
            | Builtin::BytesDecode
            | Builtin::BinaryRead
            | Builtin::BinaryPack
            | Builtin::Bitwise
            | Builtin::Graphemes
            | Builtin::RegexFind
            | Builtin::RegexReplace => super::data_ops::execute(b, &args, |n| self.charge(n)),
            Builtin::HostExtension
            | Builtin::ProcessRun
            | Builtin::ProcessPipeline
            | Builtin::FileRead
            | Builtin::FileWrite
            | Builtin::FileReplace
            | Builtin::CsvPage
            | Builtin::RegexPage
            | Builtin::XlsxRead
            | Builtin::XlsxWrite
            | Builtin::CsvParse
            | Builtin::JsonParse
            | Builtin::JsonStringify
            | Builtin::HttpGet
            | Builtin::HttpPost
            | Builtin::HttpPage
            | Builtin::DbQuery
            | Builtin::DbExecute
            | Builtin::DbTransaction
            | Builtin::JobEnqueue
            | Builtin::JobClaim
            | Builtin::JobComplete
            | Builtin::JobRetry
            | Builtin::JobCancel
            | Builtin::CsvStringify => unreachable!("handled by host dispatch"),
        }
    }
}
pub(super) fn integer(v: &Value) -> Result<i64, String> {
    if let Value::Integer(n) = v {
        Ok(*n)
    } else {
        Err(format!("expected INTEGER, got {}", v.type_name()))
    }
}
fn boolean(v: &Value) -> Result<bool, String> {
    if let Value::Boolean(b) = v {
        Ok(*b)
    } else {
        Err(format!("expected BOOLEAN, got {}", v.type_name()))
    }
}
fn finite(v: f64) -> Result<Value, String> {
    if v.is_finite() {
        Ok(Value::Decimal(v))
    } else {
        Err("non-finite numeric result".into())
    }
}
fn unary(op: Unary, v: Value) -> Result<Value, String> {
    match op {
        Unary::Not => Ok(Value::Boolean(!boolean(&v)?)),
        Unary::Negate => match v {
            Value::Integer(n) => n
                .checked_neg()
                .map(Value::Integer)
                .ok_or("integer overflow".into()),
            Value::Decimal(n) => finite(-n),
            _ => Err("negation expects a number".into()),
        },
    }
}
// Compare an exact i64 with a finite IEEE decimal without losing integer precision.
fn int_decimal(i: i64, d: f64) -> Ordering {
    if d >= 9_223_372_036_854_775_808.0 {
        return Ordering::Less;
    }
    if d < i64::MIN as f64 {
        return Ordering::Greater;
    }
    match i.cmp(&(d as i64)) {
        Ordering::Equal if d.fract() > 0.0 => Ordering::Less,
        Ordering::Equal if d.fract() < 0.0 => Ordering::Greater,
        ord => ord,
    }
}
fn numeric_cmp(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Integer(a), Value::Integer(b)) => Some(a.cmp(b)),
        (Value::Decimal(a), Value::Decimal(b)) => a.partial_cmp(b),
        (Value::Integer(a), Value::Decimal(b)) => Some(int_decimal(*a, *b)),
        (Value::Decimal(a), Value::Integer(b)) => Some(int_decimal(*b, *a).reverse()),
        _ => None,
    }
}
pub(super) fn equal(a: &Value, b: &Value) -> bool {
    if let Some(ord) = numeric_cmp(a, b) {
        return ord == Ordering::Equal;
    }
    match (a, b) {
        (Value::List(a), Value::List(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| equal(a, b))
        }
        (Value::Map(a), Value::Map(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|((ak, av), (bk, bv))| ak == bk && equal(av, bv))
        }
        _ => a == b,
    }
}
fn binary(op: Binary, a: Value, b: Value, limits: &Limits) -> Result<Value, String> {
    use Binary::*;
    match op {
        Equal => return Ok(Value::Boolean(equal(&a, &b))),
        NotEqual => return Ok(Value::Boolean(!equal(&a, &b))),
        Greater | GreaterEqual | Less | LessEqual => {
            let ord = numeric_cmp(&a, &b)
                .or_else(|| match (&a, &b) {
                    (Value::Text(a), Value::Text(b)) => Some(a.cmp(b)),
                    _ => None,
                })
                .ok_or("ordering requires two numbers or two TEXT values")?;
            return Ok(Value::Boolean(match op {
                Greater => ord.is_gt(),
                GreaterEqual => !ord.is_lt(),
                Less => ord.is_lt(),
                LessEqual => !ord.is_gt(),
                _ => unreachable!(),
            }));
        }
        In => return Ok(Value::Boolean(coll::contains(&b, &a)?)),
        And | Or | Coalesce => {
            return Err(
                "invalid IR: logical operators must be lowered to short-circuit branches".into(),
            )
        }
        Add => match (&a, &b) {
            (Value::Text(a), Value::Text(b)) => {
                if b.len() > limits.max_text_bytes.saturating_sub(a.len()) {
                    return Err("text size limit exceeded".into());
                }
                let mut s = String::with_capacity(a.len() + b.len());
                s.push_str(a);
                s.push_str(b);
                return Ok(Value::text(s));
            }
            (Value::List(a), Value::List(b)) => {
                if b.len() > limits.max_value_items.saturating_sub(a.len()) {
                    return Err("list size limit exceeded".into());
                }
                let mut result = a.to_vec();
                result.extend(b.iter().cloned());
                return Ok(Value::list(result));
            }
            _ => {}
        },
        _ => {}
    }
    if let (Value::Integer(a), Value::Integer(b)) = (&a, &b) {
        if op != Divide {
            if op == Modulo && *b == 0 {
                return Err("division by zero".into());
            }
            let value = match op {
                Add => a.checked_add(*b),
                Subtract => a.checked_sub(*b),
                Multiply => a.checked_mul(*b),
                Modulo => a.checked_rem(*b),
                _ => unreachable!(),
            };
            return value.map(Value::Integer).ok_or("integer overflow".into());
        }
    }
    let x = a
        .numeric()
        .ok_or_else(|| format!("arithmetic expects numeric operands, got {}", a.type_name()))?;
    let y = b
        .numeric()
        .ok_or_else(|| format!("arithmetic expects numeric operands, got {}", b.type_name()))?;
    if matches!(op, Divide | Modulo) && y == 0.0 {
        return Err("division by zero".into());
    }
    finite(match op {
        Add => x + y,
        Subtract => x - y,
        Multiply => x * y,
        Divide => x / y,
        Modulo => x % y,
        _ => unreachable!(),
    })
}
pub fn execute(
    program: &ir::Program,
    inputs: &[String],
    limits: Limits,
) -> Result<Execution, Diagnostic> {
    execute_with_host(program, inputs, limits, &mut DeniedHost)
}
/// Execution with an explicitly supplied host. The ordinary execute() denies all host capabilities.
pub fn execute_with_host(
    program: &ir::Program,
    inputs: &[String],
    limits: Limits,
    host: &mut dyn Host,
) -> Result<Execution, Diagnostic> {
    execute_entry_impl(program, None, vec![], inputs, limits, host, None, None)
}
/// Run a declared public function with typed values under the same VM and limits.
pub fn execute_function(
    program: &ir::Program,
    name: &str,
    args: Vec<Value>,
    limits: Limits,
) -> Result<Execution, Diagnostic> {
    execute_function_with_host(program, name, args, limits, &mut DeniedHost)
}
/// Embedders may supply a trusted host to a named public function.
pub fn execute_function_with_host(
    program: &ir::Program,
    name: &str,
    args: Vec<Value>,
    limits: Limits,
    host: &mut dyn Host,
) -> Result<Execution, Diagnostic> {
    execute_function_controlled(program, name, args, limits, host, None)
}
/// Trusted embedding cancellation flag is checked at instruction and resource charges.
/// An in-flight external host operation remains subject to its own I/O bound.
pub fn execute_function_controlled(
    program: &ir::Program,
    name: &str,
    args: Vec<Value>,
    limits: Limits,
    host: &mut dyn Host,
    cancelled: Option<&std::sync::atomic::AtomicBool>,
) -> Result<Execution, Diagnostic> {
    let upper = name.to_ascii_uppercase();
    if upper.starts_with("ALPHA_PRIVATE_") {
        return Err(Diagnostic::new(1, "private function is not public"));
    }
    let id = program
        .functions
        .iter()
        .position(|f| f.name == upper)
        .ok_or_else(|| Diagnostic::new(1, format!("unknown public function {name}")))?;
    execute_entry_impl(program, Some(id), args, &[], limits, host, cancelled, None)
}
pub fn execute_profiled(
    program: &ir::Program,
    inputs: &[String],
    limits: Limits,
) -> Result<(Execution, ExecutionProfile), Diagnostic> {
    let mut profile = ExecutionProfile::default();
    let result = execute_entry_impl(
        program,
        None,
        vec![],
        inputs,
        limits,
        &mut DeniedHost,
        None,
        Some(&mut profile),
    )?;
    Ok((result, profile))
}
#[allow(clippy::too_many_arguments)]
fn execute_entry_impl(
    program: &ir::Program,
    entry: Option<usize>,
    args: Vec<Value>,
    inputs: &[String],
    limits: Limits,
    host: &mut dyn Host,
    cancelled: Option<&std::sync::atomic::AtomicBool>,
    profile: Option<&mut ExecutionProfile>,
) -> Result<Execution, Diagnostic> {
    if program.version != ir::IR_VERSION {
        return Err(Diagnostic::new(1, "unsupported Core IR version"));
    }
    if limits.max_call_depth == 0 {
        return Err(Diagnostic::new(1, "call depth limit must be at least one"));
    }
    let function = entry.map_or(&program.main, |id| &program.functions[id]);
    let frame = Frame::new(entry, function, 0, args.clone()).map_err(|e| Diagnostic::new(1, e))?;
    let mut vm = Vm {
        frames: vec![frame],
        stack: vec![],
        output: String::new(),
        inputs,
        host,
        host_calls: 0,
        input_pos: 0,
        remaining: limits.max_steps,
        limits,
        cancelled,
        profile,
    };
    for arg in &args {
        vm.validate(arg).map_err(|e| Diagnostic::new(1, e))?;
    }
    loop {
        if let Some(p) = vm.profile.as_deref_mut() {
            p.peak_call_depth = p.peak_call_depth.max(vm.frames.len());
        }
        let frame = vm.frames.last_mut().unwrap();
        let f = frame.id.map_or(&program.main, |id| &program.functions[id]);
        let ins = f
            .code
            .get(frame.pc)
            .ok_or_else(|| Diagnostic::new(1, "invalid IR: instruction pointer outside function"))?
            .clone();
        frame.pc += 1;
        if let Some(p) = vm.profile.as_deref_mut() {
            p.instructions += 1;
            *p.functions.entry(f.name.clone()).or_default() += 1;
        }
        if let Some(value) = vm
            .step(program, f, ins.op)
            .map_err(|e| Diagnostic::new(ins.line, format!("runtime error in {}: {e}", f.name)))?
        {
            if let Some(p) = vm.profile.as_deref_mut() {
                p.host_calls = vm.host_calls;
            }
            return Ok(Execution {
                output: vm.output,
                return_value: value,
                steps: limits.max_steps - vm.remaining,
                inputs_consumed: vm.input_pos,
            });
        }
    }
}
