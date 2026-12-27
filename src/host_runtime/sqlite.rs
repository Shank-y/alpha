//! Named SQL only: Alpha cannot provide SQL or select the database file at runtime.
use super::{
    list, DatabaseGrant, DbMode, MigrationGrant, Result, TransactionGrant, MAX_BYTES, MAX_COLUMNS,
    MAX_ROWS,
};
use crate::core::value::Value;
use rusqlite::{
    limits::Limit,
    params_from_iter,
    types::{Value as SqlValue, ValueRef},
    Connection, OpenFlags, OptionalExtension, TransactionBehavior,
};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    time::{Duration, Instant},
};

pub(super) fn validate_statement(grant: &DatabaseGrant) -> Result<()> {
    validate_sql(&grant.sql, &grant.mode)
}
pub(super) fn validate_sql(sql: &str, mode: &DbMode) -> Result<()> {
    if sql.len() > 4096 || sql.contains('\0') || sql.contains(';') {
        return Err("database grant requires one short SQL statement without semicolons".into());
    }
    let first = sql
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    if (*mode == DbMode::Query && first != "SELECT")
        || (*mode == DbMode::Execute
            && !matches!(first.as_str(), "INSERT" | "UPDATE" | "DELETE" | "REPLACE"))
    {
        return Err(
            "database grants permit SELECT for query or INSERT/UPDATE/DELETE/REPLACE for execute"
                .into(),
        );
    }
    Ok(())
}
fn bind(v: &Value) -> Result<SqlValue> {
    Ok(match v {
        Value::Nothing => SqlValue::Null,
        Value::Integer(n) => SqlValue::Integer(*n),
        Value::Boolean(b) => SqlValue::Integer(i64::from(*b)),
        Value::Decimal(n) if n.is_finite() => SqlValue::Real(*n),
        Value::Text(s) => SqlValue::Text(s.to_string()),
        _ => return Err("database parameters must be scalar values".into()),
    })
}
pub(super) fn connect(path: &Path, readonly: bool) -> Result<Connection> {
    let flags = if readonly {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut conn =
        Connection::open_with_flags(path, flags).map_err(|_| "cannot open granted database")?;
    conn.busy_timeout(Duration::from_secs(1))
        .map_err(|_| "database setup failed")?;
    conn.pragma_update(None, "trusted_schema", "OFF")
        .map_err(|_| "database setup failed")?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|_| "database setup failed")?;
    conn.set_limit(Limit::SQLITE_LIMIT_LENGTH, MAX_BYTES as i32)
        .map_err(|_| "database length limit setup failed")?;
    conn.set_limit(Limit::SQLITE_LIMIT_COLUMN, MAX_COLUMNS as i32)
        .map_err(|_| "database column limit setup failed")?;
    let deadline = Instant::now() + Duration::from_secs(3);
    conn.progress_handler(1000, Some(move || Instant::now() > deadline))
        .map_err(|_| "database deadline setup failed")?;
    if readonly {
        conn.pragma_update(None, "query_only", "ON")
            .map_err(|_| "database read-only setup failed")?;
    }
    Ok(conn)
}
pub(super) fn execute(path: &Path, grant: &DatabaseGrant, parameters: &Value) -> Result<Value> {
    let conn = connect(path, grant.mode == DbMode::Query)?;
    execute_on(&conn, &grant.sql, &grant.mode, parameters)
}
fn execute_on(conn: &Connection, sql: &str, mode: &DbMode, parameters: &Value) -> Result<Value> {
    let values = list(parameters)?;
    if values.len() > MAX_COLUMNS {
        return Err("too many database parameters".into());
    }
    let params = values.iter().map(bind).collect::<Result<Vec<_>>>()?;
    let mut stmt = conn
        .prepare(sql)
        .map_err(|_| "invalid granted database statement")?;
    if stmt.parameter_count() != params.len() {
        return Err("database parameter count mismatch".into());
    }
    match mode {
        DbMode::Execute => {
            if stmt.readonly() || stmt.column_count() != 0 {
                return Err(
                    "database execute requires a write statement without returned rows".into(),
                );
            }
            let count = stmt
                .execute(params_from_iter(params))
                .map_err(|_| "database write failed")?;
            Ok(Value::Integer(count as i64))
        }
        DbMode::Query => {
            if !stmt.readonly() {
                return Err("database query must be read-only".into());
            }
            let cols = stmt.column_names().map(str::to_owned).collect::<Vec<_>>();
            if cols.is_empty()
                || cols.len() > MAX_COLUMNS
                || cols.iter().collect::<HashSet<_>>().len() != cols.len()
            {
                return Err("database query requires unique result columns".into());
            }
            let mut query = stmt
                .query(params_from_iter(params))
                .map_err(|_| "database query failed")?;
            let mut rows = Vec::new();
            let mut bytes = 0usize;
            while let Some(row) = query
                .next()
                .map_err(|_| "database query failed or timed out")?
            {
                if rows.len() >= MAX_ROWS {
                    return Err("database row limit exceeded".into());
                }
                let mut out = BTreeMap::new();
                for (i, col) in cols.iter().enumerate() {
                    let v = match row.get_ref(i).map_err(|_| "database result unavailable")? {
                        ValueRef::Null => Value::Nothing,
                        ValueRef::Integer(n) => Value::Integer(n),
                        ValueRef::Real(n) if n.is_finite() => Value::Decimal(n),
                        ValueRef::Text(s) => {
                            bytes = bytes.saturating_add(s.len());
                            if bytes > MAX_BYTES {
                                return Err("database result byte limit exceeded".into());
                            }
                            Value::text(
                                std::str::from_utf8(s)
                                    .map_err(|_| "database text must be UTF-8")?,
                            )
                        }
                        _ => return Err("unsupported database result type".into()),
                    };
                    bytes = bytes.saturating_add(col.len());
                    if bytes > MAX_BYTES {
                        return Err("database result byte limit exceeded".into());
                    }
                    out.insert(col.as_str().into(), v);
                }
                rows.push(Value::map(out));
            }
            Ok(Value::list(rows))
        }
    }
}

pub(super) fn transaction(
    path: &Path,
    grant: &TransactionGrant,
    parameters: &Value,
) -> Result<Value> {
    let values = list(parameters)?;
    if values.len() != grant.steps.len() {
        return Err("transaction needs one bound-parameter list per step".into());
    }
    let mut conn = connect(path, false)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| "transaction begin failed")?;
    let mut results = Vec::new();
    for (step, params) in grant.steps.iter().zip(values) {
        let v = execute_on(&tx, &step.sql, &step.mode, params)?;
        if let Some(expected) = step.expected_rows {
            if !matches!(v,Value::Integer(n) if u64::try_from(n).ok()==Some(expected)) {
                return Err("transaction expected row count not met; rolled back".into());
            }
        }
        results.push(v);
    }
    tx.commit().map_err(|_| "transaction commit failed")?;
    Ok(Value::list(results))
}
pub(super) fn validate_migration(grant: &MigrationGrant) -> Result<()> {
    if grant.statements.is_empty() || grant.statements.len() > 32 {
        return Err("invalid migration statement count".into());
    }
    for sql in &grant.statements {
        let upper = sql.to_ascii_uppercase();
        if sql.len() > 4096
            || sql.contains('\0')
            || sql.contains(';')
            || upper.contains("ALPHA_MIGRATIONS")
            || !(upper.starts_with("CREATE TABLE ")
                || upper.starts_with("CREATE INDEX ")
                || upper.starts_with("CREATE UNIQUE INDEX ")
                || upper.starts_with("ALTER TABLE "))
        {
            return Err(
                "migration permits configured CREATE TABLE/INDEX and ALTER TABLE only".into(),
            );
        }
    }
    Ok(())
}
pub(super) fn migrate(path: &Path, grant: &MigrationGrant) -> Result<bool> {
    let mut conn = connect(path, false)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| "migration begin failed")?;
    tx.execute("CREATE TABLE IF NOT EXISTS alpha_migrations (alias TEXT PRIMARY KEY, source TEXT NOT NULL)",[]).map_err(|_|"migration ledger failed")?;
    let source =
        serde_json::to_string(&grant.statements).map_err(|_| "migration serialization failed")?;
    let existing: Option<String> = tx
        .query_row(
            "SELECT source FROM alpha_migrations WHERE alias=?1",
            [&grant.alias],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| "migration ledger failed")?;
    if let Some(old) = existing {
        if old != source {
            return Err("migration alias already applied with different statements".into());
        }
        return Ok(false);
    }
    for sql in &grant.statements {
        tx.execute(sql, [])
            .map_err(|_| "migration failed; rolled back")?;
    }
    tx.execute(
        "INSERT INTO alpha_migrations(alias,source) VALUES(?1,?2)",
        [&grant.alias, &source],
    )
    .map_err(|_| "migration ledger failed")?;
    tx.commit().map_err(|_| "migration commit failed")?;
    Ok(true)
}
