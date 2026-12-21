use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "alpha-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_alpha"))
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn cli_source_and_compiled_execution() {
    let temp = Temp::new();
    let path = temp.0.join("program.alpha");
    let binary = temp.0.join("program.alc");
    fs::write(
        &path,
        "NUMBER N = NUMBER(INPUT())\nPRINT N TIMES 2\nRETURN N + 1",
    )
    .unwrap();
    let source = path.to_str().unwrap();
    let compiled = binary.to_str().unwrap();
    let run = cli(&["run", source, "--input", "7", "--show-return"]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.stdout, b"14\nReturn: 8\n");
    let build = cli(&["build", source, compiled]);
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(cli(&["verify", compiled]).status.success());
    fs::remove_file(&path).unwrap(); // execution must not need source text
    let result = cli(&["execute", compiled, "--input", "10", "--show-return"]);
    assert!(result.status.success());
    assert_eq!(result.stdout, b"20\nReturn: 11\n");
    let ir = cli(&["ir", compiled]);
    assert!(ir.status.success());
    assert!(String::from_utf8_lossy(&ir.stdout).contains("version: 1"));
}
#[test]
fn cli_rejects_bad_bytecode_and_reports_runtime_error() {
    let temp = Temp::new();
    let path = temp.0.join("bad.alc");
    fs::write(&path, b"NOT ALPHA").unwrap();
    let result = cli(&["execute", path.to_str().unwrap()]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("invalid Core IR"));
    let path = temp.0.join("bad.alpha");
    fs::write(&path, "PRINT 1/0").unwrap();
    let result = cli(&["run", path.to_str().unwrap()]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Line 1"));
    assert!(result.stdout.is_empty());
}
