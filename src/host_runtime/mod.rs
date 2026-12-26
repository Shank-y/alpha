//! Opt-in host adapter. Alpha code receives aliases, never unbounded paths, URLs, SQL or credentials.
pub(crate) mod formats;
mod sqlite;
use crate::core::{host::Host, ir::Builtin, value::Value};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    time::Duration,
};
use url::{Host as UrlHost, Url};

const MAX_BYTES: usize = 1_048_576;
const MAX_ROWS: usize = 1_000;
const MAX_COLUMNS: usize = 128;
const MAX_GRANTS: usize = 128;
type Result<T> = std::result::Result<T, String>;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Policy {
    formats: bool,
    files: Vec<FileGrant>,
    http: Vec<HttpGrant>,
    database: Vec<DatabaseGrant>,
    transactions: Vec<TransactionGrant>,
    migrations: Vec<MigrationGrant>,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum FileMode {
    Read,
    Create,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileGrant {
    alias: String,
    path: PathBuf,
    mode: FileMode,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
enum Method {
    Get,
    Post,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HttpGrant {
    alias: String,
    url: String,
    method: Method,
    #[serde(default)]
    allow_loopback_http: bool,
    #[serde(default)]
    bearer_env: Option<String>,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum DbMode {
    Query,
    Execute,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DatabaseGrant {
    alias: String,
    path: PathBuf,
    mode: DbMode,
    sql: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TransactionGrant {
    alias: String,
    path: PathBuf,
    steps: Vec<TransactionStep>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TransactionStep {
    sql: String,
    mode: DbMode,
    #[serde(default)]
    expected_rows: Option<u64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationGrant {
    alias: String,
    path: PathBuf,
    statements: Vec<String>,
}
/// Caller-held policy: never load one from an Alpha source/portable file automatically.
pub struct HostRuntime {
    root: PathBuf,
    policy: Policy,
    agent: ureq::Agent,
}
impl HostRuntime {
    pub fn load(path: &Path) -> Result<Self> {
        let path = fs::canonicalize(path).map_err(|_| "cannot open host policy")?;
        let root = path
            .parent()
            .ok_or("host policy has no parent")?
            .to_path_buf();
        let policy: Policy = serde_json::from_str(&read_file(&path)?)
            .map_err(|e| format!("invalid host policy: {e}"))?;
        if policy.files.len()
            + policy.http.len()
            + policy.database.len()
            + policy.transactions.len()
            + policy.migrations.len()
            > MAX_GRANTS
        {
            return Err("too many host grants".into());
        }
        let mut aliases = HashSet::new();
        for alias in policy
            .files
            .iter()
            .map(|g| &g.alias)
            .chain(policy.http.iter().map(|g| &g.alias))
            .chain(policy.database.iter().map(|g| &g.alias))
            .chain(policy.transactions.iter().map(|g| &g.alias))
            .chain(policy.migrations.iter().map(|g| &g.alias))
        {
            if alias.is_empty()
                || alias.len() > 64
                || !alias
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                || !aliases.insert(alias)
            {
                return Err("invalid or duplicate host alias".into());
            }
        }
        for f in &policy.files {
            validate_relative(&f.path)?;
        }
        for d in &policy.database {
            validate_relative(&d.path)?;
            sqlite::validate_statement(d)?;
        }
        for t in &policy.transactions {
            validate_relative(&t.path)?;
            if t.steps.is_empty() || t.steps.len() > 32 {
                return Err("invalid transaction step count".into());
            }
            for step in &t.steps {
                sqlite::validate_sql(&step.sql, &step.mode)?;
                if step.mode == DbMode::Query && step.expected_rows.is_some() {
                    return Err("expected_rows only allowed for writes".into());
                }
            }
        }
        for m in &policy.migrations {
            validate_relative(&m.path)?;
            sqlite::validate_migration(m)?;
        }
        for h in &policy.http {
            validate_url(h)?;
        }
        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .try_proxy_from_env(false)
            .timeout(Duration::from_secs(10))
            .timeout_connect(Duration::from_secs(5))
            .build();
        Ok(Self {
            root,
            policy,
            agent,
        })
    }
    fn file(&self, alias: &str, mode: FileMode) -> Result<PathBuf> {
        let grant = self
            .policy
            .files
            .iter()
            .find(|g| g.alias == alias && g.mode == mode)
            .ok_or("file capability denied: alias or mode not granted")?;
        resolve(&self.root, &grant.path, mode == FileMode::Create)
    }
    fn http(&self, alias: &str, method: Method, body: Option<&str>) -> Result<Value> {
        let grant = self
            .policy
            .http
            .iter()
            .find(|g| g.alias == alias && g.method == method)
            .ok_or("HTTP capability denied: alias or method not granted")?;
        if let Some(body) = body {
            formats::parse_json(body)?;
        }
        let mut req = match method {
            Method::Get => self.agent.get(&grant.url),
            Method::Post => self.agent.post(&grant.url),
        }
        .set("Accept", "application/json, text/plain");
        if let Some(name) = &grant.bearer_env {
            let token = std::env::var(name).map_err(|_| "granted bearer token unavailable")?;
            if token.is_empty() || token.bytes().any(|b| !(33..=126).contains(&b)) {
                return Err("invalid granted bearer token".into());
            }
            req = req.set("Authorization", &format!("Bearer {token}"));
        }
        let response = match body {
            Some(s) => req.set("Content-Type", "application/json").send_string(s),
            None => req.call(),
        };
        let response = match response {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(ureq::Error::Transport(_)) => {
                return Err("HTTP transport failed or timed out".into())
            }
        };
        let status = response.status();
        if (300..400).contains(&status) {
            return Err("HTTP redirects are not allowed".into());
        }
        let text = read_bounded(response.into_reader())?;
        Ok(map([
            ("status", Value::Integer(status.into())),
            ("body", Value::text(text)),
        ]))
    }
    fn transaction(&self, alias: &str, parameters: &Value) -> Result<Value> {
        let grant = self
            .policy
            .transactions
            .iter()
            .find(|g| g.alias == alias)
            .ok_or("database transaction capability denied")?;
        let path = resolve(&self.root, &grant.path, false)?;
        sqlite::transaction(&path, grant, parameters)
    }
    /// Explicit operator action only; migrations cannot be invoked by Alpha code.
    pub fn migrate(&self, alias: &str) -> Result<bool> {
        let grant = self
            .policy
            .migrations
            .iter()
            .find(|g| g.alias == alias)
            .ok_or("migration grant not found")?;
        let path = resolve(&self.root, &grant.path, false)?;
        sqlite::migrate(&path, grant)
    }
    fn db(&self, alias: &str, mode: DbMode, params: &Value) -> Result<Value> {
        let grant = self
            .policy
            .database
            .iter()
            .find(|g| g.alias == alias && g.mode == mode)
            .ok_or("database capability denied: alias or mode not granted")?;
        let path = resolve(&self.root, &grant.path, false)?;
        sqlite::execute(&path, grant, params)
    }
}
impl Host for HostRuntime {
    fn call(&mut self, b: Builtin, args: &[Value]) -> Result<Value> {
        if args.len() != b.arity() {
            return Err("invalid host operation arity".into());
        }
        use Builtin::*;
        match b {
            FileRead => Ok(Value::text(read_file(
                &self.file(text(&args[0])?, FileMode::Read)?,
            )?)),
            FileWrite => {
                let path = self.file(text(&args[0])?, FileMode::Create)?;
                let content = text(&args[1])?;
                if content.len() > MAX_BYTES {
                    return Err("file exceeds host byte limit".into());
                }
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .map_err(|_| "file create failed; existing files cannot be overwritten")?;
                if file.write_all(content.as_bytes()).is_err() || file.sync_all().is_err() {
                    drop(file);
                    let _ = fs::remove_file(path);
                    return Err("file write failed".into());
                }
                Ok(Value::Integer(content.len() as i64))
            }
            HttpGet => self.http(text(&args[0])?, Method::Get, None),
            HttpPost => self.http(text(&args[0])?, Method::Post, Some(text(&args[1])?)),
            DbQuery => self.db(text(&args[0])?, DbMode::Query, &args[1]),
            DbExecute => self.db(text(&args[0])?, DbMode::Execute, &args[1]),
            DbTransaction => self.transaction(text(&args[0])?, &args[1]),
            CsvParse | CsvStringify | JsonParse | JsonStringify if !self.policy.formats => {
                Err("format capability denied: enable formats in host policy".into())
            }
            CsvParse => formats::parse_csv(text(&args[0])?),
            CsvStringify => formats::to_csv(&args[0], &args[1]),
            JsonParse => formats::parse_json(text(&args[0])?),
            JsonStringify => formats::to_json(&args[0]),
            _ => Err("not a host capability".into()),
        }
    }
}
fn text(v: &Value) -> Result<&str> {
    if let Value::Text(s) = v {
        Ok(s)
    } else {
        Err("host expects TEXT".into())
    }
}
fn list(v: &Value) -> Result<&[Value]> {
    if let Value::List(xs) = v {
        Ok(xs)
    } else {
        Err("host expects LIST".into())
    }
}
fn map<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::map(
        pairs
            .into_iter()
            .map(|(k, v)| (k.into(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}
fn read_bounded(reader: impl Read) -> Result<String> {
    let mut bytes = Vec::new();
    reader
        .take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "host read failed")?;
    if bytes.len() > MAX_BYTES {
        return Err("host byte limit exceeded".into());
    }
    String::from_utf8(bytes).map_err(|_| "host data must be UTF-8".into())
}
fn read_file(path: &Path) -> Result<String> {
    if !fs::metadata(path)
        .map_err(|_| "file metadata unavailable")?
        .is_file()
    {
        return Err("host requires a regular file".into());
    }
    let file = File::open(path).map_err(|_| "file read failed")?;
    if !file
        .metadata()
        .map_err(|_| "file metadata unavailable")?
        .is_file()
    {
        return Err("host requires a regular file".into());
    }
    read_bounded(file)
}
fn validate_relative(path: &Path) -> Result<()> {
    if path.as_os_str().is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_)))
    {
        return Err("host path must be relative without parent traversal".into());
    }
    Ok(())
}
fn resolve(root: &Path, relative: &Path, create: bool) -> Result<PathBuf> {
    validate_relative(relative)?;
    let mut path = root.to_path_buf();
    let components: Vec<_> = relative.components().collect();
    for (i, c) in components.iter().enumerate() {
        path.push(c.as_os_str());
        let last = i + 1 == components.len();
        match fs::symlink_metadata(&path) {
            Ok(m) => {
                if m.file_type().is_symlink() || (last && !m.is_file()) || (!last && !m.is_dir()) {
                    return Err("host path must use regular files/directories, not symlinks".into());
                }
                let canonical = fs::canonicalize(&path).map_err(|_| "host path unavailable")?;
                if !canonical.starts_with(root) {
                    return Err("host path escapes policy directory".into());
                }
                if last && create {
                    return Err("file already exists; overwriting is denied".into());
                }
            }
            Err(e) if create && last && e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("granted host path unavailable".into()),
        }
    }
    Ok(path)
}
fn validate_url(grant: &HttpGrant) -> Result<()> {
    let u = Url::parse(&grant.url).map_err(|_| "invalid HTTP grant URL")?;
    if !u.username().is_empty()
        || u.password().is_some()
        || u.fragment().is_some()
        || u.host().is_none()
    {
        return Err("HTTP grant cannot contain credentials or fragments".into());
    }
    let loopback = match u.host() {
        Some(UrlHost::Ipv4(a)) => a.is_loopback(),
        Some(UrlHost::Ipv6(a)) => a.is_loopback(),
        _ => false,
    };
    if u.scheme() != "https"
        && !(u.scheme() == "http"
            && loopback
            && grant.allow_loopback_http
            && grant.bearer_env.is_none())
    {
        return Err("only HTTPS or explicitly granted numeric loopback HTTP is allowed".into());
    }
    if let Some(name) = &grant.bearer_env {
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err("invalid bearer environment variable name".into());
        }
    }
    Ok(())
}
