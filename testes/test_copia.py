"""Uma troca interrompida nunca apaga o sistema anterior (simulação, sem discos)."""
import importlib.machinery
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

arquivo = Path(__file__).resolve().parents[1] / "pacotes/windos-copia/raiz/usr/bin/windos-copia"
loader = importlib.machinery.SourceFileLoader("copia", str(arquivo))
spec = importlib.util.spec_from_loader(loader.name, loader)
copia = importlib.util.module_from_spec(spec)
loader.exec_module(copia)


class Troca(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        topo = Path(tmp.name)
        self.pasta = topo / "@copias/2026-12-31_10-00-00"
        self.pasta.mkdir(parents=True)
        self.sobra = topo / "@novo"
        self.sobra.mkdir()
        self.info = self.pasta / "info"
        self.info.write_text("tipo=voltar\nraiz_antes=256\n")
        self.enterContext(patch.object(copia, "TOPO", topo))
        self.enterContext(patch.object(copia, "COPIAS", topo / "@copias"))

    def test_depois_da_troca_preserva_raiz_original(self):
        with patch.object(copia, "rodar", side_effect=["257\n", "256\n"]) as rodar:
            copia.tirar_pela_metade()
        self.assertTrue((self.pasta / "sistema").is_dir())
        self.assertEqual(rodar.call_count, 2)

    def test_antes_da_troca_apaga_so_a_preparacao(self):
        with patch.object(copia, "rodar", side_effect=["256\n", "257\n", ""]) as rodar:
            copia.tirar_pela_metade()
        self.assertEqual(rodar.call_args.args[-1], str(self.sobra))
        self.assertEqual(rodar.call_args.args[:4], ("btrfs", "subvolume", "delete", "--recursive"))
        self.assertFalse(self.pasta.exists())

    def test_sem_id_nao_adivinha(self):
        self.info.write_text("tipo=reinstalar\n")
        with patch.object(copia, "rodar", side_effect=["256\n", "257\n"]) as rodar:
            copia.tirar_pela_metade()
        self.assertTrue(self.sobra.is_dir())
        self.assertEqual(rodar.call_count, 2)

    def test_sem_registro_nao_apaga(self):
        self.info.unlink()
        with patch.object(copia, "rodar") as rodar:
            copia.tirar_pela_metade()
        rodar.assert_not_called()
        self.assertTrue(self.sobra.is_dir())
