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
            CsvPage, CsvParse, CsvStringify, DbExecute, DbQuery, DbTransaction, FileRead,
            FileReplace, FileWrite, HostExtension, HttpGet, HttpPage, HttpPost, JobCancel,
            JobClaim, JobComplete, JobEnqueue, JobRetry, JsonParse, JsonStringify, ProcessPipeline,
            ProcessRun, RegexPage, XlsxRead, XlsxWrite,
        };
        use Type::*;
        let (parameters, returns, permission): (&'static [Type], Type, &'static str) = match self {
            FileRead => (&[Text], Text, "file.read"),
            ProcessRun => (&[Text, Text], Map, "process.run"),
            ProcessPipeline => (&[List, Text], List, "process.pipeline"),
            FileWrite => (&[Text, Text], Integer, "file.create"),
            FileReplace => (&[Text, Text, Text], Integer, "file.replace"),
            CsvPage => (&[Text, Integer, Integer], Map, "file.csv_page"),
            RegexPage => (&[Text, Text, Integer, Integer], Map, "file.regex_page"),
            XlsxRead => (&[Text, Text, Map], Map, "file.xlsx_read"),
            XlsxWrite => (&[Text, Text, List], Integer, "file.xlsx_create"),
            CsvParse => (&[Text], List, "format.csv"),
            CsvStringify => (&[List, List], Text, "format.csv"),
            JsonParse => (&[Text], Any, "format.json"),
            JsonStringify => (&[Any], Text, "format.json"),
            HttpGet => (&[Text], Map, "http.get"),
            HttpPost => (&[Text, Text], Map, "http.post"),
            HttpPage => (&[Text, Text, Integer], Map, "http.page"),
            DbQuery => (&[Text, List], List, "db.query"),
            DbExecute => (&[Text, List], Integer, "db.execute"),
            DbTransaction => (&[Text, List], List, "db.transaction"),
            JobEnqueue => (&[Text, Text, Any], Map, "job.enqueue"),
            JobClaim => (&[Text], Any, "job.claim"),
            JobComplete => (&[Text, Text], Boolean, "job.complete"),
            JobRetry => (&[Text, Text], Boolean, "job.retry"),
            JobCancel => (&[Text, Text], Boolean, "job.cancel"),
            HostExtension => (&[Text, List], Any, "extension.call"),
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

/// Versioned extension aliases are explicitly registered by a trusted embedding
/// application, never loaded from Alpha source or a portable file.
type ExtensionFn<'a> = Box<dyn FnMut(&[Value]) -> Result<Value, String> + 'a>;
struct Extension<'a> {
    parameters: Vec<Type>,
    returns: Type,
    call: ExtensionFn<'a>,
}
pub struct ExtensionHost<'a> {
    base: &'a mut dyn Host,
    entries: std::collections::BTreeMap<String, Extension<'a>>,
}
impl<'a> ExtensionHost<'a> {
    pub fn new(base: &'a mut dyn Host) -> Self {
        Self {
            base,
            entries: Default::default(),
        }
    }
    /// Registration itself is the trusted caller's explicit grant. The version
    /// is part of the exact alias; no wildcard matching or implicit imports.
    pub fn register(
        &mut self,
        alias: &str,
        parameters: Vec<Type>,
        returns: Type,
        call: impl FnMut(&[Value]) -> Result<Value, String> + 'a,
    ) -> Result<(), String> {
        let Some((name, version)) = alias.rsplit_once('@') else {
            return Err("extension alias requires @version".into());
        };
        if name.is_empty()
            || alias.len() > 128
            || !name.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
            })
            || !version.parse::<u32>().is_ok_and(|v| v > 0)
            || parameters.len() > 32
            || self.entries.len() >= 128
            || self.entries.contains_key(alias)
        {
            return Err("invalid or duplicate extension grant".into());
        }
        self.entries.insert(
            alias.to_owned(),
            Extension {
                parameters,
                returns,
                call: Box::new(call),
            },
        );
        Ok(())
    }
}
impl Host for ExtensionHost<'_> {
    fn call(&mut self, operation: Builtin, args: &[Value]) -> Result<Value, String> {
        if operation != Builtin::HostExtension {
            return self.base.call(operation, args);
        }
        let [Value::Text(alias), Value::List(values)] = args else {
            return Err("extension requires alias and argument LIST".into());
        };
        let grant = self
            .entries
            .get_mut(alias.as_ref())
            .ok_or("host extension denied: exact versioned grant required")?;
        if values.len() != grant.parameters.len()
            || values
                .iter()
                .zip(&grant.parameters)
                .any(|(v, t)| !t.accepts(v))
        {
            return Err("extension argument contract mismatch".into());
        }
        let value = (grant.call)(values)?;
        if !grant.returns.accepts(&value) {
            return Err("extension return contract mismatch".into());
        }
        // The VM enforces the usual value, text, depth and execution budgets
        // upon return. The trusted adapter must bound its own external work.
        Ok(value)
    }
}
