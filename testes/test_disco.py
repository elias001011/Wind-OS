"""Teste da escolha de tamanho, sem dispositivos de bloco nem permissões de administrador."""
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] /
                       'pacotes/windos-instalador/raiz/usr/share/windos/instalador'))
import disco


class TamanhoLivre(unittest.TestCase):
    inicio = disco.MIB
    total = 80_000 * disco.MIB
    tabela = {'vazios': [(inicio, total)]}

    def test_mantem_resto_livre(self):
        tamanho = 32_000 * disco.MIB
        escolha = {'inicio': self.inicio, 'livre': tamanho}
        with patch.object(disco, 'tabela', return_value=self.tabela):
            self.assertEqual(disco.abrir_lugar('/dev/teste', escolha, None), (self.inicio, tamanho))

    def test_escolha_antiga_e_tudo(self):
        self.assertEqual(disco.tamanho_livre(self.tabela, {'inicio': self.inicio}), (self.inicio, self.total))

    def test_recusa_tamanho_e_inicio_invalidos(self):
        for tamanho in (0, -1, 25, self.total + disco.MIB, 32_000 * disco.MIB + 1, '32000', True):
            with self.subTest(tamanho=tamanho), self.assertRaises(disco.Erro):
                disco.tamanho_livre(self.tabela, {'inicio': self.inicio, 'livre': tamanho})
        with self.assertRaises(disco.Erro):
            disco.tamanho_livre(self.tabela, {'inicio': 2 * disco.MIB, 'livre': self.total})

    def test_recusa_antes_de_soltar(self):
        escolha = {'modo': 'lugar', 'disco': '/dev/teste', 'marca': '', 'inicio': self.inicio, 'livre': self.total + disco.MIB}
        with patch.object(disco, 'conferir'), patch.object(disco, 'tabela', return_value=self.tabela), patch.object(disco, 'soltar') as soltar:
            with self.assertRaises(disco.Erro):
                disco.preparar(escolha)
            soltar.assert_not_called()


if __name__ == '__main__':
    unittest.main()
