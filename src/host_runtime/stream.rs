//! Explicit compare-and-replace and bounded row streaming. No arbitrary paths.
use super::{map, read_file, Result, MAX_BYTES};
use crate::core::value::Value;
use rand::{rngs::OsRng, RngCore};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    sync::Mutex,
};
static REPLACE_LOCK: Mutex<()> = Mutex::new(());
const STREAM_MAX: u64 = 64 * 1024 * 1024;
fn file(path: &Path) -> Result<File> {
    let f = File::open(path).map_err(|_| "stream file unavailable")?;
    if f.metadata()
        .map_err(|_| "stream metadata unavailable")?
        .len()
        > STREAM_MAX
    {
        return Err("stream file limit is 64 MiB".into());
    }
    Ok(f)
}
pub(super) fn replace(path: &Path, expected: &str, replacement: &str) -> Result<Value> {
    if expected.len() > MAX_BYTES || replacement.len() > MAX_BYTES {
        return Err("replace exceeds byte limit".into());
    }
    let _guard = REPLACE_LOCK.lock().map_err(|_| "replace unavailable")?;
    if read_file(path)? != expected {
        return Err("replace conflict: previous contents changed".into());
    }
    let parent = path.parent().ok_or("replace parent unavailable")?;
    let permissions = fs::metadata(path)
        .map_err(|_| "replace metadata unavailable")?
        .permissions();
    let mut random = [0u8; 16];
    OsRng
        .try_fill_bytes(&mut random)
        .map_err(|_| "replace entropy unavailable")?;
    let temporary = parent.join(format!(
        ".alpha-replace-{}",
        random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    ));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|_| "replace temporary create failed")?;
    let result = (|| -> Result<()> {
        f.set_permissions(permissions)
            .map_err(|_| "replace permissions failed")?;
        f.write_all(replacement.as_bytes())
            .map_err(|_| "replace write failed")?;
        f.sync_all().map_err(|_| "replace sync failed")?;
        drop(f);
        if read_file(path)? != expected {
            return Err("replace conflict before commit".into());
        }
        fs::rename(&temporary, path).map_err(|_| "atomic replace failed")?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result?;
    Ok(Value::Integer(replacement.len() as i64))
}
fn bounds(offset: i64, count: i64) -> Result<(usize, usize)> {
    if !(0..=1_000_000).contains(&offset) || !(1..=1000).contains(&count) {
        return Err("stream requires offset 0..1000000, count 1..1000".into());
    }
    Ok((offset as usize, count as usize))
}
fn next(offset: usize, count: usize, more: bool) -> Value {
    if more {
        Value::Integer((offset + count) as i64)
    } else {
        Value::Nothing
    }
}
pub(super) fn csv_page(path: &Path, offset: i64, count: i64) -> Result<Value> {
    let (offset, count) = bounds(offset, count)?;
    let mut reader = csv::Reader::from_reader(file(path)?.take(STREAM_MAX + 1));
    let header = reader.headers().map_err(|_| "invalid CSV header")?.clone();
    if header.is_empty()
        || header.len() > 128
        || header.iter().any(|s| s.is_empty())
        || header.iter().collect::<HashSet<_>>().len() != header.len()
    {
        return Err("CSV requires unique bounded headers".into());
    }
    let mut records = reader.records();
    for _ in 0..offset {
        match records.next() {
            Some(Ok(_)) => {}
            Some(Err(_)) => return Err("invalid CSV row".into()),
            None => {
                return Ok(map([
                    ("rows", Value::list(vec![])),
                    ("next", Value::Nothing),
                ]))
            }
        }
    }
    let mut rows = Vec::new();
    let mut bytes = 0usize;
    for _ in 0..count {
        let Some(row) = records.next() else { break };
        let row = row.map_err(|_| "invalid CSV row")?;
        let mut out = BTreeMap::new();
        for (key, val) in header.iter().zip(row.iter()) {
            bytes = bytes.saturating_add(key.len() + val.len());
            if bytes > MAX_BYTES {
                return Err("CSV page byte limit".into());
            }
            out.insert(key.into(), Value::text(val));
        }
        rows.push(Value::map(out));
    }
    let more = match records.next() {
        Some(Ok(_)) => true,
        Some(Err(_)) => return Err("invalid CSV row".into()),
        None => false,
    };
    let cursor = next(offset, rows.len(), more);
    Ok(map([("rows", Value::list(rows)), ("next", cursor)]))
}
fn read_line(r: &mut BufReader<File>) -> Result<Option<String>> {
    let mut bytes = Vec::new();
    let n = r
        .by_ref()
        .take(65537)
        .read_until(b'\n', &mut bytes)
        .map_err(|_| "stream line read failed")?;
    if n == 0 {
        return Ok(None);
    }
    if n > 65536 {
        return Err("stream line exceeds 64 KiB".into());
    }
    let s = String::from_utf8(bytes).map_err(|_| "stream text must be UTF-8")?;
    Ok(Some(s.trim_end_matches(['\r', '\n']).to_owned()))
}
pub(super) fn regex_page(path: &Path, pattern: &str, offset: i64, count: i64) -> Result<Value> {
    let (offset, count) = bounds(offset, count)?;
    if pattern.len() > 256 {
        return Err("regex pattern limit".into());
    }
    let re = regex::RegexBuilder::new(pattern)
        .size_limit(MAX_BYTES)
        .dfa_size_limit(MAX_BYTES)
        .build()
        .map_err(|_| "invalid stream regex")?;
    let mut reader = BufReader::new(file(path)?);
    for _ in 0..offset {
        if read_line(&mut reader)?.is_none() {
            return Ok(map([
                ("rows", Value::list(vec![])),
                ("next", Value::Nothing),
            ]));
        }
    }
    let mut rows = Vec::new();
    let mut scanned = 0usize;
    let mut bytes = 0usize;
    for i in 0..count {
        let Some(line) = read_line(&mut reader)? else {
            break;
        };
        scanned += 1;
        bytes = bytes.saturating_add(line.len());
        if bytes > MAX_BYTES {
            return Err("regex page processing byte limit".into());
        }
        let matches = re
            .find_iter(&line)
            .take(4097)
            .map(|m| Value::text(m.as_str()))
            .collect::<Vec<_>>();
        if matches.len() > 4096 {
            return Err("regex page match limit".into());
        }
        if !matches.is_empty() {
            rows.push(map([
                ("line", Value::Integer((offset + i + 1) as i64)),
                ("matches", Value::list(matches)),
            ]));
        }
    }
    let more = !reader
        .fill_buf()
        .map_err(|_| "stream unavailable")?
        .is_empty();
    Ok(map([
        ("rows", Value::list(rows)),
        ("next", next(offset, scanned, more)),
    ]))
}
