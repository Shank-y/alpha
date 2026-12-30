"""Build the browser-local Alpha Studio candidate, without hosting/publishing."""
import hashlib
import json
import os
import pathlib
import shutil
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = ROOT / "target"
OUTPUT = TARGET / "playground"
TOOLCHAIN = "1.89.0"
MAX_MEMORY = 134_217_728  # 128 MiB linear memory, both compiler and app Wasm


def build():
    env = dict(os.environ, RUSTUP_TOOLCHAIN=TOOLCHAIN)
    env["CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS"] = f"-C link-arg=--max-memory={MAX_MEMORY}"
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for feature, file, path in [
        ("browser", "alpha_lang.wasm", TARGET / "playground-runtime"),
        ("playground", "alpha_playground.wasm", TARGET / "playground-compiler"),
    ]:
        subprocess.run(["cargo", "build", "--locked", "--release", "--lib", "--features", feature,
                        "--target", "wasm32-unknown-unknown", "--target-dir", str(path)],
                       cwd=ROOT, env=env, check=True)
        source = path / "wasm32-unknown-unknown" / "release" / "alpha_lang.wasm"
        if source.stat().st_size > (4_194_304 if feature == "browser" else 8_388_608):
            raise RuntimeError(f"Unexpected Wasm binary size: {file}")
        shutil.copyfile(source, OUTPUT / file)
    for name in ("index.html", "style.css", "main.js", "worker.js"):
        shutil.copyfile(ROOT / "playground" / name, OUTPUT / name)
    info = {"commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
            "toolchain": TOOLCHAIN,"max_wasm_memory_bytes": MAX_MEMORY,
            "files": {name: {"sha256": hashlib.sha256((OUTPUT / name).read_bytes()).hexdigest(),
                             "bytes": (OUTPUT / name).stat().st_size}
                      for name in ("index.html","style.css","main.js","worker.js","alpha_lang.wasm","alpha_playground.wasm")}}
    (OUTPUT / "build-info.json").write_text(json.dumps(info,indent=2)+"\n",encoding="utf-8")
    print(f"Browser-local candidate built: {OUTPUT}")


if __name__ == "__main__":
    build()
