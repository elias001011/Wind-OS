"""Redes sem executar nmcli nem alterar perfis."""
import importlib.machinery
import importlib.util
from pathlib import Path
from unittest.mock import patch
import unittest
import subprocess

arquivo = Path(__file__).resolve().parents[1] / "pacotes/windos-instalador/raiz/usr/share/windos/instalador/ajudante"
loader = importlib.machinery.SourceFileLoader("ajudante", str(arquivo))
spec = importlib.util.spec_from_loader(loader.name, loader)
ajudante = importlib.util.module_from_spec(spec)
loader.exec_module(ajudante)


class Redes(unittest.TestCase):
    def test_escapes(self):
        self.assertEqual(ajudante.campos(r"A\:B\\:wifi"), ["A:B\\", "wifi"])

    def test_falha_nao_apaga_perfil_salvo(self):
        antiga = "00000000-0000-0000-0000-000000000001"
        nova = "00000000-0000-0000-0000-000000000002"
        with patch.object(ajudante, "conexoes", side_effect=[{antiga:"rede"}, {antiga:"rede", nova:"rede"}]), patch.object(ajudante, "rodar", return_value=subprocess.CompletedProcess([], 1)) as rodar:
            self.assertFalse(ajudante.conectar({"rede":"rede","senha":"senha"})["certo"])
            self.assertEqual(rodar.call_args.args[-3:], ("delete", "uuid", nova))
            self.assertNotIn(antiga, rodar.call_args.args)

    def test_senha_com_quebra_recusada(self):
        with patch.object(ajudante, "rodar") as rodar:
            self.assertFalse(ajudante.conectar({"rede":"rede","senha":"a\nb"})["certo"])
            rodar.assert_not_called()
