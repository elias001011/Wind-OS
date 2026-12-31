"""Teste da escolha de tamanho, sem dispositivos de bloco nem permissões de administrador."""
import sys
import tempfile
import os
import json
import subprocess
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
        with patch.object(disco, 'validar_alvo'), patch.object(disco, 'conferir'), patch.object(disco, 'tabela', return_value=self.tabela), patch.object(disco, 'soltar') as soltar:
            with self.assertRaises(disco.Erro):
                disco.preparar(escolha)
            soltar.assert_not_called()


class DiscoProtegido(unittest.TestCase):
    def bloco(self, tipo='disk', nome='/dev/teste', montado=None, filhos=None, ro=False):
        return {'name': nome, 'type': tipo, 'ro': ro, 'mountpoints': [montado], 'children': filhos or []}

    def verificar(self, b):
        with patch.object(disco, 'rodar', return_value=subprocess.CompletedProcess([], 0, json.dumps({'blockdevices': [b]}), '')):
            disco.validar_alvo('/dev/teste')

    def test_recusa_pendrive_por_tras_de_mapeador(self):
        mapa = self.bloco('crypt', '/dev/mapper/ventoy', '/run/live/medium')
        particao = self.bloco('part', '/dev/teste1', filhos=[mapa])
        b = self.bloco(filhos=[particao])
        self.assertTrue(disco.monta_sistema(b))
        with self.assertRaises(disco.Erro):
            self.verificar(b)

    def test_recusa_mapeador_ativo_e_somente_leitura(self):
        with self.assertRaises(disco.Erro):
            self.verificar(self.bloco(filhos=[self.bloco('lvm', '/dev/dm-0')]))
        with self.assertRaises(disco.Erro):
            self.verificar(self.bloco(ro=True))

    def test_aceita_disco_com_particao_normal(self):
        self.verificar(self.bloco(filhos=[self.bloco('part', '/dev/teste1')]))

    def test_recusa_particao_como_disco(self):
        with self.assertRaises(disco.Erro):
            self.verificar(self.bloco('part'))

    def test_nao_formata_particao_com_geometria_antiga(self):
        p = {"dev": "/dev/teste1", "inicio": 1024, "tamanho": 8192}
        with patch.object(disco, 'rodar'), patch.object(disco, 'tabela', return_value={"partes": [p]}), patch.object(disco.Path, 'exists', return_value=True), patch.object(disco, 'geometria', return_value=(1024, 4096)):
            with self.assertRaises(disco.Erro):
                disco.parte_em('/dev/teste', 1024)

    def test_soltar_falha_se_lsblk_falhar(self):
        with patch.object(disco, 'rodar', return_value=subprocess.CompletedProcess([], 1, '', '')):
            with self.assertRaises(disco.Erro):
                disco.soltar('/dev/teste')

    def test_swapoff_precisa_ter_sucesso(self):
        b = self.bloco(filhos=[self.bloco('part', '/dev/teste1', '[SWAP]')])
        with patch.object(disco, 'rodar', return_value=subprocess.CompletedProcess([], 0, json.dumps({'blockdevices': [b]}), '')), \
             patch.object(disco, 'exigir', side_effect=disco.Erro('falhou', 'failed')) as exigir:
            with self.assertRaises(disco.Erro):
                disco.soltar('/dev/teste')
            self.assertEqual(exigir.call_args.args[-2:], ('swapoff', '/dev/teste1'))


class Sondagem(unittest.TestCase):
    def test_nao_segue_links_ou_abre_fifo(self):
        with tempfile.TemporaryDirectory() as d:
            raiz = Path(d)
            (raiz / "etc").symlink_to("/etc")
            with self.assertRaises(OSError):
                disco.ler_sondagem(raiz, "etc/os-release")
            os.mkfifo(raiz / "fifo")
            with self.assertRaises(ValueError):
                disco.ler_sondagem(raiz, "fifo")

    def test_limite_e_prefixo(self):
        with tempfile.TemporaryDirectory() as d:
            raiz = Path(d)
            (raiz / "hiberfil.sys").write_bytes(b"hibr" + b"x" * 100)
            with self.assertRaises(ValueError):
                disco.ler_sondagem(raiz, "hiberfil.sys", 4)
            self.assertEqual(disco.ler_sondagem(raiz, "hiberfil.sys", 4, prefixo=True), b"hibr")


if __name__ == '__main__':
    unittest.main()
