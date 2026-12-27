//! Checked data primitives: deterministic explicit dates, exact fixed-point
//! decimal text, byte buffers, Unicode graphemes and bounded regex matching.
use super::{ir::Builtin, value::Value};
use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use regex::RegexBuilder;
use rust_decimal::{Decimal, RoundingStrategy};
use unicode_segmentation::UnicodeSegmentation;
type Result<T> = std::result::Result<T, String>;
fn txt(v: &Value) -> Result<&str> {
    if let Value::Text(s) = v {
        Ok(s)
    } else {
        Err("expected TEXT".into())
    }
}
fn int(v: &Value) -> Result<i64> {
    if let Value::Integer(n) = v {
        Ok(*n)
    } else {
        Err("expected INTEGER".into())
    }
}
fn list(v: &Value) -> Result<&[Value]> {
    if let Value::List(v) = v {
        Ok(v)
    } else {
        Err("expected LIST".into())
    }
}
fn object(pairs: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::map(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
}
fn date(v: &Value) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(txt(v)?, "%Y-%m-%d").map_err(|_| "invalid ISO date".into())
}
fn decimal(v: &Value) -> Result<Decimal> {
    let s = txt(v)?;
    if s.len() > 64 || s.contains(['e', 'E']) {
        return Err("decimal requires bounded ordinary decimal text".into());
    }
    Decimal::from_str_exact(s)
        .map_err(|_| "decimal exceeds fixed-point precision or is malformed".into())
}
fn buffer(bytes: Vec<u8>) -> Result<Value> {
    if bytes.len() > 32768 {
        return Err("byte buffer limit exceeded".into());
    }
    Ok(object([(
        "bytes",
        Value::list(
            bytes
                .into_iter()
                .map(|b| Value::Integer(i64::from(b)))
                .collect(),
        ),
    )]))
}
fn bytes(v: &Value) -> Result<Vec<u8>> {
    let Value::Map(m) = v else {
        return Err("expected checked byte buffer".into());
    };
    if m.len() != 1 {
        return Err("invalid byte buffer fields".into());
    }
    let values = list(m.get("bytes").ok_or("missing bytes")?)?;
    if values.len() > 32768 {
        return Err("byte buffer limit exceeded".into());
    }
    values
        .iter()
        .map(|v| u8::try_from(int(v)?).map_err(|_| "byte outside 0..255".into()))
        .collect()
}
fn from_hex(s: &str) -> Result<Vec<u8>> {
    if s.len() > 65536 || !s.len().is_multiple_of(2) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid bounded hexadecimal text".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| "invalid hex".into()))
        .collect()
}
fn parse_binary_format(s: &str) -> Result<(&str, bool)> {
    let (name, le) = if let Some(v) = s.strip_suffix("le") {
        (v, true)
    } else if let Some(v) = s.strip_suffix("be") {
        (v, false)
    } else {
        return Err("binary format needs le/be suffix".into());
    };
    if !matches!(name, "i16" | "u16" | "i32" | "u32" | "i64" | "u64") {
        return Err("unsupported binary format".into());
    }
    Ok((name, le))
}
fn binary_read(buf: &[u8], offset: i64, format: &str) -> Result<i64> {
    let (kind, le) = parse_binary_format(format)?;
    let start = usize::try_from(offset).map_err(|_| "invalid binary offset")?;
    macro_rules! read {
        ($ty:ty,$len:expr) => {{
            let arr: [u8; $len] = buf
                .get(start..start.checked_add($len).ok_or("offset overflow")?)
                .ok_or("binary read outside buffer")?
                .try_into()
                .map_err(|_| "binary read outside buffer")?;
            let n = if le {
                <$ty>::from_le_bytes(arr)
            } else {
                <$ty>::from_be_bytes(arr)
            };
            i64::try_from(n).map_err(|_| "binary result exceeds signed INTEGER".into())
        }};
    }
    match kind {
        "i16" => read!(i16, 2),
        "u16" => read!(u16, 2),
        "i32" => read!(i32, 4),
        "u32" => read!(u32, 4),
        "i64" => read!(i64, 8),
        "u64" => read!(u64, 8),
        _ => unreachable!(),
    }
}
fn binary_pack(format: &str, value: i64) -> Result<Value> {
    let (kind, le) = parse_binary_format(format)?;
    macro_rules! pack {
        ($ty:ty) => {{
            let n = <$ty>::try_from(value).map_err(|_| "value outside binary integer range")?;
            buffer(if le {
                n.to_le_bytes().to_vec()
            } else {
                n.to_be_bytes().to_vec()
            })
        }};
    }
    match kind {
        "i16" => pack!(i16),
        "u16" => pack!(u16),
        "i32" => pack!(i32),
        "u32" => pack!(u32),
        "i64" => pack!(i64),
        "u64" => pack!(u64),
        _ => unreachable!(),
    }
}
fn regex(
    pattern: &str,
    text: &str,
    mut charge: impl FnMut(u64) -> Result<()>,
) -> Result<regex::Regex> {
    if pattern.len() > 256 || text.len() > 65536 {
        return Err("regex pattern or input limit".into());
    }
    charge((pattern.len() as u64 + 1) * (text.len() as u64 + 1) / 8 + 1)?;
    RegexBuilder::new(pattern)
        .size_limit(1_048_576)
        .dfa_size_limit(1_048_576)
        .build()
        .map_err(|_| "invalid or too-complex regex".into())
}
pub(super) fn execute(
    b: Builtin,
    args: &[Value],
    mut charge: impl FnMut(u64) -> Result<()>,
) -> Result<Value> {
    use Builtin::*;
    charge(1)?;
    match b {
        DateOp => match txt(&args[0])? {
            "add_days" => {
                let days = Duration::try_days(int(&args[2])?).ok_or("date duration overflow")?;
                Ok(Value::text(
                    date(&args[1])?
                        .checked_add_signed(days)
                        .ok_or("date overflow")?
                        .format("%Y-%m-%d")
                        .to_string(),
                ))
            }
            "days_between" => Ok(Value::Integer(
                (date(&args[2])? - date(&args[1])?).num_days(),
            )),
            "weekday" => Ok(Value::Integer(i64::from(
                date(&args[1])?.weekday().number_from_monday(),
            ))),
            "unix_seconds" => {
                let dt = DateTime::parse_from_rfc3339(txt(&args[1])?)
                    .map_err(|_| "invalid RFC3339 timestamp")?;
                Ok(Value::Integer(dt.timestamp()))
            }
            "rfc3339" => Ok(Value::text(
                DateTime::<Utc>::from_timestamp(int(&args[1])?, 0)
                    .ok_or("timestamp outside supported range")?
                    .to_rfc3339(),
            )),
            _ => Err("unknown date operation".into()),
        },
        DecimalOp => {
            let (a, c, scale) = (decimal(&args[1])?, decimal(&args[2])?, int(&args[3])?);
            if !(0..=18).contains(&scale) {
                return Err("decimal scale must be 0..18".into());
            }
            let result = match txt(&args[0])? {
                "add" => a.checked_add(c),
                "sub" => a.checked_sub(c),
                "mul" => a.checked_mul(c),
                "div" => a.checked_div(c),
                "compare" => {
                    return Ok(Value::Integer(match a.cmp(&c) {
                        std::cmp::Ordering::Less => -1,
                        std::cmp::Ordering::Equal => 0,
                        std::cmp::Ordering::Greater => 1,
                    }))
                }
                _ => return Err("unknown decimal operation".into()),
            }
            .ok_or("decimal overflow or division by zero")?;
            let mut rounded =
                result.round_dp_with_strategy(scale as u32, RoundingStrategy::MidpointNearestEven);
            rounded.rescale(scale as u32);
            if rounded.scale() != scale as u32 {
                return Err("fixed decimal scale overflow".into());
            }
            Ok(Value::text(rounded.to_string()))
        }
        BytesEncode => {
            let format = txt(&args[1])?;
            let bytes = match format {
                "list" => list(&args[0])?
                    .iter()
                    .map(|v| u8::try_from(int(v)?).map_err(|_| "byte outside 0..255".into()))
                    .collect::<Result<Vec<_>>>()?,
                "utf8" => txt(&args[0])?.as_bytes().to_vec(),
                "hex" => from_hex(txt(&args[0])?)?,
                "base64" => {
                    let s = txt(&args[0])?;
                    if s.len() > 43692 {
                        return Err("base64 input limit".into());
                    }
                    STANDARD.decode(s).map_err(|_| "invalid base64")?
                }
                _ => return Err("unknown byte encoding".into()),
            };
            charge(bytes.len() as u64)?;
            buffer(bytes)
        }
        BytesDecode => {
            let b = bytes(&args[0])?;
            charge(b.len() as u64)?;
            let s = match txt(&args[1])? {
                "utf8" => String::from_utf8(b).map_err(|_| "invalid UTF-8")?,
                "hex" => b.iter().map(|n| format!("{n:02x}")).collect(),
                "base64" => STANDARD.encode(b),
                _ => return Err("unknown byte decoding".into()),
            };
            Ok(Value::text(s))
        }
        BinaryRead => {
            let b = bytes(&args[0])?;
            charge(b.len() as u64)?;
            Ok(Value::Integer(binary_read(
                &b,
                int(&args[1])?,
                txt(&args[2])?,
            )?))
        }
        BinaryPack => binary_pack(txt(&args[0])?, int(&args[1])?),
        Bitwise => {
            let a = int(&args[1])?;
            let b = int(&args[2])?;
            Ok(Value::Integer(match txt(&args[0])? {
                "and" => a & b,
                "or" => a | b,
                "xor" => a ^ b,
                "not" => !a,
                "shl" | "shr" | "ushr" => {
                    let s = u32::try_from(b).map_err(|_| "shift outside range")?;
                    if s >= 64 {
                        return Err("shift outside 0..63".into());
                    }
                    match txt(&args[0])? {
                        "shl" => a << s,
                        "shr" => a >> s,
                        _ => ((a as u64) >> s) as i64,
                    }
                }
                _ => return Err("unknown bitwise operation".into()),
            }))
        }
        Graphemes => {
            let s = txt(&args[0])?;
            if s.len() > 65536 {
                return Err("grapheme input limit".into());
            }
            charge(s.len() as u64)?;
            let result = s.graphemes(true).map(Value::text).collect::<Vec<_>>();
            if result.len() > 32768 {
                return Err("grapheme count limit".into());
            }
            Ok(Value::list(result))
        }
        RegexFind => {
            let p = txt(&args[0])?;
            let s = txt(&args[1])?;
            let re = regex(p, s, &mut charge)?;
            let mut out = Vec::new();
            let mut captured_bytes = 0usize;
            let mut result_items = 1usize;
            for cap in re.captures_iter(s) {
                if out.len() >= 4096 {
                    return Err("regex match limit".into());
                }
                // Bound aggregate captures before materializing nested copies.
                // Repeated/nested groups can otherwise multiply the input into
                // a much larger temporary result before VM value validation.
                let bytes = cap
                    .iter()
                    .flatten()
                    .map(|m| m.as_str().len())
                    .sum::<usize>();
                captured_bytes = captured_bytes
                    .checked_add(bytes)
                    .ok_or("regex capture byte limit")?;
                if captured_bytes > 1_048_576 {
                    return Err("regex capture byte limit".into());
                }
                result_items = result_items
                    .checked_add(cap.len() + 4)
                    .ok_or("regex capture item limit")?;
                if result_items > 65_536 {
                    return Err("regex capture item limit".into());
                }
                charge(cap.len() as u64 + (bytes / 64) as u64)?;
                let m = cap.get(0).unwrap();
                let groups = (1..cap.len())
                    .map(|i| {
                        cap.get(i)
                            .map(|c| Value::text(c.as_str()))
                            .unwrap_or(Value::Nothing)
                    })
                    .collect::<Vec<_>>();
                out.push(object([
                    ("text", Value::text(m.as_str())),
                    ("start", Value::Integer(m.start() as i64)),
                    ("end", Value::Integer(m.end() as i64)),
                    ("groups", Value::list(groups)),
                ]));
            }
            Ok(Value::list(out))
        }
        RegexReplace => {
            let p = txt(&args[0])?;
            let s = txt(&args[1])?;
            let replacement = txt(&args[2])?;
            if replacement.len() > 256 {
                return Err("regex replacement limit".into());
            }
            let re = regex(p, s, &mut charge)?;
            let mut out = String::new();
            let mut last = 0;
            for cap in re.captures_iter(s) {
                let m = cap.get(0).unwrap();
                out.push_str(&s[last..m.start()]);
                cap.expand(replacement, &mut out);
                last = m.end();
                if out.len() > 262144 {
                    return Err("regex output limit".into());
                }
                charge(1)?;
            }
            out.push_str(&s[last..]);
            if out.len() > 262144 {
                return Err("regex output limit".into());
            }
            Ok(Value::text(out))
        }
        _ => Err("unsupported data operation".into()),
    }
}
