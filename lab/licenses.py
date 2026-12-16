"""Genera avisos de la resolución Windows y conserva las fuentes MPL sin alterar."""
from pathlib import Path
import json, re, subprocess, zipfile, hashlib, tomllib
import sys

target = "x86_64-pc-windows-msvc"
root = Path(__file__).resolve().parents[1]
out = root / "licenses"
lock = tomllib.loads((root / "src-tauri/Cargo.lock").read_text(encoding="utf8"))
checksums = {(p["name"],p["version"]):p.get("checksum") for p in lock["package"]}

def cargo(*args):
    return subprocess.check_output(["cargo", *args, "--locked","--offline",
        "--manifest-path","src-tauri/Cargo.toml"],cwd=root, encoding="utf8")

def docs(folder):
    return sorted((f for f in folder.iterdir() if f.is_file() and
        re.match(r"(?i)^(licen[sc]e|notice|copying|copyright|unlicense|patents)", f.name)),key=lambda f:f.name)

def read(file):
    return file.read_text(encoding="utf-8-sig").strip()

tree=cargo("tree","--target",target,"-p","torrentflow","-e","normal","--prefix","none","--format","{p}")
normal={tuple(line.split()[:2]) for line in tree.splitlines()}
packages=json.loads(cargo("metadata","--filter-platform",target,"--format-version","1"))["packages"]
texts={}
inventory=[]
mpl={}
apache=root/"LICENSE"
frontend={"@fontsource/inter","@tauri-apps/api","@tauri-apps/plugin-dialog","react","react-dom","scheduler","lucide-react","tailwindcss"}
def record(kind,name,version,lic,scope,files,source):
    if not lic: raise ValueError(name)
    ids=[]
    for f in files:
        text=read(f)
        if not text:raise ValueError(f)
        key=hashlib.sha256(text.encode()).hexdigest()[:16]
        texts[key]=text
        ids.append(key)
    if not ids and scope!="herramienta u opcional":raise ValueError(name)
    inventory.append([kind,name,version,lic,scope,",".join(ids),source or ""])

for p in packages:
    name,v,lic=p["name"],p["version"],p["license"]
    if name in ("transfer-tests","torrentflow"):continue
    folder=Path(p["manifest_path"]).parent
    files=docs(folder)
    url=p["repository"]
    if lic=="MPL-2.0":
        archive=folder.parents[2]/"cache"/folder.parent.name/(folder.name+".crate")
        data=archive.read_bytes()
        if hashlib.sha256(data).hexdigest()!=checksums[name,v]:raise ValueError(name)
        mpl[archive.name]=data
        if not files:files=[root/"node_modules/lightningcss/LICENSE"]
    if not files:
        alt=out/(("webview2-com" if name=="webview2-com-sys" else name)+".txt")
        if alt.exists():files=[alt]
        elif "Apache-2.0" in lic and "AND" not in lic:files=[apache]
        else:raise ValueError(name)
    record("Cargo",name,v,lic,"normal" if (name,"v"+v) in normal else "auxiliar",files,url)

npm=json.loads(read(root/"package-lock.json"))["packages"]
for path,p in npm.items():
    if not path:continue
    name=path.split("node_modules/")[-1]
    folder=root/path
    distributed=name in frontend
    if distributed and json.loads(read(folder/"package.json"))["version"]!=p["version"]:raise ValueError(name)
    record("npm",name,p["version"],p.get("license"),"frontend" if distributed else "herramienta u opcional",
           docs(folder) if distributed else [],"https://www.npmjs.com/package/"+name+"/v/"+p["version"])
inventory.sort()
report=["TorrentFlow | Avisos de terceros | Windows x64",
"Las dependencias mantienen sus propias licencias. Los identificadores remiten a los textos al final.",
"Cargo incluye el grafo de compilación. npm incluye también herramientas y binarios opcionales de otras plataformas.",
"MPL-2.0: las fuentes originales están en MPL-SOURCES.zip. Cada archivo .crate es un tar.gz con la versión exacta.",
"Los componentes MPL se ofrecen con la licencia Mozilla Public License 2.0. https://mozilla.org/MPL/2.0/",
"SQLite amalgamation (bundled via libsqlite3-sys) | public domain | https://sqlite.org/copyright.html",
"","Origen | Paquete | Versión | Licencia declarada | Grupo | Textos | Proyecto"]
report.extend(" | ".join(row) for row in inventory)
for key,text in sorted(texts.items()):
    report.extend(["","--- "+key+" ---",text])
result="\n".join(report)+"\n"
dest=out/"THIRD_PARTY_NOTICES.txt"
sources=out/"MPL-SOURCES.zip"
if "--check" in sys.argv:
    if result!=dest.read_text(encoding="utf8"):raise ValueError("Regenera los avisos")
    with zipfile.ZipFile(sources) as z:
        if {n:z.read(n) for n in z.namelist()}!=mpl:raise ValueError("Fuentes MPL desactualizadas")
else:
    dest.write_bytes(result.encode())
    with zipfile.ZipFile(sources,"w") as z:
        for n,data in sorted(mpl.items()):z.writestr(zipfile.ZipInfo(n),data)
from collections import Counter
print(Counter(r[4] for r in inventory),len(texts),sorted(mpl))
