//! Bounded report output. The trusted route policy selects MIME and filename;
//! an Alpha handler chooses report contents, never filesystem paths or headers.
use super::{mapping, string, Result};
use crate::core::value::Value;
use serde::Deserialize;
use std::fmt::Write;
pub(super) const MAX: usize = 2 * 1024 * 1024;
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Grant {
    format: Format,
    pub filename: String,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    Xlsx,
    Pdf,
    Csv,
    Text,
}
impl Grant {
    pub fn validate(&self) -> Result<()> {
        let ext = match self.format {
            Format::Xlsx => ".xlsx",
            Format::Pdf => ".pdf",
            Format::Csv => ".csv",
            Format::Text => ".txt",
        };
        if self.filename.len() > 80
            || !self.filename.ends_with(ext)
            || self.filename.starts_with('.')
            || !self
                .filename
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        {
            return Err("invalid report filename".into());
        }
        Ok(())
    }
    pub fn mime(&self) -> &'static str {
        match self.format {
            Format::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Format::Pdf => "application/pdf",
            Format::Csv => "text/csv; charset=utf-8",
            Format::Text => "text/plain; charset=utf-8",
        }
    }
    pub fn render(&self, body: &Value) -> Result<Vec<u8>> {
        let bytes = match self.format {
            Format::Xlsx => {
                let m = mapping(body)?;
                if m.len() != 2 {
                    return Err("XLSX report requires sheet and rows".into());
                }
                crate::host_runtime::workbook::encode(
                    string(m.get("sheet").ok_or("missing sheet")?)?,
                    m.get("rows").ok_or("missing rows")?,
                )?
            }
            Format::Pdf => pdf(string(body)?)?,
            Format::Csv => csv(body)?,
            Format::Text => string(body)?.as_bytes().to_vec(),
        };
        if bytes.len() > MAX {
            return Err("report byte limit".into());
        }
        Ok(bytes)
    }
}
fn csv(body: &Value) -> Result<Vec<u8>> {
    let Value::List(rows) = body else {
        return Err("CSV report requires rows".into());
    };
    if rows.len() > 4096 {
        return Err("CSV row limit".into());
    }
    let mut w = csv::Writer::from_writer(Vec::new());
    let mut size = 0usize;
    for r in rows.iter() {
        let Value::List(cells) = r else {
            return Err("CSV requires row lists".into());
        };
        if cells.len() > 128 {
            return Err("CSV column limit".into());
        }
        let mut row = Vec::new();
        for cell in cells.iter() {
            let mut v = match cell {
                Value::Text(s) => s.to_string(),
                Value::Integer(n) => n.to_string(),
                Value::Decimal(n) => n.to_string(),
                Value::Boolean(b) => b.to_string(),
                Value::Nothing => String::new(),
                _ => return Err("CSV scalar required".into()),
            };
            // Spreadsheet formula injection: untrusted text is literal, even after leading whitespace.
            if matches!(cell, Value::Text(_))
                && (v.trim_start().starts_with(['=', '+', '-', '@'])
                    || v.starts_with(['\t', '\r', '\n']))
            {
                v.insert(0, '\'');
            }
            size += v.len() + 4;
            if size > MAX {
                return Err("CSV byte limit".into());
            }
            row.push(v);
        }
        w.write_record(row).map_err(|_| "CSV encoding failed")?;
    }
    w.into_inner().map_err(|_| "CSV output failed".into())
}
// Minimal valid paged, fixed-font ASCII text PDF; not an HTML renderer.
fn pdf(text: &str) -> Result<Vec<u8>> {
    if text.len() > 131072
        || !text
            .bytes()
            .all(|b| matches!(b, b'\n' | b'\r' | b'\t' | 32..=126))
    {
        return Err("PDF text report requires bounded printable ASCII".into());
    }
    let normalized = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "    ");
    let mut lines = Vec::new();
    for line in normalized.split('\n') {
        if line.is_empty() {
            lines.push(String::new());
        } else {
            for chunk in line.as_bytes().chunks(95) {
                lines.push(
                    std::str::from_utf8(chunk)
                        .map_err(|_| "PDF text invalid")?
                        .to_owned(),
                );
            }
        }
    }
    if lines.len() > 2000 {
        return Err("PDF line limit".into());
    }
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        String::new(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_owned(),
    ];
    let mut kids = Vec::new();
    for page in lines.chunks(45) {
        let n = objects.len() + 1;
        kids.push(format!("{n} 0 R"));
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",n+1));
        let mut stream = String::from("BT /F1 10 Tf 36 756 Td 15 TL\n");
        for line in page {
            let escaped = line
                .replace('\\', "\\\\")
                .replace('(', "\\(")
                .replace(')', "\\)");
            writeln!(&mut stream, "({escaped}) Tj T*").map_err(|_| "PDF encoding failed")?;
        }
        stream.push_str("ET\n");
        objects.push(format!(
            "<< /Length {} >>\nstream\n{}endstream",
            stream.len(),
            stream
        ));
    }
    objects[1] = format!(
        "<< /Type /Pages /Count {} /Kids [{}] >>",
        kids.len(),
        kids.join(" ")
    );
    let mut output = String::from("%PDF-1.4\n");
    let mut offsets = vec![0];
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(output.len());
        writeln!(&mut output, "{} 0 obj\n{}\nendobj", i + 1, obj)
            .map_err(|_| "PDF encoding failed")?;
    }
    let xref = output.len();
    writeln!(
        &mut output,
        "xref\n0 {}\n0000000000 65535 f ",
        offsets.len()
    )
    .map_err(|_| "PDF encoding failed")?;
    for offset in offsets.iter().skip(1) {
        writeln!(&mut output, "{offset:010} 00000 n ").map_err(|_| "PDF encoding failed")?;
    }
    writeln!(
        &mut output,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF",
        offsets.len()
    )
    .map_err(|_| "PDF encoding failed")?;
    Ok(output.into_bytes())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pdf_escapes_and_writes_xref() {
        let data = String::from_utf8(pdf("First (line) \\ Second").unwrap()).unwrap();
        assert!(data.starts_with("%PDF-1.4"));
        assert!(data.contains(r"First \(line\) \\ Second"));
        let start = data
            .split("startxref\n")
            .nth(1)
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert!(data[start..].starts_with("xref"));
        assert!(pdf("हिन्दी").is_err());
    }
    #[test]
    fn csv_literal_cells() {
        let v = Value::list(vec![Value::list(vec![
            Value::text("=1+1"),
            Value::Integer(-2),
        ])]);
        assert_eq!(String::from_utf8(csv(&v).unwrap()).unwrap(), "'=1+1,-2\n");
    }
}
