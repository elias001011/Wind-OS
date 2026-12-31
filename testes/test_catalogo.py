"""As origens do catálogo e os ajustes são conferidos sem apt nem alterações no computador."""
import runpy
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
catalogo = runpy.run_path(ROOT / "pacotes/windos-aplicativos/raiz/usr/bin/windos-aplicativos")
origem = catalogo["origem_apt"]
script = ROOT / "pacotes/windos-ajustes/raiz/usr/bin/windos-ajustes"


def pacote(*origens):
    return SimpleNamespace(candidate=SimpleNamespace(origins=[SimpleNamespace(origin=o, archive="stable", trusted=t, site="example.org") for o, t in origens]))


class Catalogo(unittest.TestCase):
    def test_confere_todos_os_pacotes(self):
        app = {"apt": ["a", "b"]}
        self.assertIsNone(origem(app, {"a": pacote(("Debian", True)), "b": pacote(("Debian", True))}))
        with self.assertRaises(catalogo["Erro"]):
            origem(app, {"a": pacote(("Debian", True)), "b": pacote(("Outro", True))})
        with self.assertRaises(catalogo["Erro"]):
            origem(app, {"a": pacote(("Debian", True)), "b": pacote(("Debian", False))})
        with self.assertRaises(catalogo["Erro"]):
            origem(app, {"a": pacote(("Debian", True), ("Outro", True)), "b": pacote(("Debian", True))})

    def test_nao_inicia_apt_com_pedido_online_no_pendrive(self):
        with patch.object(subprocess, "run") as run, self.assertRaises(catalogo["Erro"]):
            catalogo["instalar"]({"x": "flathub"}, {"x": {"flatpak": "x"}}, "/tmp")
        run.assert_not_called()

    def test_preserva_links_e_nao_muda_ajuste_parcialmente(self):
        with tempfile.TemporaryDirectory() as t:
            import os
            base = Path(t)
            (base / "etc/systemd/zram-generator.conf.d").mkdir(parents=True)
            custom = base / "etc/systemd/zram-generator.conf.d/windos.conf"
            custom.symlink_to("/outro")
            env = os.environ | {"WINDOS_RAIZ": t}
            r = subprocess.run(["sh", script, "desligar", "zram"], env=env, capture_output=True)
            self.assertNotEqual(r.returncode, 0)
            self.assertFalse((base / "etc/systemd/zram-generator.conf").exists())
            self.assertEqual(custom.readlink(), Path("/outro"))
            r = subprocess.run(["sh", script, "desligar", ".*"], env=env, capture_output=True)
            self.assertNotEqual(r.returncode, 0)
