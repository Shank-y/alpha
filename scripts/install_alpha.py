"""Verify a trusted pinned release archive; install only into a new directory."""
import hashlib,io,json,pathlib,sys,zipfile
source=pathlib.Path(sys.argv[1]);expected=sys.argv[2].lower();target=pathlib.Path(sys.argv[3])
data=source.read_bytes()
if len(data)>128*1024*1024 or hashlib.sha256(data).hexdigest()!=expected:
    raise SystemExit("Archive SHA-256 mismatch or size limit")
with zipfile.ZipFile(io.BytesIO(data)) as z:
    members=z.infolist()
    names=[m.filename for m in members]
    allowed={"alpha","alpha.exe","alpha_lang.wasm","example.alp","release-info.json","README.txt"}
    if len(names)!=len(set(names)) or not set(names)<=allowed or len(names)!=5 or ("alpha" in names)==("alpha.exe" in names) or sum(m.file_size for m in members)>128*1024*1024:
        raise SystemExit("Unexpected archive layout")
    manifest=json.loads(z.read("release-info.json"))
    if set(manifest["files"])!={n for n in names if n not in ["release-info.json","README.txt"]}:
        raise SystemExit("File manifest mismatch")
    files={n:z.read(n) for n in names}
    for name,info in manifest["files"].items():
        if len(files[name])!=info["bytes"] or hashlib.sha256(files[name]).hexdigest()!=info["sha256"]:
            raise SystemExit("File checksum mismatch")
    target.mkdir(parents=False,exist_ok=False)
    try:
        for name,data in files.items():
            out=target/name
            with out.open("xb") as f:f.write(data)
            if name=="alpha":out.chmod(0o755)
    except Exception:
        # Remove only files created under the newly allocated directory.
        for f in target.iterdir():f.unlink()
        target.rmdir()
        raise
print("Installed pinned Alpha preview:",target)
