"""Bundle an offline editor. No development server or network at runtime."""
from pathlib import Path
import json
import base64

out = Path("target/studio")
wasm = base64.b64encode((out / "salmon_lang_bg.wasm").read_bytes()).decode()
glue = (out / "salmon_lang.js").read_text()
worker = glue + "\n" + Path("studio/worker.js").read_text()
examples = {p.stem: p.read_text(encoding="utf8") for p in sorted(Path("examples").glob("*.salmon"))}
data = json.dumps(dict(wasm=wasm, worker=worker, examples=examples)).replace("<",r"\u003c")
page = Path("studio/index.html").read_text(encoding="utf8")
page = page.replace("/*STYLE*/", Path("studio/style.css").read_text())
page = page.replace("/*APP*/", "const bundle="+data+";\n"+Path("studio/app.js").read_text(encoding="utf8"))
(out / "Salmon.html").write_text(page,encoding="utf8")
