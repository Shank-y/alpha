//! Explicit operator-managed credentials and bounded password verification.
//! Passwords and session bearers never enter Alpha server handlers.
use super::{key, Principal, Result, Session};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use rand::rngs::OsRng;
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn kdf() -> Argon2<'static> {
    // OWASP's minimum Argon2id configuration (19 MiB, two passes, one lane).
    Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(19456, 2, 1, Some(32)).expect("fixed KDF parameters"),
    )
}
pub fn password_hash(password: &str) -> Result<String> {
    if !(12..=256).contains(&password.len()) {
        return Err("password must contain 12–256 UTF-8 bytes".into());
    }
    let salt = SaltString::generate(&mut OsRng);
    kdf()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| "password hashing failed".into())
}
pub(super) fn validate_hash(encoded: &str) -> Result<()> {
    let hash = PasswordHash::new(encoded).map_err(|_| "invalid password hash")?;
    if encoded.len() > 256
        || hash.algorithm.as_str() != "argon2id"
        || hash.version != Some(19)
        || hash.params.get_decimal("m") != Some(19456)
        || hash.params.get_decimal("t") != Some(2)
        || hash.params.get_decimal("p") != Some(1)
        || hash.hash.as_ref().map(|h| h.len()) != Some(32)
        || hash.salt.is_none()
    {
        return Err("use alpha server hash-password for the configured Argon2id hash".into());
    }
    Ok(())
}
pub(super) fn verify(encoded: &str, password: &[u8]) -> bool {
    PasswordHash::new(encoded)
        .ok()
        .is_some_and(|hash| kdf().verify_password(password, &hash).is_ok())
}
pub(super) struct Throttle {
    start: Instant,
    total: u32,
    by_user: BTreeMap<String, u32>,
}
impl Default for Throttle {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            total: 0,
            by_user: BTreeMap::new(),
        }
    }
}
impl Throttle {
    pub(super) fn take(&mut self, user: &str) -> bool {
        if self.start.elapsed() >= Duration::from_secs(60) {
            *self = Self::default();
        }
        if self.total >= 60 {
            return false;
        }
        self.total += 1;
        let count = self.by_user.entry(user.to_owned()).or_default();
        if *count >= 8 {
            return false;
        }
        *count += 1;
        true
    }
}
fn now() -> Result<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|v| i64::try_from(v.as_secs()).ok())
        .ok_or_else(|| "session clock unavailable".into())
}
type PgPool =
    r2d2::Pool<r2d2_postgres::PostgresConnectionManager<postgres_native_tls::MakeTlsConnector>>;
pub(super) enum Store {
    Sqlite(PathBuf),
    Postgres(PgPool),
}
impl Store {
    pub(super) fn load(root: &Path, path: &Path) -> Result<Self> {
        if path.is_absolute()
            || path
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("session database must be an existing relative file".into());
        }
        let file =
            std::fs::canonicalize(root.join(path)).map_err(|_| "session database unavailable")?;
        if !file.starts_with(root) || !file.is_file() {
            return Err("session database outside grant".into());
        }
        let store = Self::Sqlite(file);
        store.open()?.execute_batch(
            "CREATE TABLE IF NOT EXISTS alpha_sessions_v1(token BLOB PRIMARY KEY, user_id TEXT NOT NULL, credential BLOB NOT NULL, expires INTEGER NOT NULL); CREATE INDEX IF NOT EXISTS alpha_sessions_expiry ON alpha_sessions_v1(expires);"
        ).map_err(|_| "session schema unavailable")?;
        Ok(store)
    }
    pub(super) fn postgres(env: &str, allow_loopback_plaintext: bool) -> Result<Self> {
        if !key(env) {
            return Err("invalid session database env alias".into());
        }
        let secret = std::env::var(env).map_err(|_| "session database URL unavailable")?;
        if secret.len() > 4096 {
            return Err("session database URL too large".into());
        }
        let mut config = secret
            .parse::<postgres::Config>()
            .map_err(|_| "invalid session database URL")?;
        if allow_loopback_plaintext {
            use postgres::config::{Host, SslMode};
            if config.get_ssl_mode()!=SslMode::Disable || config.get_hosts().is_empty() || !config.get_hosts().iter().all(|h|matches!(h,Host::Tcp(host) if host.parse::<std::net::IpAddr>().is_ok_and(|ip|ip.is_loopback()))) {
                return Err("session plaintext requires numeric loopback fixture".into());
            }
        } else {
            config.ssl_mode(postgres::config::SslMode::Require);
        }
        config.connect_timeout(Duration::from_secs(3));
        let tls = postgres_native_tls::MakeTlsConnector::new(
            native_tls::TlsConnector::new().map_err(|_| "session TLS setup failed")?,
        );
        let pool = r2d2::Pool::builder()
            .max_size(4)
            .min_idle(Some(0))
            .connection_timeout(Duration::from_secs(3))
            .build(r2d2_postgres::PostgresConnectionManager::new(config, tls))
            .map_err(|_| "session pool unavailable")?;
        // Provision with explicit operator SQL; do not give runtime DDL permissions.
        pool.get()
            .map_err(|_| "session database unavailable")?
            .query(
                "SELECT token,user_id,credential,expires FROM alpha_sessions_v1 LIMIT 0",
                &[],
            )
            .map_err(|_| "provision alpha_sessions_v1 before serving")?;
        Ok(Self::Postgres(pool))
    }
    fn open(&self) -> Result<Connection> {
        let Self::Sqlite(file) = self else {
            return Err("not a SQLite session store".into());
        };
        let connection =
            Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
                .map_err(|_| "session database unavailable")?;
        connection
            .busy_timeout(Duration::from_millis(500))
            .map_err(|_| "session database unavailable")?;
        Ok(connection)
    }
    pub(super) fn put(
        &self,
        token: &[u8; 32],
        principal: &Principal,
        credential: &[u8; 32],
        ttl: u64,
        limit: usize,
    ) -> Result<bool> {
        let time = now()?;
        let expires = time
            .checked_add(ttl as i64)
            .ok_or("session expiry overflow")?;
        if let Self::Postgres(pool) = self {
            let mut conn = pool.get().map_err(|_| "session database unavailable")?;
            let mut tx = conn
                .transaction()
                .map_err(|_| "session transaction unavailable")?;
            tx.batch_execute("SET LOCAL statement_timeout='3000ms'; SET LOCAL lock_timeout='1000ms'; LOCK TABLE alpha_sessions_v1 IN SHARE ROW EXCLUSIVE MODE").map_err(|_|"session lock unavailable")?;
            tx.execute("DELETE FROM alpha_sessions_v1 WHERE expires<=$1", &[&time])
                .map_err(|_| "session cleanup failed")?;
            let count: i64 = tx
                .query_one("SELECT COUNT(*) FROM alpha_sessions_v1", &[])
                .map_err(|_| "session count failed")?
                .get(0);
            if count >= limit as i64 {
                return Ok(false);
            }
            tx.execute("INSERT INTO alpha_sessions_v1(token,user_id,credential,expires) VALUES($1,$2,$3,$4)",&[&token.as_slice(),&principal.id,&credential.as_slice(),&expires]).map_err(|_|"session store failed")?;
            tx.commit().map_err(|_| "session commit failed")?;
            return Ok(true);
        }
        let mut connection = self.open()?;
        let tx = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| "session transaction unavailable")?;
        tx.execute("DELETE FROM alpha_sessions_v1 WHERE expires<=?1", [time])
            .map_err(|_| "session cleanup failed")?;
        let count: i64 = tx
            .query_row("SELECT COUNT(*) FROM alpha_sessions_v1", [], |r| r.get(0))
            .map_err(|_| "session count failed")?;
        if count >= limit as i64 {
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO alpha_sessions_v1(token,user_id,credential,expires) VALUES(?1,?2,?3,?4)",
            params![
                token.as_slice(),
                principal.id,
                credential.as_slice(),
                expires
            ],
        )
        .map_err(|_| "session store failed")?;
        tx.commit().map_err(|_| "session commit failed")?;
        Ok(true)
    }
    pub(super) fn get(&self, token: &[u8; 32]) -> Result<Option<(String, Vec<u8>)>> {
        if let Self::Postgres(pool) = self {
            let mut conn = pool.get().map_err(|_| "session database unavailable")?;
            let mut tx = conn
                .build_transaction()
                .read_only(true)
                .start()
                .map_err(|_| "session lookup failed")?;
            tx.batch_execute("SET LOCAL statement_timeout='3000ms'")
                .map_err(|_| "session lookup failed")?;
            let out=tx.query_opt("SELECT user_id,credential FROM alpha_sessions_v1 WHERE token=$1 AND expires>$2",&[&token.as_slice(),&now()?]).map_err(|_|"session lookup failed")?.map(|r|(r.get::<_,String>(0),r.get::<_,Vec<u8>>(1)));
            tx.commit().map_err(|_| "session lookup failed")?;
            return Ok(out.filter(|(id, credential)| key(id) && credential.len() == 32));
        }
        let value = self
            .open()?
            .query_row(
                "SELECT user_id,credential FROM alpha_sessions_v1 WHERE token=?1 AND expires>?2",
                params![token.as_slice(), now()?],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)),
            )
            .optional()
            .map_err(|_| "session lookup failed")?;
        if value
            .as_ref()
            .is_some_and(|(id, credential)| !key(id) || credential.len() != 32)
        {
            return Err("invalid session record".into());
        }
        Ok(value)
    }
    pub(super) fn revoke(&self, token: &[u8; 32]) -> Result<bool> {
        if let Self::Postgres(pool) = self {
            let mut conn = pool.get().map_err(|_| "session database unavailable")?;
            let mut tx = conn.transaction().map_err(|_| "session revoke failed")?;
            tx.batch_execute(
                "SET LOCAL statement_timeout='3000ms'; SET LOCAL lock_timeout='1000ms'",
            )
            .map_err(|_| "session revoke failed")?;
            let n = tx
                .execute(
                    "DELETE FROM alpha_sessions_v1 WHERE token=$1",
                    &[&token.as_slice()],
                )
                .map_err(|_| "session revoke failed")?;
            tx.commit().map_err(|_| "session revoke failed")?;
            return Ok(n == 1);
        }
        self.open()?
            .execute(
                "DELETE FROM alpha_sessions_v1 WHERE token=?1",
                [token.as_slice()],
            )
            .map(|n| n == 1)
            .map_err(|_| "session revoke failed".into())
    }
}
pub(super) fn memory_get(
    sessions: &mut BTreeMap<[u8; 32], Session>,
    token: &[u8; 32],
) -> Option<Principal> {
    sessions.retain(|_, s| s.expires > Instant::now());
    sessions.get(token).map(|s| s.principal.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_password_hash() {
        let a = password_hash("fictional correct horse").unwrap();
        let b = password_hash("fictional correct horse").unwrap();
        assert_ne!(a, b);
        assert!(validate_hash(&a).is_ok());
        assert!(verify(&a, b"fictional correct horse"));
        assert!(!verify(&a, b"incorrect password"));
        assert!(validate_hash(&a.replace("m=19456", "m=1048576")).is_err());
        assert!(password_hash("short").is_err());
    }
}
