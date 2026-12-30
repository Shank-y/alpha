//! Opt-in host adapter. Alpha code receives aliases, never unbounded paths, URLs, SQL or credentials.
pub(crate) mod formats;
mod jobs;
mod process;
#[cfg(feature = "remote-db")]
mod remote;
mod sqlite;
mod stream;
pub(crate) mod workbook;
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
    queues: Vec<jobs::QueueGrant>,
    processes: Vec<process::ProcessGrant>,
    sdk: Vec<SdkGrant>,
    #[cfg(feature = "remote-db")]
    postgres_pools: Vec<remote::PoolGrant>,
    #[cfg(feature = "remote-db")]
    postgres: Vec<remote::StatementGrant>,
    #[cfg(feature = "remote-db")]
    postgres_transactions: Vec<remote::TransactionGrant>,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum FileMode {
    Read,
    Create,
    Replace,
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
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Provider {
    Supabase,
    Firebase,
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
    #[serde(default)]
    provider: Option<Provider>,
    #[serde(default)]
    apikey_env: Option<String>,
    #[serde(default)]
    page_parameter: Option<String>,
    #[serde(default)]
    limit_parameter: Option<String>,
    #[serde(default)]
    retry_get: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SdkGrant {
    alias: String,
    http_alias: String,
    method: Method,
}
#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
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
#[derive(Deserialize, Clone)]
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
    #[cfg(feature = "remote-db")]
    remote: remote::Remote,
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
            + policy.queues.len()
            + policy.processes.len()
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
            .chain(policy.queues.iter().map(|g| &g.alias))
            .chain(policy.processes.iter().map(|g| &g.alias))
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
        process::validate(&policy.processes, &root)?;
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
        for q in &policy.queues {
            validate_relative(&q.path)?;
            q.validate()?;
        }
        for h in &policy.http {
            validate_url(h)?;
        }
        let mut sdk_aliases = HashSet::new();
        for s in &policy.sdk {
            let Some((name, version)) = s.alias.rsplit_once('@') else {
                return Err("SDK alias requires version".into());
            };
            if name.is_empty()
                || name.len() > 96
                || !name.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_')
                })
                || !version.parse::<u32>().is_ok_and(|v| v > 0)
                || !sdk_aliases.insert(&s.alias)
                || !policy
                    .http
                    .iter()
                    .any(|h| h.alias == s.http_alias && h.method == s.method)
            {
                return Err("invalid or ungranted SDK adapter".into());
            }
        }
        if policy.sdk.len() > 32 {
            return Err("SDK adapter limit".into());
        }
        #[cfg(feature = "remote-db")]
        let remote = remote::Remote::load(
            &policy.postgres_pools,
            &policy.postgres,
            &policy.postgres_transactions,
            &aliases,
        )?;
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
            #[cfg(feature = "remote-db")]
            remote,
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
        self.http_at(grant, &grant.url, body)
    }
    fn http_page(&self, alias: &str, cursor: &str, limit: i64) -> Result<Value> {
        let grant = self
            .policy
            .http
            .iter()
            .find(|g| g.alias == alias && g.method == Method::Get)
            .ok_or("HTTP page capability denied")?;
        let page = grant
            .page_parameter
            .as_ref()
            .ok_or("HTTP pagination not granted")?;
        let limit_parameter = grant
            .limit_parameter
            .as_ref()
            .ok_or("HTTP page limit not granted")?;
        if cursor.len() > 256 || !(1..=1000).contains(&limit) {
            return Err("invalid bounded pagination arguments".into());
        }
        let mut u = Url::parse(&grant.url).map_err(|_| "invalid granted URL")?;
        u.query_pairs_mut()
            .append_pair(page, cursor)
            .append_pair(limit_parameter, &limit.to_string());
        self.http_at(grant, u.as_str(), None)
    }
    fn http_at(&self, grant: &HttpGrant, url: &str, body: Option<&str>) -> Result<Value> {
        if let Some(body) = body {
            formats::parse_json(body)?;
        }
        let attempts = if grant.method == Method::Get && grant.retry_get {
            2
        } else {
            1
        };
        for attempt in 0..attempts {
            let mut req = match grant.method {
                Method::Get => self.agent.get(url),
                Method::Post => self.agent.post(url),
            }
            .set("Accept", "application/json, text/plain");
            let headers = provider_headers(grant, |name| {
                std::env::var(name).map_err(|_| "granted service credential unavailable".into())
            })?;
            for (name, value) in &headers {
                req = req.set(name, value);
            }
            let answer = match body {
                Some(s) => req.set("Content-Type", "application/json").send_string(s),
                None => req.call(),
            };
            let response = match answer {
                Ok(r) | Err(ureq::Error::Status(_, r)) => r,
                Err(ureq::Error::Transport(_)) if attempt + 1 < attempts => {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                Err(ureq::Error::Transport(_)) => {
                    return Err("HTTP transport failed or timed out".into())
                }
            };
            let status = response.status();
            if (300..400).contains(&status) {
                return Err("HTTP redirects are not allowed".into());
            }
            if attempt + 1 < attempts && matches!(status, 429 | 502 | 503 | 504) {
                let retry = response
                    .header("Retry-After")
                    .map(|s| s.parse::<u64>().ok())
                    .unwrap_or(Some(0));
                if let Some(seconds) = retry.filter(|n| *n <= 2) {
                    std::thread::sleep(Duration::from_millis(100 + seconds * 1000));
                    continue;
                }
            }
            let data = read_bounded(response.into_reader())?;
            // Reject literal and JSON-escaped echoes for every credential grant.
            // This is a guardrail, not a detector for arbitrary transformations
            // by a malicious endpoint. The operator must trust the granted origin.
            if response_contains_credential(&data, &headers) {
                return Err("HTTP response contained a credential".into());
            }
            return Ok(map([
                ("status", Value::Integer(status.into())),
                ("body", Value::text(data)),
            ]));
        }
        Err("HTTP retry exhausted".into())
    }
    fn sdk(&self, alias: &str, args: &Value) -> Result<Value> {
        let grant = self
            .policy
            .sdk
            .iter()
            .find(|s| s.alias == alias)
            .ok_or("SDK adapter denied")?;
        let args = list(args)?;
        match grant.method {
            Method::Get if args.is_empty() => self.http(&grant.http_alias, Method::Get, None),
            Method::Post if args.len() == 1 => {
                let body = formats::to_json(&args[0])?;
                self.http(&grant.http_alias, Method::Post, Some(text(&body)?))
            }
            _ => Err("SDK adapter argument contract mismatch".into()),
        }
    }
    fn queue(&self, alias: &str) -> Result<(&jobs::QueueGrant, PathBuf)> {
        let q = self
            .policy
            .queues
            .iter()
            .find(|q| q.alias == alias)
            .ok_or("queue capability denied")?;
        let path = resolve(&self.root, &q.path, false)?;
        Ok((q, path))
    }
    pub fn init_queue(&self, alias: &str) -> Result<()> {
        let (_, path) = self.queue(alias)?;
        jobs::init(&path)
    }
    fn transaction(&self, alias: &str, parameters: &Value) -> Result<Value> {
        #[cfg(feature = "remote-db")]
        if self.remote.contains_transaction(alias) {
            return self.remote.transaction(alias, parameters);
        }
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
        #[cfg(feature = "remote-db")]
        if self.remote.contains(alias) {
            return self.remote.execute(alias, mode, params);
        }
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
            ProcessRun => process::call(
                &self.policy.processes,
                &self.root,
                text(&args[0])?,
                text(&args[1])?,
            ),
            ProcessPipeline => process::pipeline(
                &self.policy.processes,
                &self.root,
                &args[0],
                text(&args[1])?,
            ),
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
            FileReplace => stream::replace(
                &self.file(text(&args[0])?, FileMode::Replace)?,
                text(&args[1])?,
                text(&args[2])?,
            ),
            CsvPage => stream::csv_page(
                &self.file(text(&args[0])?, FileMode::Read)?,
                host_int(&args[1])?,
                host_int(&args[2])?,
            ),
            RegexPage => stream::regex_page(
                &self.file(text(&args[0])?, FileMode::Read)?,
                text(&args[1])?,
                host_int(&args[2])?,
                host_int(&args[3])?,
            ),
            XlsxRead => workbook::read(
                &self.file(text(&args[0])?, FileMode::Read)?,
                text(&args[1])?,
                &args[2],
            ),
            XlsxWrite => workbook::write(
                &self.file(text(&args[0])?, FileMode::Create)?,
                text(&args[1])?,
                &args[2],
            ),
            HttpGet => self.http(text(&args[0])?, Method::Get, None),
            HttpPost => self.http(text(&args[0])?, Method::Post, Some(text(&args[1])?)),
            HttpPage => {
                let Value::Integer(limit) = args[2] else {
                    return Err("page limit must be INTEGER".into());
                };
                self.http_page(text(&args[0])?, text(&args[1])?, limit)
            }
            HostExtension => self.sdk(text(&args[0])?, &args[1]),
            DbQuery => self.db(text(&args[0])?, DbMode::Query, &args[1]),
            DbExecute => self.db(text(&args[0])?, DbMode::Execute, &args[1]),
            DbTransaction => self.transaction(text(&args[0])?, &args[1]),
            JobEnqueue => {
                let (q, p) = self.queue(text(&args[0])?)?;
                jobs::enqueue(&p, q, text(&args[1])?, &args[2])
            }
            JobClaim => {
                let (q, p) = self.queue(text(&args[0])?)?;
                jobs::claim(&p, q)
            }
            JobComplete => {
                let (q, p) = self.queue(text(&args[0])?)?;
                jobs::finish(&p, q, text(&args[1])?, true)
            }
            JobRetry => {
                let (q, p) = self.queue(text(&args[0])?)?;
                jobs::finish(&p, q, text(&args[1])?, false)
            }
            JobCancel => {
                let (q, p) = self.queue(text(&args[0])?)?;
                jobs::cancel(&p, q, text(&args[1])?)
            }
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
fn host_int(v: &Value) -> Result<i64> {
    if let Value::Integer(n) = v {
        Ok(*n)
    } else {
        Err("host expects INTEGER".into())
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
fn response_contains_credential(data: &str, headers: &[(&str, String)]) -> bool {
    let secrets: Vec<&str> = headers
        .iter()
        .filter_map(|(name, value)| {
            let secret = if *name == "Authorization" {
                value.strip_prefix("Bearer ").unwrap_or(value)
            } else {
                value
            };
            (!secret.is_empty()).then_some(secret)
        })
        .collect();
    if secrets.is_empty() {
        return false;
    }
    if secrets.iter().any(|secret| {
        let quoted = serde_json::to_string(secret).unwrap_or_default();
        let escaped = quoted.strip_prefix('"').and_then(|s| s.strip_suffix('"'));
        data.contains(secret) || escaped.is_some_and(|s| data.contains(s))
    }) {
        return true;
    }
    // Also reject secrets inside decoded JSON strings (including escaped
    // Unicode). Response data has already passed the host byte cap.
    let Ok(value) = serde_json::from_str::<serde_json::Value>(data) else {
        return false;
    };
    let mut pending = vec![&value];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::String(text) => {
                if secrets.iter().any(|secret| text.contains(secret)) {
                    return true;
                }
            }
            serde_json::Value::Array(values) => pending.extend(values),
            serde_json::Value::Object(values) => {
                if values
                    .keys()
                    .any(|key| secrets.iter().any(|secret| key.contains(secret)))
                {
                    return true;
                }
                pending.extend(values.values());
            }
            _ => {}
        }
    }
    false
}
fn provider_headers(
    grant: &HttpGrant,
    lookup: impl Fn(&str) -> Result<String>,
) -> Result<Vec<(&'static str, String)>> {
    let mut headers = Vec::new();
    if let Some(name) = &grant.apikey_env {
        let token = lookup(name)?;
        if !token.starts_with("sb_publishable_")
            || token.len() < 20
            || token.len() > 512
            || token.bytes().any(|b| !(33..=126).contains(&b))
        {
            return Err(
                "Supabase requires a publishable API key; elevated secret keys are not accepted"
                    .into(),
            );
        }
        headers.push(("apikey", token));
    }
    if let Some(name) = &grant.bearer_env {
        let token = lookup(name)?;
        if token.is_empty()
            || token.len() > 8192
            || token.bytes().any(|b| !(33..=126).contains(&b))
            || (grant.provider.is_some() && (token.len() < 16 || token.starts_with("sb_")))
        {
            return Err("invalid granted bearer token".into());
        }
        headers.push(("Authorization", format!("Bearer {token}")));
    }
    Ok(headers)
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
            && grant.bearer_env.is_none()
            && grant.apikey_env.is_none()
            && grant.provider.is_none())
    {
        return Err("only HTTPS or explicitly granted numeric loopback HTTP is allowed".into());
    }
    if let Some(provider) = &grant.provider {
        if grant.allow_loopback_http
            || u.port().is_some_and(|p| p != 443)
            || u.query_pairs().any(|(k, _)| {
                matches!(
                    k.to_ascii_lowercase().as_str(),
                    "key" | "apikey" | "access_token" | "authorization"
                )
            })
        {
            return Err("provider grant requires credential-free HTTPS URL".into());
        }
        let host = u.host_str().ok_or("provider host unavailable")?;
        match provider {
            Provider::Supabase => {
                let project = host
                    .strip_suffix(".supabase.co")
                    .ok_or("Supabase grant requires project.supabase.co")?;
                if project.is_empty()
                    || !project
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    || !u.path().starts_with("/rest/v1/")
                    || grant.apikey_env.is_none()
                {
                    return Err(
                        "Supabase grant requires exact data REST path and publishable key alias"
                            .into(),
                    );
                }
            }
            Provider::Firebase => {
                if host != "firestore.googleapis.com"
                    || !u.path().starts_with("/v1/projects/")
                    || !u.path().contains("/databases/")
                    || !u.path().contains("/documents")
                    || grant.bearer_env.is_none()
                    || grant.apikey_env.is_some()
                {
                    return Err("Firebase grant requires exact Firestore REST document path and bearer alias".into());
                }
            }
        }
    } else if grant.apikey_env.is_some() {
        return Err("apikey is available only to explicit Supabase grants".into());
    }
    match (&grant.page_parameter, &grant.limit_parameter) {
        (None, None) => {}
        (Some(page), Some(limit))
            if grant.method == Method::Get
                && page != limit
                && [page, limit].iter().all(|v| {
                    !v.is_empty()
                        && v.len() <= 64
                        && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
                && !u
                    .query_pairs()
                    .any(|(k, _)| k == page.as_str() || k == limit.as_str()) => {}
        _ => return Err("invalid pagination grant".into()),
    }
    if grant.retry_get && grant.method != Method::Get {
        return Err("automatic retry only available for GET".into());
    }
    for name in [&grant.bearer_env, &grant.apikey_env].into_iter().flatten() {
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err("invalid bearer environment variable name".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod provider_tests {
    use super::*;
    fn grant(raw: &str) -> HttpGrant {
        serde_json::from_str(raw).unwrap()
    }
    #[test]
    fn credential_echoes_are_denied_for_generic_and_provider_headers() {
        let token = "fictional-test-token-123456";
        let headers = vec![("Authorization", format!("Bearer {token}"))];
        assert!(response_contains_credential(
            &format!("{{\"echo\":\"{token}\"}}"),
            &headers
        ));
        assert!(!response_contains_credential("{\"result\":true}", &headers));
        let unicode = r#"{"nested":["\u0066ictional-test-token-123456"]}"#;
        assert!(response_contains_credential(unicode, &headers));
        let escaped_token = "fictional\\token-with-quote\"";
        let headers = vec![("apikey", escaped_token.into())];
        let encoded = serde_json::json!({"echo": escaped_token}).to_string();
        assert!(response_contains_credential(&encoded, &headers));
        assert!(response_contains_credential(escaped_token, &headers));
    }
    #[test]
    fn supabase_header_permission_and_exact_origin() {
        let g = grant(
            r#"{"alias":"stock","url":"https://fictional.supabase.co/rest/v1/stock?select=sku,qty","method":"GET","provider":"supabase","apikey_env":"PUB","bearer_env":"JWT"}"#,
        );
        assert!(validate_url(&g).is_ok());
        assert_eq!(
            provider_headers(&g, |name| Ok(if name == "PUB" {
                "sb_publishable_fictional_only"
            } else {
                "fictional_user_token_123456789"
            }
            .into()))
            .unwrap(),
            vec![
                ("apikey", "sb_publishable_fictional_only".into()),
                (
                    "Authorization",
                    "Bearer fictional_user_token_123456789".into()
                )
            ]
        );
        assert!(provider_headers(&g, |_| Ok("sb_secret_fictional_12345678".into())).is_err());
        for bad in [
            r#"{"alias":"stock","url":"https://fictional.supabase.co.evil.invalid/rest/v1/stock","method":"GET","provider":"supabase","apikey_env":"KEY"}"#,
            r#"{"alias":"stock","url":"https://fictional.supabase.co/auth/v1/token","method":"POST","provider":"supabase","apikey_env":"KEY"}"#,
            r#"{"alias":"stock","url":"https://fictional.supabase.co/rest/v1/stock?apikey=abc","method":"GET","provider":"supabase","apikey_env":"KEY"}"#,
            r#"{"alias":"stock","url":"https://fictional.supabase.co/rest/v1/stock","method":"GET","apikey_env":"KEY"}"#,
        ] {
            assert!(validate_url(&grant(bad)).is_err());
        }
    }
    #[test]
    fn firestore_header_permission_and_exact_origin() {
        let g = grant(
            r#"{"alias":"stock","url":"https://firestore.googleapis.com/v1/projects/fictional/databases/(default)/documents/stock","method":"GET","provider":"firebase","bearer_env":"TOKEN"}"#,
        );
        assert!(validate_url(&g).is_ok());
        assert_eq!(
            provider_headers(&g, |_| Ok("fictional_firebase_token_123456789".into())).unwrap(),
            vec![(
                "Authorization",
                "Bearer fictional_firebase_token_123456789".into()
            )]
        );
        for bad in [
            r#"{"alias":"stock","url":"https://firestore.googleapis.com.evil.invalid/v1/projects/p/databases/d/documents","method":"GET","provider":"firebase","bearer_env":"TOKEN"}"#,
            r#"{"alias":"stock","url":"https://firestore.googleapis.com/v1/projects/p/databases/d/documents","method":"GET","provider":"firebase"}"#,
            r#"{"alias":"stock","url":"http://127.0.0.1:8765/v1/projects/p/databases/d/documents","method":"GET","provider":"firebase","bearer_env":"TOKEN","allow_loopback_http":true}"#,
        ] {
            assert!(validate_url(&grant(bad)).is_err());
        }
    }
}
