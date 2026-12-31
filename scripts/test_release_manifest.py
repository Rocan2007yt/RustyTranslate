"""Small synthetic regression tests: exact asset sets, APK payload and checksum gate."""
import tempfile
import unittest
import zipfile
from pathlib import Path

import release_manifest as r


class ReleaseManifestTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.v = r.version()
        self.commit = "a" * 40
        self.run_id = "123456"

    def tearDown(self):
        self.temp.cleanup()

    def apk(self, path, data=b"native code", signer=b"test signature"):
        with zipfile.ZipFile(path, "w") as apk:
            apk.writestr("AndroidManifest.xml", b"manifest")
            apk.writestr("lib/arm64-v8a/librustytranslate.so", data)
            apk.writestr("lib/arm64-v8a/libonnxruntime.so", b"onnx runtime")
            apk.writestr("META-INF/services/example", b"must be preserved")
            apk.writestr("META-INF/TEST.RSA", signer)
            apk.writestr("META-INF/MANIFEST.MF", signer)

    def fake_candidate(self):
        for artifact, (name, *_rest) in r.specs(self.v).items():
            folder = self.root / artifact
            folder.mkdir()
            path = folder / name
            if name.endswith(".apk"):
                self.apk(path)
            else:
                path.write_bytes(name.encode())
        m = r.candidate_manifest(self.root, self.v, self.commit, self.run_id)
        r.write_manifest(self.root / "candidate-manifest", m)

    def test_exact_manifest_and_tamper_rejected(self):
        self.fake_candidate()
        out = self.root.parent / (self.root.name + "-stage")
        try:
            r.verify_candidate(self.root, out, self.v, self.commit, self.run_id)
            self.assertEqual(len(list(out.iterdir())), 7)
            asset = next((self.root / "candidate-windows-x64-setup").iterdir())
            asset.write_bytes(b"tampered")
            with self.assertRaises(ValueError):
                r.verify_candidate(self.root, out, self.v, self.commit, self.run_id)
        finally:
            import shutil
            shutil.rmtree(out, ignore_errors=True)

    def test_only_signature_entries_may_change(self):
        a, b = self.root / "before.apk", self.root / "after.apk"
        self.apk(a)
        self.apk(b, signer=b"new signature")
        self.assertEqual(r.apk_payload(a), r.apk_payload(b))
        self.apk(b, data=b"changed binary", signer=b"new signature")
        self.assertNotEqual(r.apk_payload(a), r.apk_payload(b))

    def test_runtime_and_all_non_signature_resources_are_required(self):
        a, b = self.root / "before.apk", self.root / "after.apk"
        self.apk(a)
        with zipfile.ZipFile(b, "w") as apk:
            apk.writestr("AndroidManifest.xml", b"manifest")
            apk.writestr("lib/arm64-v8a/librustytranslate.so", b"native code")
        with self.assertRaisesRegex(ValueError, "ONNX Runtime"):
            r.apk_payload(b)
        self.apk(b)
        with zipfile.ZipFile(b, "a") as apk:
            apk.writestr("META-INF/services/new-service", b"not signature metadata")
        self.assertNotEqual(r.apk_payload(a), r.apk_payload(b))

    def test_final_manifest_binds_candidate_and_final_bytes(self):
        import shutil
        self.fake_candidate()
        work = Path(self.temp.name) / "work-outside-candidate"
        # Verify before creating extra directories under candidate root.
        stage = Path(self.temp.name).with_name(Path(self.temp.name).name + "-stage2")
        try:
            r.verify_candidate(self.root, stage, self.v, self.commit, self.run_id)
            work.mkdir()
            final = work / "official"
            final.mkdir()
            for data in r.specs(self.v, official=True).values():
                name = data[0]
                if name.endswith(".apk"):
                    self.apk(final / name, signer=b"stable signature")
                else:
                    shutil.copyfile(stage / name, final / name)
            # apksigner's default v4 scheme can emit a sidecar .idsig.
            # Strictly reject extras, and identify the unexpected filename.
            idsig = final / (r.specs(self.v, official=True)["candidate-android-arm64-apk-debug"][0] + ".idsig")
            idsig.write_bytes(b"unexpected v4 sidecar")
            with self.assertRaisesRegex(ValueError, r"unexpected=.*\.idsig"):
                r.final_manifest(final, stage, self.root / "candidate-manifest" / r.MANIFEST,
                                 self.v, self.commit, self.run_id)
            idsig.unlink()
            m = r.final_manifest(final, stage, self.root / "candidate-manifest" / r.MANIFEST,
                                 self.v, self.commit, self.run_id)
            r.write_manifest(final, m)
            self.assertEqual(r.verify_final(final, self.v, self.commit, self.run_id)["mode"], "official")
            (final / r.specs(self.v, official=True)["candidate-linux-x64-deb"][0]).write_bytes(b"tamper")
            with self.assertRaises(ValueError):
                r.verify_final(final, self.v, self.commit, self.run_id)
        finally:
            shutil.rmtree(stage, ignore_errors=True)

    def test_wrong_asset_set_rejected(self):
        self.fake_candidate()
        (self.root / "unexpected-artifact").mkdir()
        with self.assertRaises(ValueError):
            r.candidate_manifest(self.root, self.v, self.commit, self.run_id, verify=True)


if __name__ == "__main__":
    unittest.main()
