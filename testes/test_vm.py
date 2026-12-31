"""Safety checks for the test harness; no QEMU, actual disk or VM is touched."""
import tempfile
import unittest
from pathlib import Path
from vm import imagem, pasta_teste


class TestVm(unittest.TestCase):
    def test_disk_files_only(self):
        with tempfile.TemporaryDirectory() as base:
            base = Path(base)
            disk = base / "disk.raw"
            disk.touch()
            self.assertEqual(imagem(disk), disk.resolve())
            for path in (base, base / "missing", Path("/dev/null")):
                with self.assertRaises(ValueError):
                    imagem(path)
            link = base / "alias"
            link.symlink_to(disk)
            with self.assertRaises(ValueError):
                imagem(link)

    def test_private_marked_directory(self):
        with tempfile.TemporaryDirectory() as base:
            base = Path(base)
            foreign = base / "foreign"
            foreign.mkdir()
            (foreign / "precious").touch()
            with self.assertRaises(ValueError):
                pasta_teste(foreign, criar=True)
            pasta = pasta_teste(base / "vm", criar=True)
            self.assertEqual(pasta_teste(pasta), pasta)
            (pasta / "serial.txt").symlink_to(foreign / "precious")
            with self.assertRaises(ValueError):
                pasta_teste(pasta)


if __name__ == "__main__":
    unittest.main()
