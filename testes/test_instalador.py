"""Testes da confirmação de aplicativos do sistema, sem instalar pacotes."""
import importlib.util
import subprocess
import sys
import types
import unittest
from pathlib import Path
from unittest.mock import MagicMock, patch

modulos = Path(__file__).resolve().parents[1] / 'pacotes/windos-instalador/raiz/usr/share/windos/instalador/modulos'
lib = types.ModuleType('libcalamares')
lib.globalstorage = MagicMock()
utils = types.ModuleType('libcalamares.utils')
utils.debug = utils.warning = utils.target_env_process_output = MagicMock()
with patch.dict(sys.modules, {'libcalamares': lib, 'libcalamares.utils': utils}):
    spec = importlib.util.spec_from_file_location('windos_sistema', modulos / 'windos-sistema/main.py')
    sistema = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sistema)


class MangoHud(unittest.TestCase):
    def setUp(self):
        lib.globalstorage.value.return_value = 'mangohud:debian'

    def test_ignora_se_nao_foi_pedido(self):
        lib.globalstorage.value.return_value = ''
        with patch.object(sistema.subprocess, 'run') as run:
            self.assertEqual(sistema.conferir_mangohud(Path('/teste'), []), [])
            run.assert_not_called()

    def test_avisa_se_faltou(self):
        with patch.object(sistema.subprocess, 'run', return_value=subprocess.CompletedProcess([], 1, '', '')):
            self.assertEqual(sistema.conferir_mangohud(Path('/teste'), ['MangoHud']), ['MangoHud'])

    def test_avisa_suporte_32_bits(self):
        with patch.object(sistema.subprocess, 'run', side_effect=[
                subprocess.CompletedProcess([], 0, 'installed', ''),
                subprocess.CompletedProcess([], 1, '', '')]):
            self.assertEqual(sistema.conferir_mangohud(Path('/teste'), ['MangoHud']),
                             [{'pt': 'MangoHud (suporte a 32 bits)', 'en': 'MangoHud (32-bit support)'}])

    def test_confirma_ambos(self):
        with patch.object(sistema.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, 'installed', '')):
            self.assertEqual(sistema.conferir_mangohud(Path('/teste'), ['MangoHud', 'Outro']), ['Outro'])


class Rede(unittest.TestCase):
    def test_interrompe_apenas_comandos_de_download(self):
        self.assertTrue(sistema.so_baixa(["apt-get", "--download-only", "install", "foo"]))
        self.assertTrue(sistema.so_baixa(["apt-get", "update"]))
        self.assertFalse(sistema.so_baixa(["apt-get", "install", "foo"]))
        app = ["windos-aplicativos", "instalar", "foo"]
        self.assertTrue(sistema.so_baixa(app, {"python3", "flatpak"}))
        self.assertFalse(sistema.so_baixa(app, {"python3", "apt-get", "https"}))
        self.assertFalse(sistema.so_baixa(app, {"python3", "apt-get", "dpkg"}))


if __name__ == '__main__':
    unittest.main()
