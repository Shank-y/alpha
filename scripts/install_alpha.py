"""Verify a trusted pinned release archive; install only into a new directory."""
import hashlib
import io
import json
import pathlib
import platform
import re
import stat
import sys
import zipfile

LIMIT = 128 * 1024 * 1024
V1 = {"alpha_lang.wasm", "example.alp", "release-info.json", "README.txt"}
V2 = V1 | {"LICENSE", "factorial.alpha", "factorial.alm", "factorial.alc",
          "THIRD-PARTY-NOTICES.txt", "dependencies.json"}


def read_limited(path):
    with path.open("rb") as f:
        data = f.read(LIMIT + 1)
    if len(data) > LIMIT:
        raise ValueError("Archive size limit")
    return data


def target_matches(target):
    systems = {"Linux": "-unknown-linux-gnu", "Darwin": "-apple-darwin", "Windows": "-pc-windows-msvc"}
    arches = {"amd64": "x86_64", "x86_64": "x86_64", "arm64": "aarch64", "aarch64": "aarch64"}
    machine = arches.get(platform.machine().lower())
    suffix = systems.get(platform.system())
    return machine is not None and suffix is not None and target == machine + suffix


def install(source, expected, target):
    data = read_limited(source)
    if not re.fullmatch(r"[0-9a-f]{64}", expected) or hashlib.sha256(data).hexdigest() != expected:
        raise ValueError("Archive SHA-256 mismatch")
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        members = z.infolist()
        names = [m.filename for m in members]
        if len(names) != len(set(names)) or len(names) > 16 or sum(m.file_size for m in members) > LIMIT:
            raise ValueError("Unexpected archive layout or size")
        for m in members:
            mode = (m.external_attr >> 16) & 0xFFFF
            if m.is_dir() or m.flag_bits & 1 or (stat.S_IFMT(mode) not in (0, stat.S_IFREG)):
                raise ValueError("Unexpected archive entry type")
        if "release-info.json" not in names or z.getinfo("release-info.json").file_size > 65_536:
            raise ValueError("Missing or oversized release manifest")
        manifest = json.loads(z.read("release-info.json"))
        if not isinstance(manifest, dict) or not isinstance(manifest.get("files"), dict):
            raise ValueError("Invalid release manifest")
        fmt = manifest.get("format")
        if fmt == "alpha-release-preview-2":
            expected_names = V2
            if not target_matches(manifest.get("target")):
                raise ValueError("Archive target does not match this computer")
            if manifest.get("source_dirty") is not False:
                raise ValueError("Local-modification builds are not verified release archives")
            if not re.fullmatch(r"[0-9a-f]{40}", manifest.get("source_commit", "")):
                raise ValueError("Invalid source commit")
            excluded = {"release-info.json"}
            if not isinstance(manifest.get("version"), str) or manifest.get("compiler") != "Alpha " + manifest["version"]:
                raise ValueError("Invalid compiler version")
        elif fmt == "alpha-release-preview-1":
            # Legacy developer-preview archives had no target metadata and
            # did not hash README.txt. Maintain the original safe extraction.
            expected_names = V1
            excluded = {"release-info.json", "README.txt"}
        else:
            raise ValueError("Unsupported release archive format")
        executable = "alpha.exe" if platform.system() == "Windows" else "alpha"
        if set(names) != expected_names | {executable}:
            raise ValueError("Unexpected archive layout or executable")
        if set(manifest["files"]) != set(names) - excluded:
            raise ValueError("File manifest mismatch")
        files = {n: z.read(n) for n in names}
        for name, info in manifest["files"].items():
            if len(files[name]) != info["bytes"] or hashlib.sha256(files[name]).hexdigest() != info["sha256"]:
                raise ValueError("File checksum mismatch")
    target.mkdir(parents=False, exist_ok=False)
    created = []
    try:
        for name, data in files.items():
            out = target / name
            with out.open("xb") as f:
                created.append(out)
                f.write(data)
            if name == "alpha":
                out.chmod(0o755)
    except Exception:
        for f in created:
            f.unlink(missing_ok=True)
        try:
            target.rmdir()
        except OSError:
            pass
        raise
    print("Installed pinned Alpha candidate:", target)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit("Usage: install_alpha.py ARCHIVE TRUSTED_SHA256 NEW_DIRECTORY")
    try:
        install(pathlib.Path(sys.argv[1]), sys.argv[2].lower(), pathlib.Path(sys.argv[3]))
    except (ValueError, OSError, KeyError, TypeError, RecursionError, zipfile.BadZipFile) as error:
        raise SystemExit(f"Install refused: {error}")
