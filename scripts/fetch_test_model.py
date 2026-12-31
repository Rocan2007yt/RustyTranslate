"""Fetch one immutable public test model, checking every artifact hash; never send user input."""
import argparse, hashlib, json, shutil, urllib.request
from pathlib import Path

p=argparse.ArgumentParser()
p.add_argument("output",type=Path)
p.add_argument("--pair",default="es-en")
args=p.parse_args()
catalog=json.loads((Path(__file__).parent.parent/"models/opus-catalog.json").read_text())
spec=next(s for s in catalog if s["pair"]==args.pair)
root=args.output/spec["pair"]
root.mkdir(parents=True,exist_ok=True)
for f in spec["files"]:
    path=root/f["name"]
    url=f'https://huggingface.co/{spec["repo"]}/resolve/{spec["revision"]}/{f["remote"]}'
    with urllib.request.urlopen(url,timeout=90) as response,path.open("wb") as target:
        shutil.copyfileobj(response,target)
    with path.open("rb") as source:
        h=hashlib.sha256()
        for block in iter(lambda: source.read(1024*1024),b""): h.update(block)
        assert path.stat().st_size==f["size"] and h.hexdigest()==f["sha256"],f["name"]
print(f"Verified {spec['pair']} model test fixtures")
