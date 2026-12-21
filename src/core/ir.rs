//! Alpha Core IR v1: backend-independent typed stack instructions.
use super::{
    ast::{Binary, Unary},
    value::{Type, Value},
};
pub const IR_VERSION: u16 = 1;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Length,
    Range,
    Sum,
    Append,
    Abs,
    Uppercase,
    Lowercase,
    Input,
    Text,
    Number,
    Integer,
    Product,
    Sequence,
}
impl Builtin {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "LENGTH" => Self::Length,
            "RANGE" => Self::Range,
            "SUM" => Self::Sum,
            "APPEND" => Self::Append,
            "ABS" => Self::Abs,
            "UPPERCASE" => Self::Uppercase,
            "LOWERCASE" => Self::Lowercase,
            "INPUT" => Self::Input,
            "TEXT" => Self::Text,
            "NUMBER" => Self::Number,
            "INTEGER" => Self::Integer,
            "PRODUCT" => Self::Product,
            "SEQUENCE" => Self::Sequence,
            _ => return None,
        })
    }
    pub const fn arity(self) -> usize {
        match self {
            Self::Range | Self::Append | Self::Sequence => 2,
            Self::Input => 0,
            _ => 1,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Callable {
    User(usize),
    Builtin(Builtin),
}
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Push(Value),
    Load(usize),
    Declare(usize),
    Store(usize),
    Pop,
    Unary(Unary),
    Binary(Binary),
    Index,
    MakeList(usize),
    CheckRepeat,
    AssertBoolean,
    Jump(usize),
    JumpIfFalse(usize),
    JumpIfTrue(usize),
    Call(Callable, usize),
    Print(usize),
    Return,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
    pub op: Op,
    pub line: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub name: String,
    pub ty: Type,
    pub constant: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub(crate) name: String,
    pub(crate) params: usize,
    pub(crate) returns: Type,
    pub(crate) slots: Vec<Slot>,
    pub(crate) code: Vec<Instruction>,
}
impl Function {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn parameters(&self) -> usize {
        self.params
    }
    pub fn returns(&self) -> Type {
        self.returns
    }
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }
    pub fn instructions(&self) -> &[Instruction] {
        &self.code
    }
}
/// Compiler-produced IR. Fields are private to prevent invalid bytecode injection through the safe API.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub(crate) version: u16,
    pub(crate) name: String,
    pub(crate) main: Function,
    pub(crate) functions: Vec<Function>,
}
impl Program {
    pub fn version(&self) -> u16 {
        self.version
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn main(&self) -> &Function {
        &self.main
    }
    pub fn functions(&self) -> &[Function] {
        &self.functions
    }
}
