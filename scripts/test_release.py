"""Nghiệm thu đầu vào phát hành từ GitHub Actions trong thư mục tạm."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).resolve().parents[1] / ".github/scripts/set-version.py"
MANIFEST = '[package]\nname = "screen-rtsp"\nversion = "1.2.3"\n'
DEPENDENCY = '[[package]]\nname = "dependency"\nversion = "1.2.3"\n'
LOCK = DEPENDENCY + MANIFEST.replace("[package]", "[[package]]")


class ReleaseVersionTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.toml = self.root / "Cargo.toml"
        self.lock = self.root / "Cargo.lock"
        self.toml.write_text(MANIFEST)
        self.lock.write_text(LOCK)

    def invoke(self, version):
        return subprocess.run([sys.executable, SCRIPT, version], cwd=self.root,
                              capture_output=True, text=True, timeout=5)

    def test_updates_package_version_and_preserves_dependency_version(self):
        result = self.invoke("v1.2.4")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "v1.2.4")
        self.assertEqual(self.toml.read_text(), MANIFEST.replace("1.2.3", "1.2.4"))
        self.assertEqual(self.lock.read_text(), DEPENDENCY + '[[package]]\nname = "screen-rtsp"\nversion = "1.2.4"\n')

    def test_invalid_version_preserves_both_files(self):
        for value in ("1.2", "01.2.3", "v1.2.3/test", "1.2.3\n"):
            with self.subTest(value=value):
                self.assertNotEqual(self.invoke(value).returncode, 0)
                self.assertEqual(self.toml.read_text(), MANIFEST)
                self.assertEqual(self.lock.read_text(), LOCK)

    def test_missing_root_in_lock_preserves_manifest(self):
        self.lock.write_text(DEPENDENCY)
        self.assertNotEqual(self.invoke("2.0.0").returncode, 0)
        self.assertEqual(self.toml.read_text(), MANIFEST)
