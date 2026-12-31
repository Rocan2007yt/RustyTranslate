#!/usr/bin/env python3
"""Verify exact installer bytes for an immutable candidate/official release."""
import argparse
import hashlib
import json
import re
import shutil
import tomllib
import zipfile
from pathlib import Path

APP = "RustyTranslate"
CERT_SHA256 = "10e092ba004525704bd40aec72bfbacf200e9f622a30edb3d8fe7f08de20452e"
MANIFEST = "release-manifest.json"
SUMS = "SHA256SUMS"


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def version():
    value = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", value):
        raise ValueError(f"Release version is not a three-part numeric version: {value}")
    return value


def require(condition, message):
    if not condition:
        raise ValueError(message)


def specs(v, official=False):
    base = f"{APP}-v{v}"
    return {
        "candidate-windows-x64-setup": (f"{base}-windows-x64-Setup.exe", "Windows", "x64", "Setup.exe", "unsigned"),
        "candidate-windows-x64-portable": (f"{base}-windows-x64-portable.zip", "Windows", "x64", "ZIP", "unsigned"),
        "candidate-linux-x64-deb": (f"{base}-linux-x64.deb", "Linux", "x64", "DEB", "unsigned"),
        "candidate-linux-x64-appimage": (f"{base}-linux-x64.AppImage", "Linux", "x64", "AppImage", "unsigned"),
        "candidate-macos-x64-dmg": (f"{base}-macos-x64.dmg", "macOS", "x64", "DMG", "ad-hoc"),
        "candidate-macos-arm64-dmg": (f"{base}-macos-arm64.dmg", "macOS", "arm64", "DMG", "ad-hoc"),
        "candidate-android-arm64-apk-debug": (
            f"{base}-android-arm64{'' if official else '-debug-candidate'}.apk",
            "Android", "arm64", "APK", "stable" if official else "debug-candidate",
        ),
    }


def file_record(path, data):
    name, os_name, arch, kind, signing = data
    require(path.is_file() and not path.is_symlink() and path.stat().st_size > 0, f"Missing/invalid {path}")
    return {
        "filename": name, "os": os_name, "architecture": arch, "format": kind,
        "signing": signing, "size_bytes": path.stat().st_size, "sha256": sha(path),
    }


def metadata(v, source_sha, run_id, mode, assets):
    require(bool(re.fullmatch(r"[0-9a-f]{40}", source_sha)), "Invalid commit SHA")
    require(bool(re.fullmatch(r"[0-9]+", run_id)), "Invalid run id")
    return {
        "schema": 1, "app": APP, "version": v, "source_sha": source_sha,
        "build_run_id": run_id, "mode": mode,
        "installers": sorted(assets, key=lambda a: a["filename"]),
    }


def sums(m):
    return "".join(f'{a["sha256"]}  {a["filename"]}\n' for a in m["installers"])


def write_manifest(root, m):
    root.mkdir(parents=True, exist_ok=True)
    (root / MANIFEST).write_text(json.dumps(m, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    (root / SUMS).write_text(sums(m), encoding="utf-8")


def candidate_manifest(root, v, source_sha, run_id, verify=False):
    expected = specs(v)
    directories = set(expected) | ({"candidate-manifest"} if verify else set())
    require({p.name for p in root.iterdir()} == directories, "Unexpected candidate artifact set")
    assets = []
    for artifact, data in expected.items():
        folder = root / artifact
        require(folder.is_dir() and not folder.is_symlink(), f"Missing artifact {artifact}")
        require({p.name for p in folder.iterdir()} == {data[0]}, f"Wrong contents of {artifact}")
        assets.append(file_record(folder / data[0], data))
    return metadata(v, source_sha, run_id, "candidate", assets)


def verify_candidate(root, out, v, source_sha, run_id):
    expected = candidate_manifest(root, v, source_sha, run_id, verify=True)
    manifest_dir = root / "candidate-manifest"
    require({p.name for p in manifest_dir.iterdir()} == {MANIFEST, SUMS}, "Wrong manifest contents")
    require(json.loads((manifest_dir / MANIFEST).read_text(encoding="utf-8")) == expected, "Manifest mismatch")
    require((manifest_dir / SUMS).read_text(encoding="utf-8") == sums(expected), "Checksum list mismatch")
    out.mkdir(parents=True, exist_ok=False)
    for artifact, data in specs(v).items():
        shutil.copyfile(root / artifact / data[0], out / data[0])
    return expected


def apk_payload(path):
    # Exclude only JAR signing metadata, not services/resources under META-INF.
    signature = re.compile(r"^META-INF/(?:MANIFEST\.MF|[^/]+\.(?:SF|RSA|DSA|EC)|SIG-[^/]+)$", re.I)
    payload = {}
    with zipfile.ZipFile(path) as apk:
        names = [entry.filename for entry in apk.infolist()]
        require(len(names) == len(set(names)), f"Duplicate ZIP entries in {path}")
        for entry in apk.infolist():
            if entry.is_dir() or signature.fullmatch(entry.filename):
                continue
            with apk.open(entry) as stream:
                payload[entry.filename] = hashlib.file_digest(stream, "sha256").hexdigest()
    require("AndroidManifest.xml" in payload, "APK missing AndroidManifest.xml")
    require("lib/arm64-v8a/librustytranslate.so" in payload, "APK missing ARM64 native code")
    require("lib/arm64-v8a/libonnxruntime.so" in payload, "APK missing bundled ONNX Runtime")
    return payload


def payload_sha(payload):
    return hashlib.sha256(json.dumps(payload, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def final_manifest(root, candidate_root, candidate_manifest_path, v, source_sha, run_id):
    expected = specs(v, official=True)
    actual_names = {p.name for p in root.iterdir()}
    expected_names = {d[0] for d in expected.values()}
    require(actual_names == expected_names,
            f"Expected exactly seven official installer files; missing={sorted(expected_names - actual_names)}, "
            f"unexpected={sorted(actual_names - expected_names)}")
    source = json.loads(candidate_manifest_path.read_text(encoding="utf-8"))
    require(source["source_sha"] == source_sha and source["build_run_id"] == run_id and source["version"] == v,
            "Candidate manifest does not match release source")
    by_name = {item["filename"]: item for item in source["installers"]}
    records = [file_record(root / d[0], d) for d in expected.values()]
    for record in records:
        if record["os"] != "Android":
            require(record["sha256"] == by_name[record["filename"]]["sha256"], "Desktop installer changed")
    debug_name = specs(v)["candidate-android-arm64-apk-debug"][0]
    final_name = expected["candidate-android-arm64-apk-debug"][0]
    debug_path = candidate_root / debug_name
    require(sha(debug_path) == by_name[debug_name]["sha256"], "Android candidate changed")
    before = apk_payload(debug_path)
    after = apk_payload(root / final_name)
    require(before == after, "APK payload changed while signing")
    result = metadata(v, source_sha, run_id, "official", records)
    result["android_certificate_sha256"] = CERT_SHA256
    result["debug_candidate_sha256"] = sha(debug_path)
    result["candidate_manifest_sha256"] = sha(candidate_manifest_path)
    result["android_payload_sha256"] = payload_sha(after)
    return result


def verify_final(root, v, source_sha, run_id):
    expected = specs(v, official=True)
    require({p.name for p in root.iterdir()} == {d[0] for d in expected.values()} | {MANIFEST, SUMS},
            "Unexpected final file set")
    actual = json.loads((root / MANIFEST).read_text(encoding="utf-8"))
    records = [file_record(root / d[0], d) for d in expected.values()]
    core = metadata(v, source_sha, run_id, "official", records)
    require(all(actual.get(key) == value for key, value in core.items()), "Final manifest/binary mismatch")
    require(actual.get("android_certificate_sha256") == CERT_SHA256, "Wrong release certificate")
    apk_name = expected["candidate-android-arm64-apk-debug"][0]
    require(actual.get("android_payload_sha256") == payload_sha(apk_payload(root / apk_name)), "APK payload hash mismatch")
    for key in ("candidate_manifest_sha256", "debug_candidate_sha256"):
        require(bool(re.fullmatch(r"[0-9a-f]{64}", actual.get(key, ""))), f"Missing {key}")
    require((root / SUMS).read_text(encoding="utf-8") == sums(actual), "Final SHA256SUMS mismatch")
    return actual


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["candidate", "verify-candidate", "final", "verify-final"])
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--run", required=True)
    parser.add_argument("--candidate-root", type=Path)
    parser.add_argument("--candidate-manifest", type=Path)
    args = parser.parse_args()
    v = version()
    if args.mode == "candidate":
        m = candidate_manifest(args.root, v, args.sha, args.run)
        write_manifest(args.out, m)
    elif args.mode == "verify-candidate":
        m = verify_candidate(args.root, args.out, v, args.sha, args.run)
    elif args.mode == "final":
        m = final_manifest(args.root, args.candidate_root, args.candidate_manifest, v, args.sha, args.run)
        write_manifest(args.root, m)
    else:
        m = verify_final(args.root, v, args.sha, args.run)
    print(f"{m['mode']}: {APP} {v}, {len(m['installers'])} installers verified; SHA {args.sha}, run {args.run}")


if __name__ == "__main__":
    main()
