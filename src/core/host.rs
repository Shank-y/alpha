//! The compiler and VM know capability signatures, never OS permissions or credentials.
use super::{
    ir::Builtin,
    value::{Type, Value},
};

#[derive(Debug, Clone, Copy)]
pub struct HostSignature {
    pub parameters: &'static [Type],
    pub returns: Type,
    pub permission: &'static str,
}
impl Builtin {
    pub const fn host_signature(self) -> Option<HostSignature> {
        use Builtin::{
            CsvParse, CsvStringify, DbExecute, DbQuery, FileRead, FileWrite, HttpGet, HttpPost,
            JsonParse, JsonStringify,
        };
        use Type::*;
        let (parameters, returns, permission): (&'static [Type], Type, &'static str) = match self {
            FileRead => (&[Text], Text, "file.read"),
            FileWrite => (&[Text, Text], Integer, "file.create"),
            CsvParse => (&[Text], List, "format.csv"),
            CsvStringify => (&[List, List], Text, "format.csv"),
            JsonParse => (&[Text], Any, "format.json"),
            JsonStringify => (&[Any], Text, "format.json"),
            HttpGet => (&[Text], Map, "http.get"),
            HttpPost => (&[Text, Text], Map, "http.post"),
            DbQuery => (&[Text, List], List, "db.query"),
            DbExecute => (&[Text, List], Integer, "db.execute"),
            _ => return None,
        };
        Some(HostSignature {
            parameters,
            returns,
            permission,
        })
    }
}

/// Embedders supply a trusted implementation. Operations receive values, not shell commands.
pub trait Host {
    fn call(&mut self, operation: Builtin, args: &[Value]) -> Result<Value, String>;
}

/// Default execution has no external access, even for decoded portable files.
pub struct DeniedHost;
impl Host for DeniedHost {
    fn call(&mut self, operation: Builtin, _args: &[Value]) -> Result<Value, String> {
        let permission = operation
            .host_signature()
            .map_or("unknown", |s| s.permission);
        Err(format!(
            "host capability denied: {permission}; explicit host configuration required"
        ))
    }
}
