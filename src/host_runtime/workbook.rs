//! Bounded spreadsheet cell I/O. Workbook formulas stay literal data; no
//! macro, formula evaluation, external links, or unrestricted file selection.
use super::{list, map, Result, MAX_BYTES};
use crate::core::value::Value;
use calamine::{Data, Reader, Xlsx};
use quick_xml::{events::Event, Reader as XmlReader};
use rust_xlsxwriter::Workbook;
use std::{
    fs::{File, OpenOptions},
    io::{Cursor, Read, Write},
    path::Path,
};
const MAX_COMPRESSED: usize = 16 * 1024 * 1024;
const MAX_EXPANDED: u64 = 32 * 1024 * 1024;
fn coordinate(s: &str) -> bool {
    let s = s.trim_start_matches('$');
    let letters = s.bytes().take_while(|b| b.is_ascii_uppercase()).count();
    if letters == 0 || letters > 3 {
        return false;
    }
    let col = s[..letters]
        .bytes()
        .fold(0usize, |n, b| n * 26 + usize::from(b - b'A' + 1));
    let row = s[letters..].trim_start_matches('$').parse::<usize>().ok();
    col <= 128 && row.is_some_and(|n| (1..=4096).contains(&n))
}
fn check_sheet(xml: &[u8]) -> Result<()> {
    let mut reader = XmlReader::from_reader(xml);
    let mut cells = 0usize;
    let mut shared_strings = 0usize;
    loop {
        match reader.read_event().map_err(|_| "invalid worksheet XML")? {
            Event::Start(e) | Event::Empty(e) => {
                let name = e.local_name();
                if name.as_ref() == "si" {
                    shared_strings += 1;
                    if shared_strings > 524288 {
                        return Err("shared string limit".into());
                    }
                }
                if name.as_ref() == "c" {
                    cells += 1;
                    if cells > 524288 {
                        return Err("worksheet cell limit".into());
                    }
                }
                if name.as_ref() == "sst" {
                    for a in e.attributes() {
                        let a = a.map_err(|_| "invalid shared string attribute")?;
                        if matches!(a.key.local_name().as_ref(), "count" | "uniqueCount") {
                            let n = a
                                .value
                                .parse::<usize>()
                                .map_err(|_| "invalid shared string count")?;
                            if n > 524288 {
                                return Err("shared string count limit".into());
                            }
                        }
                    }
                }
                if matches!(name.as_ref(), "c" | "row" | "dimension") {
                    for a in e.attributes() {
                        let a = a.map_err(|_| "invalid worksheet attribute")?;
                        let key = a.key.local_name();
                        if key.as_ref() == "r" || key.as_ref() == "ref" {
                            let v = a.value.as_ref();
                            if name.as_ref() == "row" {
                                if !v
                                    .parse::<usize>()
                                    .ok()
                                    .is_some_and(|n| (1..=4096).contains(&n))
                                {
                                    return Err("worksheet row limit".into());
                                }
                            } else if !v.split(':').all(coordinate) {
                                return Err("worksheet coordinate limit".into());
                            }
                        }
                    }
                }
            }
            Event::DocType(_) => return Err("worksheet DTD is denied".into()),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(())
}
fn checked_workbook(path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)
        .map_err(|_| "workbook unavailable")?
        .take((MAX_COMPRESSED + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|_| "workbook unavailable")?;
    if data.len() > MAX_COMPRESSED {
        return Err("workbook compressed size limit".into());
    }
    let mut archive =
        zip::ZipArchive::new(Cursor::new(&data)).map_err(|_| "invalid XLSX container")?;
    if archive.len() > 256 {
        return Err("workbook file count limit".into());
    }
    let mut total = 0u64;
    let mut names = std::collections::BTreeSet::new();
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|_| "workbook item unavailable")?;
        let name = file
            .name()
            .map_err(|_| "invalid workbook entry name")?
            .into_owned();
        let lower = name.to_ascii_lowercase();
        if file.enclosed_name().is_none()
            || file.is_symlink()
            || file.encrypted()
            || name.len() > 256
            || name.contains('\\')
            || !names.insert(lower.clone())
            || lower.contains("vbaproject")
            || lower.starts_with("xl/externallinks/")
        {
            return Err("unsafe workbook item".into());
        }
        let declared = file.size();
        total = total
            .checked_add(declared)
            .filter(|n| *n <= MAX_EXPANDED)
            .ok_or("workbook expansion limit")?;
        if declared > 16 * 1024 * 1024 {
            return Err("workbook entry limit".into());
        }
        let mut bytes = Vec::new();
        file.by_ref()
            .take(declared + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "workbook item read failed")?;
        if bytes.len() as u64 != declared {
            return Err("workbook declared size mismatch".into());
        }
        if lower.ends_with(".xml") {
            check_sheet(&bytes)?;
        }
    }
    drop(archive);
    Ok(data)
}
fn cell(v: &Data) -> Result<Value> {
    Ok(match v {
        Data::Empty => Value::Nothing,
        Data::Int(n) => Value::Integer(*n),
        Data::Float(n) if n.is_finite() => Value::Decimal(*n),
        Data::Float(_) => return Err("nonfinite spreadsheet cell".into()),
        Data::Bool(b) => Value::Boolean(*b),
        Data::String(s) => Value::text(s.as_str()),
        _ => Value::text(v.to_string()),
    })
}
pub(super) fn read(path: &Path, sheet: &str, region: &Value) -> Result<Value> {
    if sheet.is_empty() || sheet.len() > 31 {
        return Err("invalid worksheet name".into());
    }
    let Value::Map(m) = region else {
        return Err("XLSX range MAP required".into());
    };
    let field = |k: &str| match m.get(k) {
        Some(Value::Integer(n)) => usize::try_from(*n).map_err(|_| "invalid range index"),
        _ => Err("missing XLSX range INTEGER"),
    };
    if m.len() != 4 {
        return Err("XLSX range needs row,col,rows,columns".into());
    }
    let (row, col, rows, columns) = (
        field("row")?,
        field("col")?,
        field("rows")?,
        field("columns")?,
    );
    if rows == 0
        || columns == 0
        || row.checked_add(rows).is_none_or(|n| n > 4096)
        || col.checked_add(columns).is_none_or(|n| n > 128)
        || rows * columns > 4096
    {
        return Err("XLSX requested range limit".into());
    }
    let bytes = checked_workbook(path)?;
    let mut workbook: Xlsx<_> =
        calamine::open_workbook_from_rs(Cursor::new(bytes)).map_err(|_| "invalid XLSX workbook")?;
    let range = workbook
        .worksheet_range(sheet)
        .map_err(|_| "worksheet unavailable")?;
    let formulas = workbook
        .worksheet_formula(sheet)
        .map_err(|_| "worksheet formulas unavailable")?;
    let mut out = Vec::new();
    let mut bytes = 0usize;
    for r in row..row + rows {
        let mut cells = Vec::new();
        for c in col..col + columns {
            let pos = (r as u32, c as u32);
            let v = if let Some(f) = formulas.get_value(pos).filter(|s| !s.is_empty()) {
                Value::text(format!("={f}"))
            } else if let Some(v) = range.get_value(pos) {
                cell(v)?
            } else {
                Value::Nothing
            };
            bytes += match &v {
                Value::Text(s) => s.len(),
                _ => 16,
            };
            if bytes > MAX_BYTES {
                return Err("XLSX result byte limit".into());
            }
            cells.push(v);
        }
        out.push(Value::list(cells));
    }
    Ok(map([
        ("sheet", Value::text(sheet)),
        ("rows", Value::list(out)),
    ]))
}
pub(crate) fn encode(sheet: &str, rows: &Value) -> Result<Vec<u8>> {
    let rows = list(rows)?;
    if rows.len() > 4096 {
        return Err("XLSX row limit".into());
    }
    let mut book = Workbook::new();
    let ws = book.add_worksheet();
    ws.set_name(sheet).map_err(|_| "invalid worksheet name")?;
    let mut count = 0usize;
    let mut text_bytes = 0usize;
    for (r, row) in rows.iter().enumerate() {
        let row = list(row)?;
        if row.len() > 128 {
            return Err("XLSX column limit".into());
        }
        for (c, v) in row.iter().enumerate() {
            count += 1;
            if count > 32768 {
                return Err("XLSX output cell limit".into());
            }
            let (r, c) = (r as u32, c as u16);
            match v {
                Value::Nothing => continue,
                Value::Integer(n) if n.unsigned_abs() <= 999_999_999_999_999 => {
                    ws.write_number(r, c, *n as f64)
                        .map_err(|_| "XLSX write failed")?;
                }
                Value::Integer(n) => {
                    ws.write_string(r, c, n.to_string())
                        .map_err(|_| "XLSX write failed")?;
                }
                Value::Decimal(n) if n.is_finite() => {
                    ws.write_number(r, c, *n).map_err(|_| "XLSX write failed")?;
                }
                Value::Boolean(b) => {
                    ws.write_boolean(r, c, *b)
                        .map_err(|_| "XLSX write failed")?;
                }
                Value::Text(s) => {
                    text_bytes += s.len();
                    if text_bytes > MAX_BYTES {
                        return Err("XLSX output text limit".into());
                    }
                    ws.write_string(r, c, s.as_ref())
                        .map_err(|_| "XLSX write failed")?;
                }
                _ => return Err("XLSX cells require scalar values".into()),
            }
        }
    }
    let bytes = book.save_to_buffer().map_err(|_| "XLSX encode failed")?;
    if bytes.len() > MAX_COMPRESSED {
        return Err("XLSX output byte limit".into());
    }
    Ok(bytes)
}
pub(super) fn write(path: &Path, sheet: &str, rows: &Value) -> Result<Value> {
    let bytes = encode(sheet, rows)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| "XLSX output file create failed")?;
    if file.write_all(&bytes).is_err() || file.sync_all().is_err() {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err("XLSX output write failed".into());
    }
    Ok(Value::Integer(bytes.len() as i64))
}

#[cfg(test)]
mod safety_tests {
    use super::*;
    use zip::{write::SimpleFileOptions, ZipWriter};

    #[test]
    fn workbook_preflight_rejects_links_and_ambiguous_entries() {
        for (case, names) in [
            ("duplicate", vec!["xl/sheet.xml", "XL/SHEET.XML"]),
            ("external", vec!["XL/ExternalLinks/link.xml"]),
            ("symlink", vec![]),
        ] {
            let path = std::env::temp_dir().join(format!(
                "alpha-beta-workbook-{}-{case}.xlsx",
                std::process::id()
            ));
            let mut writer = ZipWriter::new(File::create(&path).unwrap());
            if case == "symlink" {
                writer
                    .add_symlink(
                        "xl/sheet.xml",
                        "local-sheet.xml",
                        SimpleFileOptions::default(),
                    )
                    .unwrap();
            }
            for name in names {
                writer
                    .start_file(name, SimpleFileOptions::default())
                    .unwrap();
                writer.write_all(b"<worksheet/>").unwrap();
            }
            writer.finish().unwrap();
            let result = checked_workbook(&path);
            std::fs::remove_file(&path).unwrap();
            assert!(
                result.unwrap_err().contains("unsafe workbook item"),
                "{case}"
            );
        }
    }
}
