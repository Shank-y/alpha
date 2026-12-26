//! Durable SQLite named queues with atomic leases, idempotent job keys and
//! bounded retries. Only trusted operator config can grant a queue.
use super::{formats, map, sqlite, text, Result};
use crate::core::value::Value;
use rand::{rngs::OsRng, RngCore};
use rusqlite::{OptionalExtension, TransactionBehavior};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct QueueGrant {
    pub alias: String,
    pub path: PathBuf,
    max_jobs: u32,
    max_attempts: u32,
    lease_seconds: u32,
    retry_delay_seconds: u32,
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
fn now() -> Result<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "clock unavailable")?
        .as_secs()
        .try_into()
        .map_err(|_| "clock outside range".into())
}
impl QueueGrant {
    pub fn validate(&self) -> Result<()> {
        if !(1..=1000).contains(&self.max_jobs)
            || !(1..=10).contains(&self.max_attempts)
            || !(1..=300).contains(&self.lease_seconds)
            || self.retry_delay_seconds > 3600
        {
            return Err("invalid queue bounds".into());
        }
        Ok(())
    }
}
pub(super) fn init(path: &Path) -> Result<()> {
    let conn = sqlite::connect(path, false)?;
    conn.execute("CREATE TABLE IF NOT EXISTS alpha_job_queue(queue TEXT NOT NULL,id TEXT NOT NULL,payload TEXT NOT NULL,status TEXT NOT NULL CHECK(status IN ('pending','leased','done','failed','cancelled')),attempts INTEGER NOT NULL,due INTEGER NOT NULL,lease_until INTEGER NOT NULL,receipt TEXT,PRIMARY KEY(queue,id))",[]).map_err(|_|"queue initialization failed")?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS alpha_job_queue_ready ON alpha_job_queue(queue,status,due,id)",
        [],
    )
    .map_err(|_| "queue index creation failed")?;
    Ok(())
}
pub(super) fn enqueue(path: &Path, q: &QueueGrant, key: &str, payload: &Value) -> Result<Value> {
    if !id(key) {
        return Err("invalid job key".into());
    }
    let serialized = formats::to_json(payload)?;
    let body = text(&serialized)?;
    if body.len() > 65536 {
        return Err("job payload too large".into());
    }
    let mut conn = sqlite::connect(path, false)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| "queue unavailable")?;
    let existing: Option<(String, String)> = tx
        .query_row(
            "SELECT payload,status FROM alpha_job_queue WHERE queue=?1 AND id=?2",
            rusqlite::params![q.alias, key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|_| "queue unavailable")?;
    if let Some((old, status)) = existing {
        if old != body {
            return Err("job idempotency conflict".into());
        }
        return Ok(map([
            ("id", Value::text(key)),
            ("status", Value::text(status)),
            ("created", Value::Boolean(false)),
        ]));
    }
    let count: i64 = tx
        .query_row(
            "SELECT count(*) FROM alpha_job_queue WHERE queue=?1",
            [&q.alias],
            |r| r.get(0),
        )
        .map_err(|_| "queue unavailable")?;
    if count >= i64::from(q.max_jobs) {
        return Err("queue job limit; operator archival required".into());
    }
    tx.execute("INSERT INTO alpha_job_queue(queue,id,payload,status,attempts,due,lease_until) VALUES(?1,?2,?3,'pending',0,?4,0)",rusqlite::params![q.alias,key,body,now()?]).map_err(|_|"queue insert failed")?;
    tx.commit().map_err(|_| "queue commit failed")?;
    Ok(map([
        ("id", Value::text(key)),
        ("status", Value::text("pending")),
        ("created", Value::Boolean(true)),
    ]))
}
pub(super) fn claim(path: &Path, q: &QueueGrant) -> Result<Value> {
    let now = now()?;
    let mut conn = sqlite::connect(path, false)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| "queue unavailable")?;
    tx.execute("UPDATE alpha_job_queue SET status=CASE WHEN attempts>=?3 THEN 'failed' ELSE 'pending' END,receipt=NULL WHERE queue=?1 AND status='leased' AND lease_until<=?2",rusqlite::params![q.alias,now,q.max_attempts]).map_err(|_|"queue recovery failed")?;
    let job:Option<(String,String,i64)>=tx.query_row("SELECT id,payload,attempts FROM alpha_job_queue WHERE queue=?1 AND status='pending' AND due<=?2 AND attempts<?3 ORDER BY due,id LIMIT 1",rusqlite::params![q.alias,now,q.max_attempts],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|_|"queue read failed")?;
    let Some((id, payload, attempts)) = job else {
        tx.commit().map_err(|_| "queue commit failed")?;
        return Ok(Value::Nothing);
    };
    let mut bytes = [0u8; 32];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| "queue entropy unavailable")?;
    let receipt = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let end = now
        .checked_add(i64::from(q.lease_seconds))
        .ok_or("lease overflow")?;
    tx.execute("UPDATE alpha_job_queue SET status='leased',attempts=attempts+1,receipt=?3,lease_until=?4 WHERE queue=?1 AND id=?2",rusqlite::params![q.alias,id,receipt,end]).map_err(|_|"queue lease failed")?;
    let payload = formats::parse_json(&payload)?;
    tx.commit().map_err(|_| "queue commit failed")?;
    Ok(map([
        ("id", Value::text(id)),
        ("payload", payload),
        ("receipt", Value::text(receipt)),
        ("attempt", Value::Integer(attempts + 1)),
    ]))
}
pub(super) fn finish(path: &Path, q: &QueueGrant, receipt: &str, done: bool) -> Result<Value> {
    if receipt.len() != 64 || !receipt.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid job receipt".into());
    }
    let now = now()?;
    let conn = sqlite::connect(path, false)?;
    let changed=conn.execute("UPDATE alpha_job_queue SET status=CASE WHEN ?4 THEN 'done' WHEN attempts>=?5 THEN 'failed' ELSE 'pending' END,receipt=NULL,due=?6 WHERE queue=?1 AND receipt=?2 AND status='leased' AND lease_until>?3",rusqlite::params![q.alias,receipt,now,done,q.max_attempts,now+i64::from(q.retry_delay_seconds)]).map_err(|_|"queue finish failed")?;
    Ok(Value::Boolean(changed == 1))
}
pub(super) fn cancel(path: &Path, q: &QueueGrant, id_key: &str) -> Result<Value> {
    if !id(id_key) {
        return Err("invalid job key".into());
    }
    let conn = sqlite::connect(path, false)?;
    let n=conn.execute("UPDATE alpha_job_queue SET status='cancelled',receipt=NULL WHERE queue=?1 AND id=?2 AND status IN ('pending','leased')",rusqlite::params![q.alias,id_key]).map_err(|_|"queue cancel failed")?;
    Ok(Value::Boolean(n == 1))
}
