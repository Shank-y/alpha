//! Approved PostgreSQL pools and named, parameterized SQL. Remote TLS is
//! mandatory. Numeric loopback plaintext can be explicitly enabled for tests.
use super::{list, DbMode, Result, TransactionStep, MAX_BYTES, MAX_COLUMNS, MAX_ROWS};
use crate::core::value::Value;
use postgres::{
    config::{Host, SslMode},
    types::{ToSql, Type},
    Config, Row,
};
use postgres_native_tls::MakeTlsConnector;
use r2d2::Pool;
use r2d2_postgres::PostgresConnectionManager;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    sync::{Mutex, OnceLock},
    time::Duration,
};
type PgPool = Pool<PostgresConnectionManager<MakeTlsConnector>>;
static POOLS: OnceLock<Mutex<BTreeMap<[u8; 32], PgPool>>> = OnceLock::new();
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PoolGrant {
    alias: String,
    url_env: String,
    #[serde(default)]
    allow_loopback_plaintext: bool,
    max_connections: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StatementGrant {
    alias: String,
    pool: String,
    mode: DbMode,
    sql: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TransactionGrant {
    alias: String,
    pool: String,
    steps: Vec<TransactionStep>,
}
struct Transaction {
    pool: PgPool,
    steps: Vec<TransactionStep>,
}
struct Statement {
    pool: PgPool,
    mode: DbMode,
    sql: String,
}
pub(super) struct Remote {
    statements: BTreeMap<String, Statement>,
    transactions: BTreeMap<String, Transaction>,
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
impl Remote {
    pub(super) fn load(
        pools: &[PoolGrant],
        statements: &[StatementGrant],
        transactions: &[TransactionGrant],
        aliases: &HashSet<&String>,
    ) -> Result<Self> {
        if pools.len() > 8 || statements.len() + transactions.len() > 128 {
            return Err("remote DB grant limit".into());
        }
        let mut resolved = BTreeMap::new();
        for grant in pools {
            if !id(&grant.alias)
                || !id(&grant.url_env)
                || !(1..=8).contains(&grant.max_connections)
                || resolved.contains_key(&grant.alias)
            {
                return Err("invalid remote DB pool".into());
            }
            let secret =
                std::env::var(&grant.url_env).map_err(|_| "remote DB URL secret unavailable")?;
            if secret.len() > 4096 {
                return Err("remote DB URL too long".into());
            }
            let mut config = secret
                .parse::<Config>()
                .map_err(|_| "invalid remote DB URL")?;
            let loopback=!config.get_hosts().is_empty()&&config.get_hosts().iter().all(|h|matches!(h,Host::Tcp(host) if host.parse::<std::net::IpAddr>().is_ok_and(|ip|ip.is_loopback())));
            if grant.allow_loopback_plaintext {
                if !loopback {
                    return Err("plaintext DB requires numeric loopback hosts".into());
                }
            } else {
                config.ssl_mode(SslMode::Require);
            }
            if grant.allow_loopback_plaintext && config.get_ssl_mode() != SslMode::Disable {
                return Err("loopback plaintext grant requires sslmode=disable".into());
            }
            config.connect_timeout(Duration::from_secs(3));
            let key: [u8; 32] = Sha256::digest(
                format!(
                    "{}:{}:{}",
                    secret, grant.allow_loopback_plaintext, grant.max_connections
                )
                .as_bytes(),
            )
            .into();
            let cache = POOLS.get_or_init(|| Mutex::new(BTreeMap::new()));
            let mut cache = cache.lock().map_err(|_| "remote DB pool unavailable")?;
            let pool = if let Some(p) = cache.get(&key) {
                p.clone()
            } else {
                if cache.len() >= 32 {
                    return Err("remote DB process pool limit; restart to rotate pools".into());
                }
                let tls = MakeTlsConnector::new(
                    native_tls::TlsConnector::new().map_err(|_| "TLS setup failed")?,
                );
                let manager = PostgresConnectionManager::new(config, tls);
                let pool = Pool::builder()
                    .max_size(grant.max_connections)
                    .min_idle(Some(0))
                    .connection_timeout(Duration::from_secs(3))
                    .build(manager)
                    .map_err(|_| "remote DB pool unavailable")?;
                cache.insert(key, pool.clone());
                pool
            };
            resolved.insert(grant.alias.clone(), pool);
        }
        let mut output = BTreeMap::new();
        for stmt in statements {
            if !id(&stmt.alias)
                || aliases.iter().any(|a| a.as_str() == stmt.alias)
                || output.contains_key(&stmt.alias)
            {
                return Err("invalid or duplicate remote DB alias".into());
            }
            super::sqlite::validate_sql(&stmt.sql, &stmt.mode)?;
            let pool = resolved
                .get(&stmt.pool)
                .ok_or("unknown remote DB pool")?
                .clone();
            output.insert(
                stmt.alias.clone(),
                Statement {
                    pool,
                    mode: if stmt.mode == DbMode::Query {
                        DbMode::Query
                    } else {
                        DbMode::Execute
                    },
                    sql: stmt.sql.clone(),
                },
            );
        }
        let mut resolved_transactions = BTreeMap::new();
        for grant in transactions {
            if !id(&grant.alias)
                || aliases.iter().any(|a| a.as_str() == grant.alias)
                || output.contains_key(&grant.alias)
                || resolved_transactions.contains_key(&grant.alias)
                || grant.steps.is_empty()
                || grant.steps.len() > 32
            {
                return Err("invalid or duplicate remote transaction alias".into());
            }
            for step in &grant.steps {
                super::sqlite::validate_sql(&step.sql, &step.mode)?;
                if step.mode == DbMode::Query && step.expected_rows.is_some() {
                    return Err("expected_rows only allowed for writes".into());
                }
            }
            resolved_transactions.insert(
                grant.alias.clone(),
                Transaction {
                    pool: resolved
                        .get(&grant.pool)
                        .ok_or("unknown remote DB pool")?
                        .clone(),
                    steps: grant.steps.clone(),
                },
            );
        }
        Ok(Self {
            statements: output,
            transactions: resolved_transactions,
        })
    }
    pub(super) fn contains(&self, alias: &str) -> bool {
        self.statements.contains_key(alias)
    }
    pub(super) fn execute(&self, alias: &str, mode: DbMode, params: &Value) -> Result<Value> {
        let grant = self
            .statements
            .get(alias)
            .filter(|s| s.mode == mode)
            .ok_or("remote DB capability denied")?;
        let mut conn = grant
            .pool
            .get()
            .map_err(|_| "remote DB connection unavailable")?;
        let mut tx = conn
            .build_transaction()
            .read_only(mode == DbMode::Query)
            .start()
            .map_err(|_| "remote DB transaction unavailable")?;
        tx.batch_execute("SET LOCAL statement_timeout='3000ms'; SET LOCAL lock_timeout='1000ms'")
            .map_err(|_| "remote DB setup failed")?;
        let value = execute_on(&mut tx, &grant.sql, mode, params)?;
        tx.commit().map_err(|_| "remote DB commit failed")?;
        Ok(value)
    }
    pub(super) fn contains_transaction(&self, alias: &str) -> bool {
        self.transactions.contains_key(alias)
    }
    pub(super) fn transaction(&self, alias: &str, parameters: &Value) -> Result<Value> {
        let grant = self
            .transactions
            .get(alias)
            .ok_or("remote transaction denied")?;
        let params = list(parameters)?;
        if params.len() != grant.steps.len() {
            return Err("transaction requires one bound list per step".into());
        }
        let mut conn = grant
            .pool
            .get()
            .map_err(|_| "remote DB connection unavailable")?;
        let mut tx = conn
            .build_transaction()
            .read_only(grant.steps.iter().all(|s| s.mode == DbMode::Query))
            .start()
            .map_err(|_| "remote transaction unavailable")?;
        tx.batch_execute("SET LOCAL statement_timeout='3000ms'; SET LOCAL lock_timeout='1000ms'")
            .map_err(|_| "remote DB setup failed")?;
        let start = std::time::Instant::now();
        let mut results = Vec::new();
        for (step, parameters) in grant.steps.iter().zip(params) {
            if start.elapsed() > Duration::from_secs(5) {
                return Err("remote transaction deadline".into());
            }
            let value = execute_on(&mut tx, &step.sql, step.mode, parameters)?;
            if let Some(expected) = step.expected_rows {
                if !matches!(value,Value::Integer(n) if u64::try_from(n).ok()==Some(expected)) {
                    return Err("remote expected row count not met; rolled back".into());
                }
            }
            results.push(value);
        }
        tx.commit()
            .map_err(|_| "remote transaction commit failed")?;
        Ok(Value::list(results))
    }
}
fn execute_on(
    tx: &mut postgres::Transaction<'_>,
    sql: &str,
    mode: DbMode,
    parameters: &Value,
) -> Result<Value> {
    let stmt = tx
        .prepare(sql)
        .map_err(|_| "invalid granted remote SQL statement")?;
    let args = list(parameters)?;
    if args.len() > MAX_COLUMNS || args.len() != stmt.params().len() {
        return Err("remote DB parameter count mismatch".into());
    }
    let owned = args
        .iter()
        .zip(stmt.params())
        .map(|(v, t)| bind(v, t))
        .collect::<Result<Vec<_>>>()?;
    let refs = owned
        .iter()
        .map(|v| v.as_ref() as &(dyn ToSql + Sync))
        .collect::<Vec<_>>();
    let value = if mode == DbMode::Execute {
        if !stmt.columns().is_empty() {
            return Err("remote DB write must not return rows".into());
        }
        let count = tx
            .execute(&stmt, &refs)
            .map_err(|_| "remote DB write failed")?;
        Value::Integer(i64::try_from(count).map_err(|_| "remote DB row count overflow")?)
    } else {
        use postgres::fallible_iterator::FallibleIterator;
        let cols = stmt.columns();
        if cols.is_empty()
            || cols.len() > MAX_COLUMNS
            || cols.iter().map(|c| c.name()).collect::<HashSet<_>>().len() != cols.len()
        {
            return Err("remote DB requires unique bounded result columns".into());
        }
        let mut query = tx
            .query_raw(&stmt, refs)
            .map_err(|_| "remote DB query failed")?;
        let mut rows = Vec::new();
        let mut bytes = 0usize;
        while let Some(row) = query.next().map_err(|_| "remote DB query failed")? {
            if rows.len() >= MAX_ROWS {
                return Err("remote DB row limit".into());
            }
            let mut out = BTreeMap::new();
            for (i, col) in cols.iter().enumerate() {
                let v = read(&row, i, col.type_())?;
                bytes = bytes.saturating_add(
                    col.name().len()
                        + match &v {
                            Value::Text(s) => s.len(),
                            _ => 16,
                        },
                );
                if bytes > MAX_BYTES {
                    return Err("remote DB byte limit".into());
                }
                out.insert(col.name().into(), v);
            }
            rows.push(Value::map(out));
        }
        drop(query);
        Value::list(rows)
    };
    Ok(value)
}
fn bind(v: &Value, t: &Type) -> Result<Box<dyn ToSql + Sync>> {
    macro_rules! param {
        ($ty:ty,$value:expr) => {
            Ok(Box::new(if matches!(v, Value::Nothing) {
                None::<$ty>
            } else {
                Some($value?)
            }))
        };
    }
    let int = || {
        if let Value::Integer(n) = v {
            Ok(*n)
        } else {
            Err("remote DB INTEGER parameter required")
        }
    };
    match *t {
        Type::INT8 => param!(i64, int().map_err(str::to_owned)),
        Type::INT4 => param!(
            i32,
            int()
                .and_then(|n| i32::try_from(n).map_err(|_| "INTEGER out of range"))
                .map_err(str::to_owned)
        ),
        Type::INT2 => param!(
            i16,
            int()
                .and_then(|n| i16::try_from(n).map_err(|_| "INTEGER out of range"))
                .map_err(str::to_owned)
        ),
        Type::BOOL => param!(
            bool,
            match v {
                Value::Boolean(b) => Ok(*b),
                _ => Err("BOOLEAN required".to_owned()),
            }
        ),
        Type::TEXT | Type::VARCHAR | Type::BPCHAR => param!(
            String,
            match v {
                Value::Text(s) => Ok(s.to_string()),
                _ => Err("TEXT required".to_owned()),
            }
        ),
        Type::FLOAT8 => param!(
            f64,
            match v {
                Value::Decimal(n) if n.is_finite() => Ok(*n),
                _ => Err("DECIMAL required".to_owned()),
            }
        ),
        _ => Err("unsupported remote DB parameter type".into()),
    }
}
fn read(row: &Row, index: usize, t: &Type) -> Result<Value> {
    macro_rules! get {
        ($ty:ty,$f:expr) => {
            row.try_get::<_, Option<$ty>>(index)
                .map(|v| v.map_or(Value::Nothing, $f))
                .map_err(|_| "unsupported remote DB result".to_owned())
        };
    }
    match *t {
        Type::INT8 => get!(i64, Value::Integer),
        Type::INT4 => get!(i32, |v| Value::Integer(i64::from(v))),
        Type::INT2 => get!(i16, |v| Value::Integer(i64::from(v))),
        Type::BOOL => get!(bool, Value::Boolean),
        Type::TEXT | Type::VARCHAR | Type::BPCHAR => get!(String, Value::text),
        Type::FLOAT8 => {
            let v = get!(f64, Value::Decimal)?;
            if matches!(v,Value::Decimal(n) if !n.is_finite()) {
                return Err("nonfinite remote DB result".into());
            }
            Ok(v)
        }
        _ => Err("unsupported remote DB result type".into()),
    }
}
