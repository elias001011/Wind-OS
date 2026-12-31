"""Exercise the staged-root account migration only in temporary directories."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "pacotes/windos-instalador/raiz/usr/share/windos/instalador"))
import reinstalar


class Accounts(unittest.TestCase):
    def setup_roots(self, base):
        old, new = base / "old", base / "new"
        for root in (old, new):
            (root / "etc").mkdir(parents=True)
            (root / "etc/passwd").write_text("root:x:0:0:root:/root:/bin/bash\n")
            (root / "etc/group").write_text("root:x:0:\n")
            (root / "etc/shadow").write_text("root:!:1:0:99999:7:::\n")
            (root / "etc/gshadow").write_text("root:!::\n")
        for file, line in {
            "passwd": "alice:x:1000:1000:Alice:/home/alice:/bin/bash",
            "group": "alice:x:1000:",
            "shadow": "alice:!:1:0:99999:7:::",
            "gshadow": "alice:!::",
        }.items():
            path = old / "etc" / file
            path.write_text(path.read_text() + line + "\n")
        return old, new

    def test_good(self):
        with tempfile.TemporaryDirectory() as d:
            old, new = self.setup_roots(Path(d))
            reinstalar.contas(old, new)
            self.assertIn("alice:x:1000:1000:", (new / "etc/passwd").read_text())

    def test_uid_collision_and_missing_shadow_leave_staged_passwd_unchanged(self):
        with tempfile.TemporaryDirectory() as d:
            old, new = self.setup_roots(Path(d))
            passwd = new / "etc/passwd"
            passwd.write_text(passwd.read_text() + "bob:x:1000:0:Bob:/home/bob:/bin/bash\n")
            before = passwd.read_text()
            with self.assertRaises(ValueError):
                reinstalar.contas(old, new)
            self.assertEqual(passwd.read_text(), before)
        with tempfile.TemporaryDirectory() as d:
            old, new = self.setup_roots(Path(d))
            (old / "etc/shadow").write_text("root:!:1:0:99999:7:::\n")
            before = (new / "etc/passwd").read_text()
            with self.assertRaises(ValueError):
                reinstalar.contas(old, new)
            self.assertEqual((new / "etc/passwd").read_text(), before)


if __name__ == "__main__":
    unittest.main()
