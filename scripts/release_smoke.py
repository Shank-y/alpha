"""Install and exercise the exact ZIP from a fresh location without Cargo or repo files."""
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile
import zipfile


def run(*args, cwd):
    return subprocess.check_output([str(v) for v in args], cwd=cwd, text=True).strip()


def rejected(*args, cwd):
    result = subprocess.run([str(v) for v in args], cwd=cwd, capture_output=True, text=True)
    assert result.returncode != 0, (args, result.stdout)
    return result


def newcomer(binary, cwd):
    """Fresh CLI client: recover contracts using only the live guide and bounded search."""
    def reply(*args):
        return json.loads(run(binary, *args, cwd=cwd))

    # Human: first program written from the public quickstart.
    source = cwd / "first.alpha"
    source.write_text('Program "First calculation"\nShow integer(input()) times 2\n',
                      encoding="utf-8")
    run(binary, "check", source, cwd=cwd)
    assert run(binary, "run", source, "--input", "21", cwd=cwd) == "42"
    model = cwd / "first.alm"
    run(binary, "model", "import", source, model, cwd=cwd)
    assert run(binary, "model", "run", model, "--input", "21", cwd=cwd) == "42"

    # AI client: no copied full catalog or source internals. Read the guide,
    # its actual compact example, then find the exact contract by intent.
    guide = reply("ai", "guide")
    example = cwd / "guide.alm"
    example.write_text(guide["compact_example"], encoding="utf-8")
    assert run(binary, "model", "run", example, cwd=cwd) == "5"
    assert guide["root"] == "ALPHA"
    results = reply("ai", "search", "calculator", "--limit", "4")["results"]
    assert 0 < len(results) <= 4
    address = next(x["id"] for x in results if x["name"] == "Basic calculator")
    contract = reply("ai", "inspect", address)
    module = reply("module", "inspect", contract["id"])
    assert module["requirements"] == []
    assert "operation" in module["default_config"] and module["status"] == "ready"
    app = cwd / "newcomer-calculator.alpha"
    run(binary, "module", "create", module["id"], app, "--title",
        "Newcomer calculator", "--theme", "dark", cwd=cwd)
    assert reply("ai", "validate", "core", app)["executed"] is False
    run(binary, "app", "check", "core", app, cwd=cwd)

    # Unknown operations produce actionable, nonexecuting diagnostics.
    source = cwd / "repair.alpha"
    source.write_text("Show invented_operation(2)\n", encoding="utf-8")
    error = json.loads(rejected(binary, "ai", "validate", "core", source,
                                cwd=cwd).stdout)
    assert error["ok"] is False
    assert error["diagnostic"]["code"] == "UNKNOWN_OPERATION"
    assert error["diagnostic"]["line"] == 1
    results = reply("ai", "search", "sum", "--limit", "4")["results"]
    found = next(x["id"] for x in results if x["id"] == "CORE.MATH.SUM")
    operation = reply("ai", "inspect", found)
    source.write_text(f'Show {operation["name"]}([2, 3])\n', encoding="utf-8")
    assert reply("ai", "validate", "core", source)["ok"] is True
    assert run(binary, "run", source, cwd=cwd) == "5"


def main():
    archive, installer = map(lambda s: pathlib.Path(s).resolve(), sys.argv[1:3])
    pin, expected_target = sys.argv[3:5]
    with tempfile.TemporaryDirectory(prefix="alpha-archive-smoke-") as temp:
        root = pathlib.Path(temp)
        installed = root / "installed"
        bad = root / "bad"
        rejected(sys.executable, installer, archive, "0" * 64, bad, cwd=root)
        assert not bad.exists()
        occupied = root / "occupied"
        occupied.mkdir()
        (occupied / "unchanged.txt").write_text("keep", encoding="utf-8")
        rejected(sys.executable, installer, archive, pin, occupied, cwd=root)
        assert (occupied / "unchanged.txt").read_text(encoding="utf-8") == "keep"
        assert list(occupied.iterdir()) == [occupied / "unchanged.txt"]
        with zipfile.ZipFile(archive) as source, zipfile.ZipFile(root / "tampered.zip", "x") as changed:
            for item in source.infolist():
                data = source.read(item)
                if item.filename == "factorial.alpha":
                    data += b"\n# altered\n"
                changed.writestr(item, data)
        altered = root / "tampered.zip"
        rejected(sys.executable, installer, altered, hashlib.sha256(altered.read_bytes()).hexdigest(), bad, cwd=root)
        assert not bad.exists()

        run(sys.executable, installer, archive, pin, installed, cwd=root)
        manifest = json.loads((installed / "release-info.json").read_text(encoding="utf-8"))
        assert manifest["format"] == "alpha-release-preview-2"
        assert manifest["target"] == expected_target
        assert manifest["source_dirty"] is False
        assert manifest["version"] == "0.16.0-beta.1"
        assert json.loads((installed / "dependencies.json").read_text(encoding="utf-8"))
        binary = installed / ("alpha.exe" if sys.platform == "win32" else "alpha")
        assert run(binary, "--version", cwd=root) == manifest["compiler"]
        assert run(binary, "run", installed / "factorial.alpha", cwd=root) == "720"
        assert run(binary, "model", "run", installed / "factorial.alm", cwd=root) == "720"
        assert run(binary, "execute", installed / "factorial.alc", cwd=root) == "720"
        assert "MODULE.CALCULATOR" in run(binary, "module", "search", "calculator", cwd=root)
        run(binary, "module", "create", "hello-world", root / "hello.alpha", cwd=root)
        assert run(binary, "run", root / "hello.alpha", cwd=root) == "Hello World"
        run(binary, "module", "create", "calculator", root / "calculator.alpha", "--title", "Archive calculator", cwd=root)
        run(binary, "app", "check", "core", root / "calculator.alpha", cwd=root)
        run(binary, "app", "build", "core", root / "calculator.alpha", installed / "alpha_lang.wasm",
            root / "calculator.html", cwd=root)
        assert 'id="alpha-wasm"' in (root / "calculator.html").read_text(encoding="utf-8")
        run(binary, "package", "install", installed / "example.alp",
            manifest["files"]["example.alp"]["sha256"], root / "project", cwd=root)
        result = run(binary, "project", "test", root / "project" / "alpha.project", cwd=root)
        assert "tests passed" in result
        assert run(binary, "project", "run", root / "project" / "alpha.project", cwd=root) == "70"
        newcomer(binary, root)
        print(f"Verified {manifest['compiler']} on {manifest['target']}: pinned archive, no-clobber, "
              "tamper rejection, source/compact/portable, modules, Wasm app, package tests and independent newcomer workflow")


if __name__ == "__main__":
    main()
