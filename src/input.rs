//! Bounded reads for the CLI and machine-facing validation entry points.
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

pub const TEXT_LIMIT: usize = 1_048_576;
pub const PORTABLE_LIMIT: usize = 32 * 1024 * 1024;
pub const WASM_LIMIT: usize = 4_194_304;

fn read_bounded(reader: impl Read, limit: usize, kind: &str) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take((limit + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{kind} exceeds {limit} byte input limit"),
        ));
    }
    Ok(bytes)
}

pub fn file(path: impl AsRef<Path>, limit: usize, kind: &str) -> io::Result<Vec<u8>> {
    read_bounded(File::open(path)?, limit, kind)
}

fn text(bytes: Vec<u8>) -> io::Result<String> {
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "input must be valid UTF-8"))
}

pub fn text_file(path: impl AsRef<Path>) -> io::Result<String> {
    text(file(path, TEXT_LIMIT, "text input")?)
}

pub fn source(path: &str) -> io::Result<String> {
    if path == "-" {
        text(read_bounded(io::stdin().lock(), TEXT_LIMIT, "text input")?)
    } else {
        text_file(path)
    }
}
