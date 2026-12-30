//! Deterministic, SHA-256-pinned package artifacts. Installation is explicit,
//! create-only, and never executes package code or follows archive paths out
//! of its destination.
use crate::{project::Project, Diagnostic};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};
const MAGIC: &[u8] = b"ALPHA_PACKAGE_1\n";
const MAX_PACKAGE: usize = 6 * 1024 * 1024;
const MAX_FILE: usize = 1_048_576;
fn bad(s: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, s)
}
fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
pub fn sha256(bytes: &[u8]) -> String {
    digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
fn label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}
fn version(s: &str) -> bool {
    label(s)
        && s.split('.').count() == 3
        && s.split('.')
            .all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
}
// The project package version remains numeric; the exact compiler version
// may include a Cargo prerelease. Accept that metadata without weakening
// the pinned-version installation check.
fn compiler_version(s: &str) -> bool {
    version(s)
        || (label(s)
            && s.split_once('-').is_some_and(|(base, pre)| {
                version(base)
                    && pre.split('.').all(|part| {
                        !part.is_empty()
                            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    })
            }))
}
fn path_ok(s: &str) -> bool {
    s.len() <= 256
        && s.split('/').all(|part| {
            if !label(part) || matches!(part, "." | "..") || part.ends_with('.') {
                return false;
            }
            let name = part.split('.').next().unwrap().to_ascii_uppercase();
            !matches!(
                name.as_str(),
                "CON"
                    | "PRN"
                    | "AUX"
                    | "NUL"
                    | "COM1"
                    | "COM2"
                    | "COM3"
                    | "COM4"
                    | "COM5"
                    | "COM6"
                    | "COM7"
                    | "COM8"
                    | "COM9"
                    | "LPT1"
                    | "LPT2"
                    | "LPT3"
                    | "LPT4"
                    | "LPT5"
                    | "LPT6"
                    | "LPT7"
                    | "LPT8"
                    | "LPT9"
            )
        })
}
fn put(out: &mut Vec<u8>, s: &str) -> Result<(), Diagnostic> {
    let len = u16::try_from(s.len()).map_err(|_| bad("package field too long"))?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}
pub struct Package {
    pub name: String,
    pub version: String,
    pub compiler: String,
    pub manifest: String,
    files: BTreeMap<String, String>,
}
impl Package {
    pub fn pack(project: &Path, name: &str, version_text: &str) -> Result<Vec<u8>, Diagnostic> {
        if !label(name) || !version(version_text) {
            return Err(bad(
                "package requires a safe name and numeric major.minor.patch version",
            ));
        }
        let (manifest, files) = Project::open(project)?.package_files()?;
        let compiler = env!("CARGO_PKG_VERSION");
        let mut out = MAGIC.to_vec();
        for s in [name, version_text, compiler, &manifest] {
            put(&mut out, s)?;
        }
        let count = u16::try_from(files.len()).map_err(|_| bad("too many files"))?;
        out.extend_from_slice(&count.to_be_bytes());
        let mut names = BTreeSet::new();
        for (path, source) in files {
            if !path_ok(&path)
                || !names.insert(path.to_ascii_lowercase())
                || source.len() > MAX_FILE
            {
                return Err(bad("unsafe or duplicate package path or size"));
            }
            put(&mut out, &path)?;
            out.extend_from_slice(&(source.len() as u32).to_be_bytes());
            out.extend_from_slice(&digest(source.as_bytes()));
            out.extend_from_slice(source.as_bytes());
        }
        if out.len() > MAX_PACKAGE {
            return Err(bad("package byte limit"));
        }
        Ok(out)
    }
    pub fn open(bytes: &[u8]) -> Result<Self, Diagnostic> {
        if bytes.len() > MAX_PACKAGE || !bytes.starts_with(MAGIC) {
            return Err(bad("invalid package magic or size"));
        }
        struct Cursor<'a> {
            rest: &'a [u8],
        }
        impl<'a> Cursor<'a> {
            fn take(&mut self, n: usize) -> Result<&'a [u8], Diagnostic> {
                if n > self.rest.len() {
                    return Err(bad("truncated package"));
                }
                let (a, b) = self.rest.split_at(n);
                self.rest = b;
                Ok(a)
            }
            fn u16(&mut self) -> Result<usize, Diagnostic> {
                Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()) as usize)
            }
            fn u32(&mut self) -> Result<usize, Diagnostic> {
                Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()) as usize)
            }
            fn string(&mut self) -> Result<String, Diagnostic> {
                let n = self.u16()?;
                Ok(std::str::from_utf8(self.take(n)?)
                    .map_err(|_| bad("invalid package UTF-8"))?
                    .into())
            }
        }
        let mut c = Cursor {
            rest: &bytes[MAGIC.len()..],
        };
        let name = c.string()?;
        let v = c.string()?;
        let compiler = c.string()?;
        let manifest = c.string()?;
        if !label(&name)
            || !version(&v)
            || !compiler_version(&compiler)
            || !path_ok(&manifest)
            || manifest.contains('/')
        {
            return Err(bad("invalid package metadata"));
        }
        let count = c.u16()?;
        if !(3..=130).contains(&count) {
            return Err(bad("package file count limit"));
        }
        let mut files = BTreeMap::new();
        let mut names = BTreeSet::new();
        let mut previous = String::new();
        for _ in 0..count {
            let path = c.string()?;
            if !path_ok(&path) || !names.insert(path.to_ascii_lowercase()) || path <= previous {
                return Err(bad("unsafe, duplicate or unsorted package path"));
            }
            previous = path.clone();
            let n = c.u32()?;
            if n > MAX_FILE {
                return Err(bad("package entry size limit"));
            }
            let expected = c.take(32)?;
            let source = c.take(n)?;
            if digest(source).as_slice() != expected {
                return Err(bad("package entry SHA-256 mismatch"));
            }
            files.insert(
                path,
                std::str::from_utf8(source)
                    .map_err(|_| bad("invalid source UTF-8"))?
                    .into(),
            );
        }
        if !c.rest.is_empty()
            || !files.contains_key(&manifest)
            || !files.contains_key(&format!("{manifest}.lock"))
        {
            return Err(bad("package trailing bytes or missing manifest/lock"));
        }
        // Prefix collisions would make a file masquerade as a directory.
        for path in files.keys() {
            let mut prefix = String::new();
            let parts: Vec<_> = path.split('/').collect();
            for (i, part) in parts.iter().enumerate().take(parts.len() - 1) {
                if i > 0 {
                    prefix.push('/');
                }
                prefix.push_str(part);
                if names.contains(&prefix.to_ascii_lowercase()) {
                    return Err(bad("package file and directory collision"));
                }
            }
        }
        Ok(Self {
            name,
            version: v,
            compiler,
            manifest,
            files,
        })
    }
    pub fn verify(bytes: &[u8], pin: &str) -> Result<Self, Diagnostic> {
        if pin.len() != 64
            || !pin.bytes().all(|b| b.is_ascii_hexdigit())
            || sha256(bytes) != pin.to_ascii_lowercase()
        {
            return Err(bad("package SHA-256 pin mismatch"));
        }
        Self::open(bytes)
    }
    pub fn info(&self, bytes: &[u8]) -> serde_json::Value {
        serde_json::json!({"format":"ALPHA_PACKAGE_1","name":self.name,"version":self.version,"compiler":self.compiler,"manifest":self.manifest,"sha256":sha256(bytes),"files":self.files.iter().map(|(p,s)|serde_json::json!({"path":p,"sha256":sha256(s.as_bytes()),"bytes":s.len()})).collect::<Vec<_>>()})
    }
    pub fn install(&self, destination: &Path) -> Result<(), Diagnostic> {
        if self.compiler != env!("CARGO_PKG_VERSION") {
            return Err(bad("pinned compiler version mismatch"));
        }
        fs::create_dir(destination).map_err(|_| bad("installation destination must be new"))?;
        let result = (|| {
            for (name, source) in &self.files {
                let path = destination.join(name);
                let parent = path
                    .parent()
                    .ok_or_else(|| bad("invalid package destination"))?;
                fs::create_dir_all(parent).map_err(|_| bad("package directory create failed"))?;
                let mut f = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .map_err(|_| bad("package file create failed"))?;
                f.write_all(source.as_bytes())
                    .map_err(|_| bad("package write failed"))?;
            }
            let project = Project::open(&destination.join(&self.manifest))?;
            project.check()?;
            let (_, declared) = project.package_files()?;
            if declared != self.files {
                return Err(bad("package contains undeclared files"));
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(destination);
        }
        result
    }
}
pub fn read(path: &Path) -> Result<Vec<u8>, Diagnostic> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take((MAX_PACKAGE + 1) as u64).read_to_end(&mut bytes))
        .map_err(|_| bad("cannot open package"))?;
    if bytes.len() > MAX_PACKAGE {
        return Err(bad("package size limit"));
    }
    Ok(bytes)
}
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Diagnostic> {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|_| bad("output must be new"))?;
    if file.write_all(bytes).is_err() {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(bad("output write failed"));
    }
    Ok(())
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn compiler_prerelease_metadata_is_exact_and_safe() {
        assert!(compiler_version("0.16.0-beta.1"));
        assert!(compiler_version("0.15.0"));
        assert!(!compiler_version("0.16.0-../beta"));
        assert!(!compiler_version("0.16.0-"));
        assert!(!compiler_version("0.16.0-beta..1"));
        assert!(!version("1.0.0-beta.1"));
    }
}
