"""Prepare and run the entirely fictional Alpha inventory application locally."""
import os, pathlib, secrets, shutil, subprocess, sys
ROOT=pathlib.Path(__file__).resolve().parents[2]
HERE=pathlib.Path(__file__).resolve().parent
WORK=ROOT/"target"/"inventory-demo"
def run(*args, **kw):
    return subprocess.run([str(x) for x in args],cwd=ROOT,check=True,**kw)
def prepare():
    run("cargo","build","--locked","--features","server,browser")
    run("cargo","build","--locked","--release","--target","wasm32-unknown-unknown","--lib","--features","browser")
    WORK.mkdir(exist_ok=True,parents=True)
    for file in ("host.json","server.json"): shutil.copyfile(HERE/file,WORK/file)
    (WORK/"inventory.sqlite").touch(exist_ok=True)
    (WORK/"sessions.sqlite").touch(exist_ok=True)
    alpha=ROOT/"target"/"debug"/("alpha.exe" if os.name=="nt" else "alpha")
    run(alpha,"database","migrate",WORK/"host.json","inventory-v1")
    run(alpha,"run",HERE/"seed.alpha","--host-policy",WORK/"host.json")
    if (WORK/"inventory.html").exists(): (WORK/"inventory.html").unlink()
    run(alpha,"app","build","core",HERE/"client.alpha",ROOT/"target"/"wasm32-unknown-unknown"/"release"/"alpha_lang.wasm",WORK/"inventory.html","--api",HERE/"client.api.json")
    return alpha
if __name__=="__main__":
    alpha=prepare()
    env=dict(os.environ)
    for role,user in (("MANAGER","manager"),("VIEWER","observer")):
        var="ALPHA_INVENTORY_"+role+"_HASH"
        if var not in env:
            password=secrets.token_urlsafe(24)
            env[var]=run(alpha,"server","hash-password",input=password,text=True,capture_output=True).stdout.strip()
            print(f"Local demo username: {user} / password: {password}",flush=True)
        else:
            print(f"Local demo username: {user} (configured password hash)",flush=True)
    print("Open http://127.0.0.1:8765 in your browser. Local fictional data only.",flush=True)
    run(alpha,"server","serve","core",HERE/"server.alpha",WORK/"server.json","127.0.0.1:8765",env=env)
