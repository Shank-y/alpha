//! Host-independent value and type model for the general-purpose Alpha runtime.
use std::{collections::BTreeMap, fmt, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Any,
    Integer,
    Number,
    Text,
    Boolean,
    List,
    Map,
    Nothing,
}
impl Type {
    pub fn accepts(self, value: &Value) -> bool {
        matches!(
            (self, value),
            (Self::Any, _)
                | (Self::Integer, Value::Integer(_))
                | (Self::Number, Value::Integer(_) | Value::Decimal(_))
                | (Self::Text, Value::Text(_))
                | (Self::Boolean, Value::Boolean(_))
                | (Self::List, Value::List(_))
                | (Self::Map, Value::Map(_))
                | (Self::Nothing, Value::Nothing)
        )
    }
}
impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Any => "ANY",
            Self::Integer => "INTEGER",
            Self::Number => "NUMBER",
            Self::Text => "TEXT",
            Self::Boolean => "BOOLEAN",
            Self::List => "LIST",
            Self::Map => "MAP",
            Self::Nothing => "NOTHING",
        })
    }
}
/// Integer arithmetic is checked i64. Decimal arithmetic is finite IEEE 754 f64.
/// Text and lists are immutable, shared values; copying a binding is inexpensive.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Integer(i64),
    Decimal(f64),
    Text(Arc<str>),
    Boolean(bool),
    List(Arc<[Value]>),
    Map(Arc<BTreeMap<Arc<str>, Value>>),
    Nothing,
}
impl Value {
    pub fn text(value: impl AsRef<str>) -> Self {
        Self::Text(Arc::from(value.as_ref()))
    }
    pub fn list(values: Vec<Self>) -> Self {
        Self::List(values.into())
    }
    pub fn map(values: BTreeMap<Arc<str>, Self>) -> Self {
        Self::Map(Arc::new(values))
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Integer(_) => "INTEGER",
            Self::Decimal(_) => "NUMBER",
            Self::Text(_) => "TEXT",
            Self::Boolean(_) => "BOOLEAN",
            Self::List(_) => "LIST",
            Self::Map(_) => "MAP",
            Self::Nothing => "NOTHING",
        }
    }
    pub(crate) fn numeric(&self) -> Option<f64> {
        match self {
            Self::Integer(n) => Some(*n as f64),
            Self::Decimal(n) => Some(*n),
            _ => None,
        }
    }
}
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(n) => write!(f, "{n}"),
            Self::Decimal(n) => write!(f, "{n}"),
            Self::Text(s) => f.write_str(s),
            Self::Boolean(b) => f.write_str(if *b { "TRUE" } else { "FALSE" }),
            Self::Nothing => f.write_str("NOTHING"),
            Self::Map(xs) => {
                f.write_str("{")?;
                for (i, (k, v)) in xs.iter().enumerate() {
                    if i != 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{k:?}: ")?;
                    if let Self::Text(s) = v {
                        write!(f, "{s:?}")?;
                    } else {
                        write!(f, "{v}")?;
                    }
                }
                f.write_str("}")
            }
            Self::List(xs) => {
                f.write_str("[")?;
                for (i, x) in xs.iter().enumerate() {
                    if i != 0 {
                        f.write_str(", ")?;
                    }
                    if let Self::Text(s) = x {
                        write!(f, "{s:?}")?;
                    } else {
                        write!(f, "{x}")?;
                    }
                }
                f.write_str("]")
            }
        }
    }
}
