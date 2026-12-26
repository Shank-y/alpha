//! Bounded checked numeric kernels. Approximate science uses finite f64; exact
//! financial calculations use DECIMAL_OP instead.
use super::{ir::Builtin, value::Value};
use std::collections::BTreeMap;
type Result<T> = std::result::Result<T, String>;
fn text(v: &Value) -> Result<&str> {
    if let Value::Text(s) = v {
        Ok(s)
    } else {
        Err("TEXT required".into())
    }
}
fn list(v: &Value) -> Result<&[Value]> {
    if let Value::List(v) = v {
        Ok(v)
    } else {
        Err("LIST required".into())
    }
}
fn map(v: &Value) -> Result<&BTreeMap<std::sync::Arc<str>, Value>> {
    if let Value::Map(m) = v {
        Ok(m)
    } else {
        Err("MAP required".into())
    }
}
fn get<'a>(m: &'a BTreeMap<std::sync::Arc<str>, Value>, name: &str) -> Result<&'a Value> {
    m.get(name).ok_or_else(|| format!("missing field {name}"))
}
fn integer(v: &Value) -> Result<i64> {
    if let Value::Integer(n) = v {
        Ok(*n)
    } else {
        Err("INTEGER required".into())
    }
}
fn number(v: &Value) -> Result<f64> {
    match v {
        Value::Integer(n) if n.unsigned_abs() <= 9_007_199_254_740_992 => Ok(*n as f64),
        Value::Decimal(n) if n.is_finite() => Ok(*n),
        _ => {
            Err("numeric kernel requires finite numbers and exactly representable integers".into())
        }
    }
}
fn finite(n: f64) -> Result<f64> {
    if n.is_finite() {
        Ok(n)
    } else {
        Err("numeric kernel overflow".into())
    }
}
fn output(n: f64) -> Result<Value> {
    Ok(Value::Decimal(finite(n)?))
}
fn object(pairs: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::map(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
}
fn nums(v: &Value) -> Result<Vec<f64>> {
    let l = list(v)?;
    if l.len() > 32768 {
        return Err("numeric list limit".into());
    }
    l.iter().map(number).collect()
}
struct Tensor {
    shape: Vec<usize>,
    data: Vec<f64>,
}
fn shape(v: &Value) -> Result<Vec<usize>> {
    let dims = list(v)?;
    if dims.is_empty() || dims.len() > 6 {
        return Err("tensor rank must be 1–6".into());
    }
    let mut product = 1usize;
    let mut result = Vec::new();
    for dim in dims {
        let d = usize::try_from(integer(dim)?).map_err(|_| "invalid dimension")?;
        if d == 0 || d > 4096 {
            return Err("tensor dimension outside range".into());
        }
        product = product
            .checked_mul(d)
            .filter(|n| *n <= 32768)
            .ok_or("tensor size limit")?;
        result.push(d);
    }
    Ok(result)
}
impl Tensor {
    fn checked(shape_value: &Value, data: &Value) -> Result<Self> {
        let shape = shape(shape_value)?;
        let data = nums(data)?;
        if shape.iter().product::<usize>() != data.len() {
            return Err("tensor shape/data length mismatch".into());
        }
        Ok(Self { shape, data })
    }
    fn from(v: &Value) -> Result<Self> {
        let m = map(v)?;
        if m.len() != 2 {
            return Err("invalid tensor fields".into());
        }
        Self::checked(get(m, "shape")?, get(m, "data")?)
    }
    fn value(self) -> Result<Value> {
        Ok(object([
            (
                "shape",
                Value::list(
                    self.shape
                        .into_iter()
                        .map(|x| Value::Integer(x as i64))
                        .collect(),
                ),
            ),
            (
                "data",
                Value::list(self.data.into_iter().map(output).collect::<Result<_>>()?),
            ),
        ]))
    }
}
fn matrix_multiply(
    a: &Tensor,
    b: &Tensor,
    charge: &mut impl FnMut(u64) -> Result<()>,
) -> Result<Value> {
    if a.shape.len() != 2 || b.shape.len() != 2 || a.shape[1] != b.shape[0] {
        return Err("matrix dimensions do not match".into());
    }
    let (m, k, n) = (a.shape[0], a.shape[1], b.shape[1]);
    let count = m
        .checked_mul(n)
        .filter(|v| *v <= 32768)
        .ok_or("matrix output limit")?;
    charge((count * k) as u64)?;
    let mut out = vec![0.0; count];
    for i in 0..m {
        for j in 0..n {
            let mut sum = 0.0;
            for t in 0..k {
                sum = finite(sum + finite(a.data[i * k + t] * b.data[t * n + j])?)?;
            }
            out[i * n + j] = sum;
        }
    }
    Tensor {
        shape: vec![m, n],
        data: out,
    }
    .value()
}
fn solve(a: &Tensor, b: &Tensor, charge: &mut impl FnMut(u64) -> Result<()>) -> Result<Value> {
    if a.shape.len() != 2 || a.shape[0] != a.shape[1] || b.shape != [a.shape[0]] || a.shape[0] > 64
    {
        return Err("solve requires square matrix (<=64) and matching vector".into());
    }
    let n = a.shape[0];
    charge((n * n * n + n * n) as u64)?;
    let mut m = a.data.clone();
    let mut rhs = b.data.clone();
    let max = m.iter().map(|v| v.abs()).fold(0.0, f64::max);
    if max == 0.0 {
        return Err("singular matrix".into());
    }
    for col in 0..n {
        let pivot = (col..n)
            .max_by(|i, j| m[i * n + col].abs().total_cmp(&m[j * n + col].abs()))
            .unwrap();
        if m[pivot * n + col].abs() <= max * 1e-12 {
            return Err("singular or ill-conditioned matrix".into());
        }
        if pivot != col {
            for k in 0..n {
                m.swap(pivot * n + k, col * n + k);
            }
            rhs.swap(pivot, col);
        }
        let d = m[col * n + col];
        for k in col..n {
            m[col * n + k] = finite(m[col * n + k] / d)?;
        }
        rhs[col] = finite(rhs[col] / d)?;
        for row in 0..n {
            if row != col {
                let factor = m[row * n + col];
                for k in col..n {
                    m[row * n + k] = finite(m[row * n + k] - factor * m[col * n + k])?;
                }
                rhs[row] = finite(rhs[row] - factor * rhs[col])?;
            }
        }
    }
    Tensor {
        shape: vec![n],
        data: rhs,
    }
    .value()
}
fn tensor_op(
    op: &str,
    a: Tensor,
    b: &Value,
    charge: &mut impl FnMut(u64) -> Result<()>,
) -> Result<Value> {
    charge(a.data.len() as u64)?;
    if op == "transpose" {
        if a.shape.len() != 2 {
            return Err("transpose requires matrix".into());
        }
        let (m, n) = (a.shape[0], a.shape[1]);
        let mut out = vec![0.0; a.data.len()];
        for i in 0..m {
            for j in 0..n {
                out[j * m + i] = a.data[i * n + j];
            }
        }
        return Tensor {
            shape: vec![n, m],
            data: out,
        }
        .value();
    }
    let b = Tensor::from(b)?;
    charge(b.data.len() as u64)?;
    match op {
        "matmul" => matrix_multiply(&a, &b, charge),
        "solve" => solve(&a, &b, charge),
        "dot" => {
            if a.shape != b.shape || a.shape.len() != 1 {
                return Err("dot requires matching vectors".into());
            }
            output(
                a.data
                    .iter()
                    .zip(b.data)
                    .try_fold(0.0, |s, (a, b)| finite(s + finite(a * b)?))?,
            )
        }
        "add" | "sub" | "mul" | "div" => {
            if a.shape != b.shape {
                return Err("tensor shapes do not match".into());
            }
            let data = a
                .data
                .into_iter()
                .zip(b.data)
                .map(|(a, b)| {
                    finite(match op {
                        "add" => a + b,
                        "sub" => a - b,
                        "mul" => a * b,
                        _ => a / b,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            Tensor {
                shape: a.shape,
                data,
            }
            .value()
        }
        _ => Err("unknown tensor operation".into()),
    }
}
fn stats(
    op: &str,
    data: &Value,
    arg: &Value,
    charge: &mut impl FnMut(u64) -> Result<()>,
) -> Result<Value> {
    if op == "sample" {
        let data = list(data)?;
        let m = map(arg)?;
        let count =
            usize::try_from(integer(get(m, "count")?)?).map_err(|_| "invalid sample count")?;
        if count > data.len() || data.len() > 32768 {
            return Err("sample limit".into());
        }
        let mut seed = integer(get(m, "seed")?)? as u64;
        if seed == 0 {
            seed = 0x9e3779b97f4a7c15;
        }
        let mut idx = (0..data.len()).collect::<Vec<_>>();
        charge(data.len() as u64)?;
        for i in 0..count {
            let range = (idx.len() - i) as u64;
            let ceiling = u64::MAX - u64::MAX % range;
            let value = loop {
                charge(1)?;
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                if seed < ceiling {
                    break seed % range;
                }
            };
            idx.swap(i, i + value as usize);
        }
        return Ok(Value::list(
            idx[..count].iter().map(|i| data[*i].clone()).collect(),
        ));
    }
    let mut x = nums(data)?;
    if x.is_empty() {
        return Err("statistics require nonempty numeric list".into());
    }
    charge(x.len() as u64)?;
    match op {
        "mean" | "variance" | "stdev" => {
            let mut mean = 0.0;
            let mut m2 = 0.0;
            for (i, v) in x.iter().enumerate() {
                let delta = finite(v - mean)?;
                mean = finite(mean + delta / (i + 1) as f64)?;
                m2 = finite(m2 + delta * (v - mean))?;
            }
            if op == "mean" {
                output(mean)
            } else if x.len() < 2 {
                Err("sample variance needs at least two values".into())
            } else {
                let var = (m2 / (x.len() - 1) as f64).max(0.0);
                output(if op == "variance" { var } else { var.sqrt() })
            }
        }
        "median" | "quantile" => {
            charge((x.len() as u64) * u64::from(x.len().ilog2() + 1))?;
            x.sort_by(f64::total_cmp);
            let p = if op == "median" { 0.5 } else { number(arg)? };
            if !(0.0..=1.0).contains(&p) {
                return Err("quantile outside 0..1".into());
            }
            let f = p * (x.len() - 1) as f64;
            let lo = f.floor() as usize;
            let hi = f.ceil() as usize;
            output(x[lo] * (1.0 - f.fract()) + x[hi] * f.fract())
        }
        "rolling_mean" => {
            let window = usize::try_from(integer(arg)?).map_err(|_| "invalid window")?;
            if window == 0 || window > x.len() {
                return Err("invalid rolling window".into());
            }
            let mut sum = x[..window].iter().try_fold(0.0, |s, v| finite(s + v))?;
            let mut out = vec![output(sum / window as f64)?];
            for i in window..x.len() {
                sum = finite(sum - x[i - window] + x[i])?;
                out.push(output(sum / window as f64)?);
            }
            Ok(Value::list(out))
        }
        "linear_regression" => {
            let y = nums(arg)?;
            if x.len() != y.len() || x.len() < 2 {
                return Err("regression requires matching numeric lists".into());
            }
            charge(y.len() as u64)?;
            let (mut mx, mut my, mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for (i, (x, y)) in x.into_iter().zip(y).enumerate() {
                let (dx, dy) = (finite(x - mx)?, finite(y - my)?);
                let n = (i + 1) as f64;
                mx = finite(mx + dx / n)?;
                my = finite(my + dy / n)?;
                xx = finite(xx + dx * (x - mx))?;
                xy = finite(xy + dx * (y - my))?;
                yy = finite(yy + dy * (y - my))?;
            }
            if xx <= 0.0 {
                return Err("regression x variance is zero".into());
            }
            let slope = finite(xy / xx)?;
            let intercept = finite(my - slope * mx)?;
            let r2 = if yy > 0.0 {
                (xy / xx.sqrt() / yy.sqrt()).powi(2).clamp(0.0, 1.0)
            } else {
                1.0
            };
            Ok(object([
                ("slope", output(slope)?),
                ("intercept", output(intercept)?),
                ("r2", output(r2)?),
            ]))
        }
        _ => Err("unknown statistic".into()),
    }
}
fn table(
    op: &str,
    data: &Value,
    arg: &Value,
    charge: &mut impl FnMut(u64) -> Result<()>,
) -> Result<Value> {
    let rows = list(data)?;
    if rows.len() > 10000 {
        return Err("table row limit".into());
    }
    charge(rows.len() as u64)?;
    for row in rows {
        let _ = map(row)?;
    }
    match op {
        "select" => {
            let cols = list(arg)?;
            if cols.len() > 128 {
                return Err("column limit".into());
            }
            charge((cols.len() * rows.len()) as u64)?;
            let mut out = Vec::new();
            for row in rows {
                let m = map(row)?;
                let mut selected = BTreeMap::new();
                for col in cols {
                    let k = text(col)?;
                    if selected.insert(k.into(), get(m, k)?.clone()).is_some() {
                        return Err("duplicate selected column".into());
                    }
                }
                out.push(Value::map(selected));
            }
            Ok(Value::list(out))
        }
        "filter_eq" => {
            let spec = map(arg)?;
            let key = text(get(spec, "key")?)?;
            let target = get(spec, "value")?;
            let mut out = Vec::new();
            for row in rows {
                if super::vm::equal(get(map(row)?, key)?, target) {
                    out.push(row.clone());
                }
            }
            Ok(Value::list(out))
        }
        "group_sum" => {
            let spec = map(arg)?;
            let group = text(get(spec, "group")?)?;
            let field = text(get(spec, "field")?)?;
            let mut totals = BTreeMap::<std::sync::Arc<str>, f64>::new();
            for row in rows {
                let m = map(row)?;
                let k = text(get(m, group)?)?;
                let n = number(get(m, field)?)?;
                let sum = totals.entry(k.into()).or_insert(0.0);
                *sum = finite(*sum + n)?;
            }
            Ok(Value::map(
                totals
                    .into_iter()
                    .map(|(k, n)| (k, Value::Decimal(n)))
                    .collect(),
            ))
        }
        "join" => {
            let spec = map(arg)?;
            let right = list(get(spec, "right")?)?;
            let left_key = text(get(spec, "left_key")?)?;
            let right_key = text(get(spec, "right_key")?)?;
            if right.len() > 10000 {
                return Err("join row limit".into());
            }
            charge((rows.len() * right.len()) as u64)?;
            let mut out = Vec::new();
            for a in rows {
                let x = get(map(a)?, left_key)?;
                for b in right {
                    if super::vm::equal(x, get(map(b)?, right_key)?) {
                        if out.len() >= 10000 {
                            return Err("join output limit".into());
                        }
                        out.push(object([("left", a.clone()), ("right", b.clone())]));
                    }
                }
            }
            Ok(Value::list(out))
        }
        _ => Err("unknown table operation".into()),
    }
}
fn xml(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_control() && !matches!(c, '\t' | '\n' | '\r') {
                '�'
            } else {
                c
            }
        })
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn chart(
    labels: &Value,
    data: &Value,
    title: &Value,
    charge: &mut impl FnMut(u64) -> Result<()>,
) -> Result<Value> {
    let labels = list(labels)?;
    let values = nums(data)?;
    let title = text(title)?;
    if labels.is_empty()
        || labels.len() != values.len()
        || labels.len() > 50
        || title.len() > 128
        || values.iter().any(|v| *v < 0.0)
    {
        return Err("invalid bar chart data".into());
    }
    charge(labels.len() as u64)?;
    let height = 100 + labels.len() * 34;
    let max = values.iter().copied().fold(0.0, f64::max).max(1.0);
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="{height}" viewBox="0 0 640 {height}" role="img"><title>{}</title><rect width="100%" height="100%" fill="white"/><g font-family="sans-serif" font-size="14" fill="#132435"><text x="24" y="32" font-size="22" font-weight="bold">{}</text>"##,
        xml(title),
        xml(title)
    );
    for (i, (label, n)) in labels.iter().zip(values).enumerate() {
        let label = text(label)?;
        if label.len() > 80 {
            return Err("chart label limit".into());
        }
        let y = 55 + 34 * i;
        let width = 360.0 * n / max;
        svg.push_str(&format!(r##"<text x="24" y="{}">{}</text><rect x="200" y="{y}" width="{width:.2}" height="22" fill="#187C73" rx="4"/><text x="570" y="{}">{n:.2}</text>"##,y+16,xml(label),y+16));
    }
    svg.push_str("</g></svg>");
    Ok(Value::text(svg))
}
pub(super) fn execute(
    b: Builtin,
    args: &[Value],
    mut charge: impl FnMut(u64) -> Result<()>,
) -> Result<Value> {
    use Builtin::*;
    charge(1)?;
    match b {
        TensorCreate => {
            let tensor = Tensor::checked(&args[0], &args[1])?;
            charge(tensor.data.len() as u64)?;
            tensor.value()
        }
        TensorOp => tensor_op(
            text(&args[0])?,
            Tensor::from(&args[1])?,
            &args[2],
            &mut charge,
        ),
        Stats => stats(text(&args[0])?, &args[1], &args[2], &mut charge),
        TableOp => table(text(&args[0])?, &args[1], &args[2], &mut charge),
        BarChart => chart(&args[0], &args[1], &args[2], &mut charge),
        _ => Err("unsupported numeric operation".into()),
    }
}
