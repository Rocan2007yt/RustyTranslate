"""Install only the CPU runtime files from exact, integrity-pinned official archives."""
from pathlib import Path
import argparse, hashlib, shutil, tempfile, tarfile, zipfile, urllib.request

VERSION = "1.23.2"
BASE = f"https://github.com/microsoft/onnxruntime/releases/download/v{VERSION}/"
FILES = {
    "windows-x64":("onnxruntime-win-x64-1.23.2.zip","0b38df9af21834e41e73d602d90db5cb06dbd1ca618948b8f1d66d607ac9f3cd"),
    "linux-x64":("onnxruntime-linux-x64-1.23.2.tgz","1fa4dcaef22f6f7d5cd81b28c2800414350c10116f5fdd46a2160082551c5f9b"),
    "macos-x64":("onnxruntime-osx-x86_64-1.23.2.tgz","d10359e16347b57d9959f7e80a225a5b4a66ed7d7e007274a15cae86836485a6"),
    "macos-arm64":("onnxruntime-osx-arm64-1.23.2.tgz","b4d513ab2b26f088c66891dbbc1408166708773d7cc4163de7bdca0e9bbb7856"),
    "android-arm64":("onnxruntime-android-1.23.2.aar","82048d1f462218adae4ba76477089ab0ba76093d84f733540066db1a8ba6b827"),
}
ANDROID_URL="https://repo.maven.apache.org/maven2/com/microsoft/onnxruntime/onnxruntime-android/1.23.2/"
parser=argparse.ArgumentParser()
parser.add_argument("platform",choices=FILES)
parser.add_argument("output",type=Path)
opts=parser.parse_args()
name,digest=FILES[opts.platform]
opts.output.mkdir(parents=True,exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    path=Path(tmp)/name
    url=(ANDROID_URL if opts.platform=="android-arm64" else BASE)+name
    with urllib.request.urlopen(url,timeout=90) as response,path.open("wb") as file:
        shutil.copyfileobj(response,file)
    with path.open("rb") as f:
        h=hashlib.sha256()
        for block in iter(lambda: f.read(1024*1024),b""): h.update(block)
        assert h.hexdigest()==digest,"ONNX Runtime checksum mismatch"
    if opts.platform=="android-arm64":
        with zipfile.ZipFile(path) as archive:
            with archive.open("jni/arm64-v8a/libonnxruntime.so") as src,(opts.output/"libonnxruntime.so").open("wb") as dst:
                shutil.copyfileobj(src,dst)
    elif name.endswith(".zip"):
        root=name.removesuffix(".zip")
        with zipfile.ZipFile(path) as archive:
            for filename in ["lib/onnxruntime.dll","lib/onnxruntime_providers_shared.dll","LICENSE","ThirdPartyNotices.txt"]:
                if f"{root}/{filename}" not in archive.namelist():
                    if "providers_shared" in filename: continue  # optional CPU provider DLL
                    raise RuntimeError(f"Missing {filename}")
                with archive.open(f"{root}/{filename}") as src,(opts.output/Path(filename).name).open("wb") as dst:
                    shutil.copyfileobj(src,dst)
    else:
        root=name.removesuffix(".tgz")
        if opts.platform=="linux-x64":
            members={"lib/libonnxruntime.so.1.23.2":"libonnxruntime.so","lib/libonnxruntime_providers_shared.so":"libonnxruntime_providers_shared.so"}
        else:
            members={"lib/libonnxruntime.1.23.2.dylib":"libonnxruntime.dylib"}
        members.update({"LICENSE":"LICENSE","ThirdPartyNotices.txt":"ThirdPartyNotices.txt"})
        with tarfile.open(path) as archive:
            for filename,dest in members.items():
                member=next(m for m in archive.getmembers() if m.name.lstrip("./")==f"{root}/{filename}")
                assert member.isfile(),member.name
                with archive.extractfile(member) as src,(opts.output/dest).open("wb") as dst:
                    shutil.copyfileobj(src,dst)
print(f"Verified ONNX Runtime {VERSION}: {opts.platform}")
