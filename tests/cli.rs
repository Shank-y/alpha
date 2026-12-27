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

#[test]
fn cli_model_import_patch_render_and_execute() {
    let temp = Temp::new();
    let source = temp.0.join("program.alpha");
    let model = temp.0.join("program.alm");
    let patch = temp.0.join("program.patch");
    let changed = temp.0.join("changed.alm");
    let english = temp.0.join("changed.alpha");
    let alc = temp.0.join("changed.alc");
    fs::write(&source, "Show product of numbers from 1 to 4").unwrap();
    let (s, m, p, c, e, a) = (
        source.to_str().unwrap(),
        model.to_str().unwrap(),
        patch.to_str().unwrap(),
        changed.to_str().unwrap(),
        english.to_str().unwrap(),
        alc.to_str().unwrap(),
    );
    assert!(cli(&["model", "import", s, m]).status.success());
    assert_eq!(cli(&["model", "run", m]).stdout, b"24\n");
    let fingerprint = cli(&["model", "fingerprint", m]);
    assert!(fingerprint.status.success());
    fs::write(
        p,
        format!(
            "P1 {}\n(= 1 p ($ 12 ($ 13 1 5)))",
            String::from_utf8(fingerprint.stdout).unwrap().trim()
        ),
    )
    .unwrap();
    assert!(cli(&["model", "patch", m, p, c]).status.success());
    assert!(cli(&["model", "render", c, e]).status.success());
    assert_eq!(cli(&["run", e]).stdout, b"120\n");
    assert!(cli(&["model", "build", c, a]).status.success());
    assert_eq!(cli(&["execute", a]).stdout, b"120\n");
    let stale = cli(&["model", "patch", c, p, c]);
    assert!(!stale.status.success());
    assert_eq!(cli(&["model", "run", c]).stdout, b"120\n");
    assert!(!String::from_utf8(cli(&["model", "view", c]).stdout)
        .unwrap()
        .contains("@id"));
}

#[test]
fn cli_catalog_exposes_stable_operation_ids() {
    let result = cli(&["model", "catalog", "--json"]);
    assert!(result.status.success());
    let json = String::from_utf8(result.stdout).unwrap();
    assert!(json.starts_with("{\"model\":\"A1\",\"patch\":\"P1\",\"operations\":["));
    assert!(json.contains("{\"id\":1,\"name\":\"LENGTH\",\"arity\":1"));
    assert!(json.contains("{\"id\":35,\"name\":\"FIND\",\"arity\":2"));
    assert_eq!(json.matches("\"id\":").count(), 85);
    assert!(json.contains("\"host_operations\":["));
}

fn from_stdin(args: &[&str], source: &str) -> Output {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new(env!("CARGO_BIN_EXE_alpha"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn stdin_source_and_runtime_inputs_are_independent() {
    let source = "Show \"Hello\", input()";
    let check = from_stdin(&["check", "-"], source);
    assert!(check.status.success());
    let run = from_stdin(&["run", "-", "--input", "世界"], source);
    assert!(run.status.success());
    assert_eq!(run.stdout, "Hello 世界\n".as_bytes());
    let missing = from_stdin(&["run", "-"], source);
    assert!(!missing.status.success());
    assert!(missing.stdout.is_empty());
    let invalid = from_stdin(&["check", "-"], "Let x is");
    assert!(!invalid.status.success());
    assert!(!invalid.stderr.is_empty());
}

#[test]
fn reorder_example_agrees_across_source_model_and_bytecode() {
    let temp = Temp::new();
    let source = include_str!("../examples/reorder.alpha");
    let model = temp.0.join("plan.alm");
    let binary = temp.0.join("plan.alc");
    let m = model.to_str().unwrap();
    let b = binary.to_str().unwrap();
    let imported = from_stdin(&["model", "import", "-", m], source);
    assert!(imported.status.success(), "{:?}", imported.stderr);
    let built = from_stdin(&["build", "-", b], source);
    assert!(built.status.success(), "{:?}", built.stderr);
    for (stock, target, expected) in [("12", "20", 8), ("20", "20", 0), ("22", "20", 0)] {
        let options = ["--input", stock, "--input", target, "--show-return"];
        for command in [
            vec!["run", "examples/reorder.alpha"],
            vec!["model", "run", m],
            vec!["execute", b],
        ] {
            let result = cli(&[command.as_slice(), &options].concat());
            assert!(result.status.success(), "{:?}", result.stderr);
            let output = format!("Order: {expected}\nReturn: {expected}\n");
            assert_eq!(result.stdout, output.as_bytes());
        }
    }
    for (stock, target) in [("-1", "20"), ("10", "-1"), ("bad", "20")] {
        let args = ["execute", b, "--input", stock, "--input", target];
        let result = cli(&args);
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}

#[test]
fn library_catalog_filters_without_requiring_the_full_catalog() {
    let all = cli(&["model", "catalog", "--json"]);
    assert!(all.status.success());
    let full = String::from_utf8(all.stdout).unwrap();
    assert!(full.contains("\"operations\":[{\"id\":1"));
    assert!(full.contains("\"library_operations\":["));
    assert!(full.contains("\"name\":\"DATA_GROUP_COUNT\""));
    let found = cli(&["model", "catalog", "--search", "group count", "--json"]);
    assert!(found.status.success());
    let found = String::from_utf8(found.stdout).unwrap();
    assert!(found.contains("\"name\":\"DATA_GROUP_COUNT\""));
    assert!(!found.contains("DATA_UNIQUE"));
    assert!(!found.contains("MATH_AVERAGE"));
    let math = cli(&["model", "catalog", "--module", "std/math"]);
    let math = String::from_utf8(math.stdout).unwrap();
    assert!(math.contains("MATH_AVERAGE"));
    assert!(!math.contains("TEXT_REPEAT"));
    let one = cli(&[
        "model",
        "catalog",
        "--inspect",
        "data_group_count",
        "--json",
    ]);
    assert!(one.status.success());
    let one = String::from_utf8(one.stdout).unwrap();
    assert!(one.contains("DATA_GROUP_COUNT"));
    assert!(!one.contains("DATA_COUNT"));
    assert!(cli(&["model", "catalog", "--inspect", "3"])
        .status
        .success());
    assert!(!cli(&["model", "catalog", "--inspect", "MISSING"])
        .status
        .success());
    assert!(!cli(&["model", "catalog", "--search"]).status.success());
    assert!(!cli(&["model", "catalog", "--module", "other"])
        .status
        .success());
}

#[test]
fn input_limits_are_enforced_before_compiling_or_decoding() {
    let temp = Temp::new();
    let path = temp.0.join("oversized.alpha");
    // Includes only comments so source size is the sole reason for rejection.
    fs::write(&path, "#".repeat(1_048_577)).unwrap();
    let source = path.to_str().unwrap();
    for args in [["run", source], ["check", source]] {
        let out = cli(&args);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("1048576 byte input limit"));
    }
    let out = cli(&["ai", "validate", "core", source]);
    assert!(!out.status.success());
    let diagnostic: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(diagnostic["ok"], false);
    assert!(diagnostic.to_string().contains("1048576 byte input limit"));

    let binary = temp.0.join("oversized.alc");
    fs::File::create(&binary)
        .unwrap()
        .set_len(32 * 1024 * 1024 + 1)
        .unwrap();
    let out = cli(&["verify", binary.to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("33554432 byte input limit"));
}

#[cfg(feature = "server")]
#[test]
fn password_hash_never_accepts_truncated_or_multiple_line_input() {
    use std::{io::Write, process::Stdio};
    let hash = |input: &[u8]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_alpha"))
            .args(["server", "hash-password"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    };
    let valid = format!("{}\r\n", "p".repeat(256));
    assert!(hash(valid.as_bytes()).status.success());
    let too_long = format!("{valid}extra");
    let result = hash(too_long.as_bytes());
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("exceeds"));
    let result = hash(b"fictional-password\nsecond-line");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
}
