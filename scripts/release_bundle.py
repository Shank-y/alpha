"""Build a deterministic ZIP of a pinned native Alpha beta and matching Wasm.

No release is published by this script. The caller provides the built assets.
"""
import argparse
import hashlib
import json
import pathlib
import subprocess
import tempfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
LIMIT = 128 * 1024 * 1024


def read(path, limit=LIMIT):
    with path.open("rb") as f:
        data = f.read(limit + 1)
    if len(data) > limit:
        raise ValueError(f"Input exceeds limit: {path.name}")
    return data


def command(*args, cwd=ROOT):
    return subprocess.check_output([str(a) for a in args], cwd=cwd, text=True).strip()


def canonical(value):
    return (json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def upstream_license_files(package, root):
    """Only these exact registry releases omit the workspace license notice."""
    names = {"objc2-core-foundation", "objc2-system-configuration"}
    commit = "7b1abfd750a2cacaea71d6a56ecfb83cb7de560b"
    if not (package["name"] in names and package["version"] == "0.3.2"
            and package["source"] == "registry+https://github.com/rust-lang/crates.io-index"
            and package.get("repository") == "https://github.com/madsmtm/objc2"
            and package.get("license") == "Zlib OR Apache-2.0 OR MIT"):
        return []
    vcs = json.loads(read(root / ".cargo_vcs_info.json", 4096))
    if vcs != {"git": {"sha1": commit}, "path_in_vcs": "framework-crates/" + package["name"]}:
        raise ValueError("Unexpected objc2 registry provenance")
    vendor = ROOT / "third_party/objc2-7b1abfd"
    pinned = [
        ("LICENSE-upstream.md",
         "7f976f7e9cb2d87df7230606feb932c3f21ac0e664045a775b600046ff850c54",
         f"https://github.com/madsmtm/objc2/blob/{commit}/LICENSE.md"),
        ("LICENSE-APACHE-2.0.txt",
         "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30",
         "https://www.apache.org/licenses/LICENSE-2.0.txt"),
    ]
    files = []
    for name, expected, source in pinned:
        data = read(vendor / name, 2 * 1024 * 1024)
        if digest(data) != expected:
            raise ValueError("Vendored license does not match its verified digest")
        files.append((f"upstream/{name}", data, source))
    return files


def license_bundle(host):
    """Collect actual registry license texts and a redacted dependency manifest."""
    packages = {}
    for platform, features in [(host, "server,browser"), ("wasm32-unknown-unknown", "browser")]:
        metadata = json.loads(command("cargo", "metadata", "--locked", "--format-version", "1",
                                      "--filter-platform", platform, "--features", features))
        nodes = {n["id"] for n in metadata["resolve"]["nodes"]}
        for p in metadata["packages"]:
            if p["source"] is not None and p["id"] in nodes:
                packages[(p["name"], p["version"], p["source"])] = p
    notices = ["Alpha beta: third-party dependency license notices",
               "Includes the native server/browser and browser-Wasm resolved package sets.",
               "System-provided libraries are not redistributed by this archive.", ""]
    records = []
    for key, p in sorted(packages.items()):
        root = pathlib.Path(p["manifest_path"]).resolve().parent
        found = {f for f in root.iterdir() if f.is_file() and
                 f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"))}
        if p.get("license_file"):
            found.add(root / p["license_file"])
        upstream = [] if found else upstream_license_files(p, root)
        if not found and not upstream:
            raise ValueError(f"No dependency license file found: {p['name']} {p['version']}")
        record = {"name": key[0], "version": key[1], "source": key[2],
                  "license": p.get("license"), "license_files": []}
        notices.extend(["=" * 72, f"{key[0]} {key[1]} ({p.get('license') or 'see license file'})"])
        for f in sorted(found):
            resolved = f.resolve()
            rel = resolved.relative_to(root).as_posix()
            data = read(resolved, 2 * 1024 * 1024)
            record["license_files"].append({"path": rel, "sha256": digest(data)})
            notices.extend([f"--- {rel} ---", data.decode("utf-8", errors="replace"), ""])
        for rel, data, source in upstream:
            record["license_files"].append({"path": rel, "sha256": digest(data), "source_url": source})
            notices.extend([f"--- {rel} ({source}) ---", data.decode("utf-8"), ""])
        records.append(record)
    return ("\n".join(notices) + "\n").encode("utf-8"), canonical(records)


def main():
    parser = argparse.ArgumentParser()
    for label in ("binary", "wasm", "package", "output"):
        parser.add_argument(label, type=pathlib.Path)
    a = parser.parse_args()
    binary, wasm, package, output = (p.resolve() for p in (a.binary, a.wasm, a.package, a.output))
    if binary.name not in ("alpha", "alpha.exe"):
        raise ValueError("Expected Alpha native executable")
    compiler = command(binary, "--version")
    version = compiler.removeprefix("Alpha ")
    if not version or version == compiler:
        raise ValueError("Unexpected compiler version output")
    toolchain = command("rustc", "-vV")
    host = next(line.split(": ", 1)[1] for line in toolchain.splitlines() if line.startswith("host: "))
    commit = command("git", "rev-parse", "HEAD")
    dirty = bool(command("git", "status", "--porcelain"))
    native = read(binary)
    wasm_data = read(wasm, 4_194_304)
    if not wasm_data.startswith(b"\0asm\x01\0\0\0"):
        raise ValueError("Invalid browser Wasm module")
    files = {binary.name: native, "alpha_lang.wasm": wasm_data, "example.alp": read(package),
             "LICENSE": read(ROOT / "LICENSE")}
    with tempfile.TemporaryDirectory(prefix="alpha-release-example-") as temp:
        example = pathlib.Path(temp)
        (example / "factorial.alpha").write_bytes(read(ROOT / "examples/factorial-simple.alpha"))
        command(binary, "model", "import", example / "factorial.alpha", example / "factorial.alm")
        command(binary, "build", example / "factorial.alpha", example / "factorial.alc")
        for name in ("factorial.alpha", "factorial.alm", "factorial.alc"):
            files[name] = read(example / name)
    files["THIRD-PARTY-NOTICES.txt"], files["dependencies.json"] = license_bundle(host)
    files["README.txt"] = f"""Alpha {version} ({host}) — release candidate
Source commit: {commit}{' (local modifications; not a verified release)' if dirty else ''}
Verify the archive SHA-256 from the exact trusted CI run before extracting.
Extract to a new directory. No Rust, AI service, or PATH modification is needed.
Windows PowerShell: .\\alpha.exe run factorial.alpha
macOS/Linux: ./alpha run factorial.alpha
Expected output: 720. Also try model run factorial.alm or execute factorial.alc.
Run module search calculator, or module create hello-world hello.alpha then run hello.alpha.
The archive contains alpha_lang.wasm, the matching browser runtime.
The optional example.alp uses the exact digest in release-info.json.
The binary is not code-signed or notarized. Do not bypass an operating-system warning.
Native host capabilities require explicit trusted configuration; use fictional data.
Read LICENSE and THIRD-PARTY-NOTICES.txt for license terms.
""".encode("utf-8")
    manifest = {"format": "alpha-release-preview-2", "version": version, "compiler": compiler,
                "source_commit": commit, "source_dirty": dirty, "target": host,
                "rust_toolchain": toolchain, "features": ["server", "browser"],
                "files": {name: {"sha256": digest(data), "bytes": len(data)} for name, data in sorted(files.items())}}
    files["release-info.json"] = canonical(manifest)
    if sum(map(len, files.values())) > LIMIT:
        raise ValueError("Expanded archive exceeds limit")
    with zipfile.ZipFile(output, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = ((0o100755 if name == binary.name else 0o100644) << 16)
            z.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    pin = digest(read(output))
    with output.with_suffix(".zip.sha256").open("x", encoding="ascii", newline="\n") as f:
        f.write(pin + "  " + output.name + "\n")
    print(pin)


if __name__ == "__main__":
    main()
