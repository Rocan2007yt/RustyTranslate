"""One-time developer/CI setup of PaddlePaddle Latin OCRv5 weights; not used at runtime."""
from pathlib import Path
import argparse, hashlib, urllib.request, shutil
p=argparse.ArgumentParser()
p.add_argument("output",type=Path)
opts=p.parse_args()
opts.output.mkdir(parents=True,exist_ok=True)
model=opts.output/"latin_rec.onnx"
url="https://huggingface.co/PaddlePaddle/latin_PP-OCRv5_mobile_rec_onnx/resolve/89d3a50e2c27e2e7cceeab0e944c25c807d5db4f/inference.onnx"
with urllib.request.urlopen(url,timeout=90) as response,model.open("wb") as file:
    shutil.copyfileobj(response,file)
assert model.stat().st_size==8042023
assert hashlib.sha256(model.read_bytes()).hexdigest()=="7888113072263cb471b93f66dd5e2ad70548dc526fa1ace760d0d973dd121498"
print("Verified Paddle Latin PP-OCRv5 recognizer (Apache-2.0)")
