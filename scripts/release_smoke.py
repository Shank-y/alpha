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
        print(f"Verified {manifest['compiler']} on {manifest['target']}: pinned archive, no-clobber, "
              "tamper rejection, source/compact/portable, modules, Wasm app and package tests")


if __name__ == "__main__":
    main()
