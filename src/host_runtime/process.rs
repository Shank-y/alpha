//! Explicit trusted executable grants; no shell interpolation or inherited environment.
//! These bounds are not an OS sandbox for a malicious executable or its descendants.
use super::{Result, MAX_GRANTS};
use crate::core::value::Value;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};
const MAX_IO: usize = 32768;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProcessGrant {
    pub alias: String,
    executable: PathBuf,
    sha256: String,
    args: Vec<String>,
    workdir: PathBuf,
    timeout_ms: u64,
}
fn digest(path: &Path) -> Result<String> {
    let f = File::open(path).map_err(|_| "process executable unavailable")?;
    if !f
        .metadata()
        .map_err(|_| "process executable metadata unavailable")?
        .is_file()
    {
        return Err("process executable must be regular file".into());
    }
    let mut reader = f.take(128 * 1024 * 1024 + 1);
    let mut h = Sha256::new();
    let mut buf = [0; 8192];
    let mut n = 0usize;
    loop {
        let got = reader
            .read(&mut buf)
            .map_err(|_| "process fingerprint unavailable")?;
        if got == 0 {
            break;
        }
        n += got;
        if n > 128 * 1024 * 1024 {
            return Err("process executable exceeds fingerprint limit".into());
        }
        h.update(&buf[..got]);
    }
    Ok(format!("{:x}", h.finalize()))
}
impl ProcessGrant {
    pub(super) fn validate(&self, root: &Path) -> Result<()> {
        if self.args.len() > 32
            || self.args.iter().any(|a| a.len() > 4096 || a.contains('\0'))
            || !(100..=5000).contains(&self.timeout_ms)
            || !self.executable.is_absolute()
            || self.sha256.len() != 64
            || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("invalid process grant".into());
        }
        super::validate_relative(&self.workdir)?;
        let dir = root
            .join(&self.workdir)
            .canonicalize()
            .map_err(|_| "process working directory unavailable")?;
        if !dir.starts_with(root) || !dir.is_dir() {
            return Err("process working directory escapes root".into());
        }
        let exe = self
            .executable
            .canonicalize()
            .map_err(|_| "process executable unavailable")?;
        let name = exe
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "sh" | "bash"
                | "dash"
                | "zsh"
                | "fish"
                | "cmd"
                | "powershell"
                | "pwsh"
                | "wscript"
                | "cscript"
        ) {
            return Err("shell executables are not process grants".into());
        }
        if digest(&exe)? != self.sha256.to_ascii_lowercase() {
            return Err("process executable fingerprint mismatch".into());
        }
        Ok(())
    }
}
enum Event {
    Output(bool, Result<Vec<u8>>),
    Input(Result<()>),
}
fn bounded_reader(mut stream: impl Read, sender: mpsc::Sender<Event>, stderr: bool) {
    let mut bytes = Vec::new();
    let result = stream
        .by_ref()
        .take((MAX_IO + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "process output unavailable".to_owned())
        .and_then(|_| {
            if bytes.len() > MAX_IO {
                Err("process output limit exceeded".into())
            } else {
                Ok(bytes)
            }
        });
    let _ = sender.send(Event::Output(stderr, result));
}
fn run(root: &Path, grant: &ProcessGrant, input: &str) -> Result<Value> {
    if input.len() > MAX_IO {
        return Err("process input exceeds limit".into());
    }
    grant.validate(root)?;
    let mut child = Command::new(
        grant
            .executable
            .canonicalize()
            .map_err(|_| "process executable missing")?,
    )
    .args(&grant.args)
    .current_dir(root.join(&grant.workdir))
    .env_clear()
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .map_err(|_| "process launch failed")?;
    let stdout = child.stdout.take().ok_or("process output unavailable")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("process error output unavailable")?;
    let mut stdin = child.stdin.take().ok_or("process input unavailable")?;
    let input = input.as_bytes().to_vec();
    let (tx, rx) = mpsc::channel();
    let a = tx.clone();
    std::thread::spawn(move || bounded_reader(stdout, a, false));
    let a = tx.clone();
    std::thread::spawn(move || bounded_reader(stderr, a, true));
    std::thread::spawn(move || {
        let result = stdin
            .write_all(&input)
            .map_err(|_| "process input write failed".to_owned());
        drop(stdin);
        let _ = tx.send(Event::Input(result));
    });
    let deadline = Instant::now() + Duration::from_millis(grant.timeout_ms);
    let outcome = (|| {
        let (mut out, mut err, mut input_done, mut status) = (None, None, false, None);
        loop {
            if Instant::now() >= deadline {
                return Err("process timed out".into());
            }
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(Event::Output(false, result)) => out = Some(result?),
                Ok(Event::Output(true, result)) => err = Some(result?),
                Ok(Event::Input(result)) => {
                    result?;
                    input_done = true;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if status.is_none() {
                status = child.try_wait().map_err(|_| "process status unavailable")?;
            }
            if input_done && out.is_some() && err.is_some() && status.is_some() {
                let code = status.and_then(|s| s.code()).map(i64::from).unwrap_or(-1);
                let out = String::from_utf8(out.take().unwrap())
                    .map_err(|_| "process output must be UTF-8")?;
                let err = String::from_utf8(err.take().unwrap())
                    .map_err(|_| "process error must be UTF-8")?;
                return Ok(super::map([
                    ("status", Value::Integer(code)),
                    ("stdout", Value::text(out)),
                    ("stderr", Value::text(err)),
                ]));
            }
        }
    })();
    if outcome.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    outcome
}
pub(super) fn validate(grants: &[ProcessGrant], root: &Path) -> Result<()> {
    if grants.len() > MAX_GRANTS {
        return Err("process grant limit".into());
    }
    for grant in grants {
        grant.validate(root)?;
    }
    Ok(())
}
pub(super) fn call(
    grants: &[ProcessGrant],
    root: &Path,
    alias: &str,
    input: &str,
) -> Result<Value> {
    let grant = grants
        .iter()
        .find(|g| g.alias == alias)
        .ok_or("process capability denied")?;
    run(root, grant, input)
}
pub(super) fn pipeline(
    grants: &[ProcessGrant],
    root: &Path,
    aliases: &Value,
    input: &str,
) -> Result<Value> {
    let Value::List(aliases) = aliases else {
        return Err("pipeline requires aliases".into());
    };
    if aliases.is_empty() || aliases.len() > 4 {
        return Err("pipeline allows 1..4 stages".into());
    }
    let plan = aliases
        .iter()
        .map(|a| {
            let alias = super::text(a)?;
            grants
                .iter()
                .find(|g| g.alias == alias)
                .ok_or_else(|| "process capability denied".to_string())
        })
        .collect::<Result<Vec<_>>>()?;
    for grant in &plan {
        grant.validate(root)?;
    }
    let mut next = input.to_owned();
    let mut results = Vec::new();
    for grant in plan {
        let r = run(root, grant, &next)?;
        let Value::Map(m) = &r else { unreachable!() };
        let ok = m.get("status") == Some(&Value::Integer(0));
        next = super::text(m.get("stdout").ok_or("missing output")?)?.to_owned();
        results.push(r);
        if !ok {
            break;
        }
    }
    Ok(Value::list(results))
}
