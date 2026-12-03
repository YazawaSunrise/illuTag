"""Installer failure-path tests; run with the portable Python 3.11."""
import contextlib
import importlib.util
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch


script = Path(__file__).resolve().parents[1] / "scripts" / "gpu_runtime.py"
spec = importlib.util.spec_from_file_location("gpu_runtime", script)
gpu = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gpu)


class GpuInstallerTest(unittest.TestCase):
    def test_incompatible_driver_has_no_download(self):
        for info in [(12080, 86), (12090, 61)]:
            with patch.object(gpu, "driver_info", return_value=info):
                self.assertEqual(gpu.install_plan()["kind"], "driver")

    def test_only_missing_wheels_are_planned(self):
        manifest = gpu.wheels()
        missing = manifest[3]["dlls"]
        with patch.object(gpu, "driver_info", return_value=(13020, 86)), \
                patch.object(gpu, "configure_cuda_dlls"), \
                patch.object(gpu, "dlls_loadable", side_effect=lambda names: names != missing):
            plan = gpu.install_plan()
        self.assertEqual(plan["downloadBytes"], manifest[0]["bytes"] + manifest[3]["bytes"])
        self.assertEqual(plan["packages"], [manifest[0]["package"], manifest[3]["package"]])

    def test_insufficient_space_does_not_stage(self):
        with tempfile.TemporaryDirectory() as temp, \
                patch.object(gpu, "install_plan", return_value={
                    "kind": "download", "packages": ["test"], "downloadBytes": 3, "diskBytes": 4,
                }), \
                patch.object(gpu.shutil, "disk_usage", return_value=type("Usage", (), {"free": 2})):
            root = Path(temp)
            with self.assertRaisesRegex(RuntimeError, "空间不足"):
                gpu.install_runtime(root, ["test"], lambda: None)
            self.assertEqual(list(root.iterdir()), [])

    def test_bad_hash_keeps_existing_selection_and_removes_staging(self):
        with tempfile.TemporaryDirectory() as temp, \
                patch.object(gpu, "install_plan", return_value={
                    "kind": "download", "packages": ["test"], "downloadBytes": 3, "diskBytes": 4,
                }), \
                patch.object(gpu, "wheels", return_value=[
                    {"package": "test", "bytes": 3, "url": "https://example.invalid", "sha256": "0" * 64},
                ]), \
                patch.object(gpu.urllib.request, "urlopen", return_value=io.BytesIO(b"bad")), \
                contextlib.redirect_stdout(io.StringIO()):
            root = Path(temp)
            gpu.save_config(root, {"managed": "runtime-existing"})
            selection_before = (root / "selected.json").read_bytes()
            with self.assertRaisesRegex(RuntimeError, "SHA-256"):
                gpu.install_runtime(root, ["test"], lambda: None)
            self.assertEqual((root / "selected.json").read_bytes(), selection_before)
            self.assertEqual([entry.name for entry in root.iterdir()], ["selected.json"])


if __name__ == "__main__":
    unittest.main()
