//! Local, explicitly declared project sources. No registry, network or shell execution.
use crate::{
    core::{self, ast::Program, model::Document},
    Diagnostic,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_FILE: usize = 1_048_576;
const MAX_TOTAL: usize = 4 * MAX_FILE;
const MAX_FILES: usize = 128;
fn bad(message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, message)
}
fn checked_path(root: &Path, path: &str) -> Result<PathBuf, Diagnostic> {
    if path.is_empty()
        || path.len() > 256
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-'))
    {
        return Err(bad("invalid project-relative path"));
    }
    let mut out = root.to_owned();
    for segment in path.split('/') {
        if segment.is_empty() || matches!(segment, "." | "..") {
            return Err(bad("absolute or traversing project path"));
        }
        out.push(segment);
        let meta =
            fs::symlink_metadata(&out).map_err(|e| bad(format!("project path {path}: {e}")))?;
        if meta.file_type().is_symlink() {
            return Err(bad("project symlinks are not allowed"));
        }
    }
    let canonical = out.canonicalize().map_err(|e| bad(e.to_string()))?;
    if !canonical.starts_with(root) || !canonical.is_file() {
        return Err(bad(
            "project source must be a regular file below project root",
        ));
    }
    Ok(canonical)
}
fn read_bounded(path: &Path) -> Result<String, Diagnostic> {
    let mut s = String::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_FILE as u64 + 1).read_to_string(&mut s))
        .map_err(|e| bad(format!("{}: {e}", path.display())))?;
    if s.len() > MAX_FILE {
        return Err(bad("project input exceeds 1 MiB"));
    }
    Ok(s)
}
fn name_valid(name: &str) -> bool {
    name.strip_prefix("local/").is_some_and(|n| {
        !n.is_empty()
            && n.split('/').all(|s| {
                !s.is_empty()
                    && s.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-')
                    })
            })
    })
}
// FNV-1a is an offline change detector, not a cryptographic signature. The project root must be trusted.
fn fingerprint(s: &str) -> String {
    let h = s.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("{h:016x}")
}
const HIDDEN_PREFIX: &str = "ALPHA_PRIVATE_";
fn rewrite_expr(
    e: &mut core::ast::Expr,
    names: &BTreeMap<String, String>,
) -> Result<(), Diagnostic> {
    use core::ast::ExprKind::*;
    match &mut e.kind {
        Call(name, args) => {
            if name.starts_with(HIDDEN_PREFIX) {
                return Err(bad("reserved project private function name"));
            }
            if let Some(new) = names.get(name) {
                *name = new.clone();
            }
            for arg in args {
                rewrite_expr(arg, names)?;
            }
        }
        List(items) => {
            for e in items {
                rewrite_expr(e, names)?;
            }
        }
        Map(items) => {
            for (k, v) in items {
                rewrite_expr(k, names)?;
                rewrite_expr(v, names)?;
            }
        }
        Unary(_, e) => rewrite_expr(e, names)?,
        Binary(_, a, b) | Index(a, b) => {
            rewrite_expr(a, names)?;
            rewrite_expr(b, names)?;
        }
        Literal(_) | Name(_) => {}
    }
    Ok(())
}
fn rewrite_body(
    body: &mut [core::ast::Stmt],
    names: &BTreeMap<String, String>,
) -> Result<(), Diagnostic> {
    use core::ast::StmtKind::*;
    for stmt in body {
        match &mut stmt.kind {
            Declare { value, .. }
            | Assign { value, .. }
            | Update { value, .. }
            | Evaluate(value)
            | Fail(value) => rewrite_expr(value, names)?,
            SetPath { path, value, .. } => {
                for e in path {
                    rewrite_expr(e, names)?;
                }
                rewrite_expr(value, names)?;
            }
            Print(items) => {
                for e in items {
                    rewrite_expr(e, names)?;
                }
            }
            Assert { condition, message } => {
                rewrite_expr(condition, names)?;
                if let Some(e) = message {
                    rewrite_expr(e, names)?;
                }
            }
            If {
                condition,
                then_body,
                else_body,
            } => {
                rewrite_expr(condition, names)?;
                rewrite_body(then_body, names)?;
                rewrite_body(else_body, names)?;
            }
            Choose {
                value,
                cases,
                otherwise,
            } => {
                rewrite_expr(value, names)?;
                for (e, b) in cases {
                    rewrite_expr(e, names)?;
                    rewrite_body(b, names)?;
                }
                rewrite_body(otherwise, names)?;
            }
            While { condition, body } => {
                rewrite_expr(condition, names)?;
                rewrite_body(body, names)?;
            }
            Repeat { count, body } => {
                rewrite_expr(count, names)?;
                rewrite_body(body, names)?;
            }
            ForEach { items, body, .. } => {
                rewrite_expr(items, names)?;
                rewrite_body(body, names)?;
            }
            Return(e) => {
                if let Some(e) = e {
                    rewrite_expr(e, names)?;
                }
            }
            Break | Continue => {}
        }
    }
    Ok(())
}
fn rewrite_module(p: &mut Program, prefix: Option<&str>) -> Result<(), Diagnostic> {
    let mut names = BTreeMap::new();
    for f in &p.functions {
        if f.name.starts_with(HIDDEN_PREFIX) {
            return Err(bad("reserved project private function name"));
        }
        if let Some(prefix) = prefix {
            if f.name.starts_with("PRIVATE_") {
                names.insert(f.name.clone(), format!("{HIDDEN_PREFIX}{prefix}{}", f.name));
            } else if !f.name.starts_with(prefix) {
                return Err(bad(format!(
                    "public module function requires prefix {prefix} or PRIVATE_"
                )));
            }
        }
    }
    for f in &mut p.functions {
        if let Some(name) = names.get(&f.name) {
            f.name = name.clone();
        }
        rewrite_body(&mut f.body, &names)?;
    }
    rewrite_body(&mut p.body, &names)?;
    Ok(())
}
pub struct Project {
    root: PathBuf,
    manifest: String,
    manifest_name: String,
    entry: String,
    modules: BTreeMap<String, String>,
    tests: Vec<String>,
    sources: BTreeMap<String, String>,
}
impl Project {
    /// Only files named explicitly by a caller-selected manifest are read.
    pub fn open(manifest: &Path) -> Result<Self, Diagnostic> {
        let manifest_name = manifest
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| bad("invalid manifest name"))?
            .to_owned();
        let root = manifest
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|e| bad(e.to_string()))?;
        let manifest = read_bounded(&checked_path(&root, &manifest_name)?)?;
        let mut lines = manifest
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        if lines.next() != Some("ALPHA_PROJECT 1") {
            return Err(bad("expected ALPHA_PROJECT 1 header"));
        }
        let mut entry = None;
        let mut modules = BTreeMap::new();
        let mut tests = Vec::new();
        for line in lines {
            let parts = line.split_whitespace().collect::<Vec<_>>();
            match parts.as_slice() {
                ["entry", path] if entry.is_none() => entry = Some((*path).to_owned()),
                ["module", name, path] if name_valid(name) => {
                    if modules
                        .insert((*name).to_owned(), (*path).to_owned())
                        .is_some()
                    {
                        return Err(bad("duplicate project module"));
                    }
                }
                ["test", path] => tests.push((*path).to_owned()),
                _ => return Err(bad(format!("invalid project declaration: {line}"))),
            }
            if modules.len() + tests.len() + 1 > MAX_FILES {
                return Err(bad("too many project sources"));
            }
        }
        let entry = entry.ok_or_else(|| bad("project entry required"))?;
        let mut sources = BTreeMap::new();
        let mut total = manifest.len();
        let mut real_paths = BTreeSet::new();
        for path in std::iter::once(&entry)
            .chain(modules.values())
            .chain(&tests)
        {
            let actual = checked_path(&root, path)?;
            if !path.ends_with(".alpha")
                || actual == root.join(&manifest_name)
                || !real_paths.insert(actual.clone())
            {
                return Err(bad("duplicate or invalid .alpha source path"));
            }
            let s = read_bounded(&actual)?;
            total += s.len();
            if total > MAX_TOTAL {
                return Err(bad("project exceeds total source size"));
            }
            sources.insert(path.clone(), s);
        }
        Ok(Self {
            root,
            manifest,
            manifest_name,
            entry,
            modules,
            tests,
            sources,
        })
    }
    pub fn lock_text(&self) -> String {
        let mut s = format!(
            "ALPHA_LOCK 1\ncompiler {}\nmanifest {} {}\n",
            env!("CARGO_PKG_VERSION"),
            self.manifest_name,
            fingerprint(&self.manifest)
        );
        for (path, source) in &self.sources {
            s.push_str(&format!("source {path} {}\n", fingerprint(source)));
        }
        for module in core::library::MODULES {
            s.push_str(&format!(
                "builtin {} {} {}\n",
                module.name,
                module.version,
                fingerprint(module.source)
            ));
        }
        s
    }
    /// Return only declared, locked source files and the reviewed manifest/lock.
    pub fn package_files(&self) -> Result<(String, BTreeMap<String, String>), Diagnostic> {
        self.check()?;
        let mut files = self.sources.clone();
        files.insert(self.manifest_name.clone(), self.manifest.clone());
        files.insert(self.lock_name(), self.lock_text());
        Ok((self.manifest_name.clone(), files))
    }
    fn lock_name(&self) -> String {
        format!("{}.lock", self.manifest_name)
    }
    /// Never clobber an existing lock: callers must explicitly move it before re-locking.
    pub fn create_lock(&self) -> Result<(), Diagnostic> {
        self.check_all()?;
        let path = self.root.join(self.lock_name());
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| bad(format!("cannot create lock: {e}")))?;
        file.write_all(self.lock_text().as_bytes())
            .map_err(|e| bad(e.to_string()))
    }
    pub fn verify_lock(&self) -> Result<(), Diagnostic> {
        let lock = read_bounded(&checked_path(&self.root, &self.lock_name())?)?;
        if lock != self.lock_text() {
            return Err(bad(
                "stale project lock; review source changes and create a new lock",
            ));
        }
        Ok(())
    }
    fn load(&self, path: &str) -> Result<Program, Diagnostic> {
        core::parse(
            self.sources
                .get(path)
                .ok_or_else(|| bad("undeclared project source"))?,
        )
        .map_err(|e| bad(format!("{path}: {e}")))
    }
    fn linked(&self, path: &str) -> Result<Program, Diagnostic> {
        let mut program = self.load(path)?;
        rewrite_module(&mut program, None)?;
        let mut done = BTreeSet::new();
        let mut visiting = BTreeSet::new();
        let mut standard = BTreeMap::new();
        let mut direct = BTreeSet::new();
        let imports = std::mem::take(&mut program.imports);
        for import in imports {
            if !direct.insert(import.module.clone()) {
                return Err(bad("duplicate import"));
            }
            self.visit(
                &import.module,
                &mut done,
                &mut visiting,
                &mut standard,
                &mut program,
                0,
            )?;
        }
        program.imports = standard.into_values().collect();
        Ok(program)
    }
    fn visit(
        &self,
        name: &str,
        done: &mut BTreeSet<String>,
        visiting: &mut BTreeSet<String>,
        standard: &mut BTreeMap<String, core::ast::Import>,
        program: &mut Program,
        depth: usize,
    ) -> Result<(), Diagnostic> {
        if depth > 32 {
            return Err(bad("project import depth exceeded"));
        }
        if done.contains(name) {
            return Ok(());
        }
        if core::library::MODULES.iter().any(|m| m.name == name) {
            standard.insert(
                name.to_owned(),
                core::ast::Import {
                    module: name.to_owned(),
                    line: 1,
                },
            );
            done.insert(name.to_owned());
            return Ok(());
        }
        let path = self
            .modules
            .get(name)
            .ok_or_else(|| bad(format!("unknown or undeclared project module {name}")))?;
        if !visiting.insert(name.to_owned()) {
            return Err(bad(format!("cyclic project module {name}")));
        }
        let mut p = self.load(path)?;
        if !p.body.is_empty() || p.functions.is_empty() {
            return Err(bad(format!(
                "project module {name} must contain only imports and functions"
            )));
        }
        let mut direct = BTreeSet::new();
        for import in std::mem::take(&mut p.imports) {
            if !direct.insert(import.module.clone()) {
                return Err(bad(format!("duplicate import in {name}")));
            }
            self.visit(&import.module, done, visiting, standard, program, depth + 1)?;
        }
        // Flat explicit module namespace, consistent with bundled libraries. A module
        // local/foo/bar exports FOO_BAR_*; collisions are checked by the compiler.
        let prefix = name
            .strip_prefix("local/")
            .unwrap()
            .replace(['/', '-'], "_")
            .to_ascii_uppercase()
            + "_";
        rewrite_module(&mut p, Some(&prefix))?;
        if program.functions.len() + p.functions.len() > 1024 {
            return Err(bad("too many linked project functions"));
        }
        program.functions.extend(p.functions);
        visiting.remove(name);
        done.insert(name.to_owned());
        Ok(())
    }
    pub fn compile(&self) -> Result<core::ir::Program, Diagnostic> {
        self.verify_lock()?;
        core::compile_program(&self.linked(&self.entry)?)
    }
    pub fn document(&self) -> Result<Document, Diagnostic> {
        self.verify_lock()?;
        Document::from_program(self.linked(&self.entry)?)
    }
    fn check_all(&self) -> Result<(), Diagnostic> {
        core::compile_program(&self.linked(&self.entry)?)?;
        for name in self.modules.keys() {
            let mut p = core::parse("Show 1")?;
            let mut standard = BTreeMap::new();
            self.visit(
                name,
                &mut BTreeSet::new(),
                &mut BTreeSet::new(),
                &mut standard,
                &mut p,
                0,
            )?;
            p.imports = standard.into_values().collect();
            core::compile_program(&p)?;
        }
        for path in &self.tests {
            core::compile_program(&self.linked(path)?)?;
        }
        Ok(())
    }
    pub fn check(&self) -> Result<(), Diagnostic> {
        self.verify_lock()?;
        self.check_all()
    }
    /// All tests run offline, with ordinary VM limits and no host grants.
    pub fn test(&self) -> Result<Vec<(String, core::Execution)>, Diagnostic> {
        self.verify_lock()?;
        let mut results = Vec::new();
        for path in &self.tests {
            let p = core::compile_program(&self.linked(path)?)?;
            let result = core::execute(&p, &[], core::Limits::default())
                .map_err(|e| bad(format!("{path}: {e}")))?;
            results.push((path.clone(), result));
        }
        Ok(results)
    }
}
