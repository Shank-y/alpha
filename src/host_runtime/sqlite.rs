//! Named SQL only: Alpha cannot provide SQL or select the database file at runtime.
use super::{list, DatabaseGrant, DbMode, Result, MAX_BYTES, MAX_COLUMNS, MAX_ROWS};
use crate::core::value::Value;
use rusqlite::{
    limits::Limit,
    params_from_iter,
    types::{Value as SqlValue, ValueRef},
    Connection, OpenFlags,
};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    time::{Duration, Instant},
};

pub(super) fn validate_statement(grant: &DatabaseGrant) -> Result<()> {
    if grant.sql.len() > 4096 || grant.sql.contains('\0') || grant.sql.contains(';') {
        return Err("database grant requires one short SQL statement without semicolons".into());
    }
    let first = grant
        .sql
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    if (grant.mode == DbMode::Query && first != "SELECT")
        || (grant.mode == DbMode::Execute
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
pub(super) fn execute(path: &Path, grant: &DatabaseGrant, parameters: &Value) -> Result<Value> {
    let values = list(parameters)?;
    if values.len() > MAX_COLUMNS {
        return Err("too many database parameters".into());
    }
    let params = values.iter().map(bind).collect::<Result<Vec<_>>>()?;
    let flags = match grant.mode {
        DbMode::Query => OpenFlags::SQLITE_OPEN_READ_ONLY,
        DbMode::Execute => OpenFlags::SQLITE_OPEN_READ_WRITE,
    } | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn =
        Connection::open_with_flags(path, flags).map_err(|_| "cannot open granted database")?;
    conn.busy_timeout(Duration::from_secs(1))
        .map_err(|_| "database setup failed")?;
    conn.pragma_update(None, "trusted_schema", "OFF")
        .map_err(|_| "database setup failed")?;
    conn.set_limit(Limit::SQLITE_LIMIT_LENGTH, MAX_BYTES as i32);
    conn.set_limit(Limit::SQLITE_LIMIT_COLUMN, MAX_COLUMNS as i32);
    let deadline = Instant::now() + Duration::from_secs(3);
    conn.progress_handler(1000, Some(move || Instant::now() > deadline));
    if grant.mode == DbMode::Query {
        conn.pragma_update(None, "query_only", "ON")
            .map_err(|_| "database read-only setup failed")?;
    }
    let mut stmt = conn
        .prepare(&grant.sql)
        .map_err(|_| "invalid granted database statement")?;
    if stmt.parameter_count() != params.len() {
        return Err("database parameter count mismatch".into());
    }
    match grant.mode {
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
            let cols = stmt
                .column_names()
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>();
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
