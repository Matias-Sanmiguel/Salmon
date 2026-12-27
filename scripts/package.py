"""Package the native executable or self-contained Studio, then smoke-test the ZIP."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

def run(*args, cwd=None):
    return subprocess.check_output(args, cwd=cwd, text=True, encoding="utf8").strip()

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def notices(packages):
    for package in packages:
        if not package["source"]:
            continue
        yield "{} {} · {}".format(package["name"],package["version"],package["license"])
        path=Path(package["manifest_path"]).parent
        for file in sorted(path.glob("LICENSE*")):
            if file.is_file():
                yield file.read_text(encoding="utf8")

def package(studio):
    meta=json.loads(run("cargo","metadata","--locked","--format-version","1"))
    versions={p["version"] for p in meta["packages"] if p["id"] in meta["workspace_members"]}
    assert len(versions)==1
    version=versions.pop()
    if os.environ.get("GITHUB_REF_TYPE")=="tag" and os.environ["GITHUB_REF_NAME"]!="v"+version:
        raise ValueError("Tag does not match the workspace")
    target=run("rustc","-vV").split("host: ")[1].splitlines()[0]
    binary="salmon.exe" if os.name=="nt" else "salmon"
    channel="studio" if studio else target
    path=Path("target")/("salmon-"+version+"-"+channel+".zip")
    with zipfile.ZipFile(path,"w",zipfile.ZIP_DEFLATED) as z:
        if studio:
            z.write("target/studio/Salmon.html","Salmon.html")
        else:
            z.write(Path("target/release")/binary,binary)
        for f in ("LICENSE","README.md","CHANGELOG.md","Cargo.lock","CONTRIBUTING.md"):
            z.write(f)
        for d in ("docs","examples"):
            for f in sorted(Path(d).rglob("*")):
                if f.is_file() and f.suffix in {".md",".salmon",".drawio"}:
                    z.write(f)
        z.writestr("DEPENDENCIES.txt","\n".join(notices(meta["packages"])))
        z.writestr("BUILD.txt","\n".join((version,channel,run("git","rev-parse","HEAD"),
            run("git","status","--porcelain","--untracked-files=no"),run("rustc","-vV"),digest(Path("Cargo.lock")))))
    checksum=digest(path)
    path.with_suffix(".zip.sha256").write_text(checksum+"  "+path.name+"\n",encoding="ascii")
    with tempfile.TemporaryDirectory() as tmp:
        dest=Path(tmp)/"Salmon á"
        with zipfile.ZipFile(path) as z:
            assert z.testzip() is None
            z.extractall(dest)
        if studio:
            assert (dest/"Salmon.html").read_bytes()==Path("target/studio/Salmon.html").read_bytes()
        else:
            exe=dest/binary
            exe.chmod(0o755)
            assert run(exe,"--version")=="salmon "+version
            assert run(exe,"check","examples/empty.salmon",cwd=dest)==""
            assert run(exe,"run","examples/dfa.salmon","101",cwd=dest)=="OK"
            assert json.loads(run(exe,"trace","examples/epsilon.salmon","eps",cwd=dest))["outcome"]=="Accepted"
    print(path,checksum)

if __name__=="__main__":
    package("--studio" in sys.argv)
