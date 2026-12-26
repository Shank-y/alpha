"""Build deterministic archive of explicitly supplied local Alpha artifacts."""
import hashlib,json,pathlib,subprocess,sys,zipfile
binary,wasm,package,output=map(pathlib.Path,sys.argv[1:5])
files={binary.name:binary.read_bytes(),"alpha_lang.wasm":wasm.read_bytes(),"example.alp":package.read_bytes()}
manifest={"format":"alpha-release-preview-1","compiler":subprocess.check_output([str(binary.resolve()),"--version"],text=True).strip(),"rust_toolchain":subprocess.check_output(["rustc","-vV"],text=True).strip(),"files":{name:{"sha256":hashlib.sha256(data).hexdigest(),"bytes":len(data)} for name,data in sorted(files.items())}}
files["release-info.json"]=json.dumps(manifest,sort_keys=True,separators=(",",":")).encode()
files["README.txt"]=b"Verify the archive SHA-256 from a trusted source. Extract to a new directory and run the Alpha executable. alpha_lang.wasm is the matching browser runtime. No automatic PATH changes. Example package needs its printed pinned digest and alpha package install.\n"
with zipfile.ZipFile(output,"x",compression=zipfile.ZIP_DEFLATED) as z:
    for name,data in sorted(files.items()):
        info=zipfile.ZipInfo(name,(1980,1,1,0,0,0))
        info.compress_type=zipfile.ZIP_DEFLATED
        info.external_attr=((0o100755 if name==binary.name else 0o100644)<<16)
        z.writestr(info,data)
pin=hashlib.sha256(output.read_bytes()).hexdigest()
output.with_suffix(".zip.sha256").write_text(pin+"  "+output.name+"\n")
print(pin)
