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


class Plano(unittest.TestCase):
    """"Montar as partições": o plano é conferido inteiro antes de qualquer escrita."""
    G = 1024 * disco.MIB

    def setUp(self):
        g = self.G
        def p(n, inicio, tamanho, tipo):
            return {'dev': f'/dev/x{n}', 'inicio': inicio, 'tamanho': tamanho, 'tipo': tipo, 'uuid': str(n)}
        self.t = {'tipo': 'gpt', 'id': '', 'partes': [p(1, disco.MIB, g, disco.ESP), p(2, disco.MIB + g, 100 * g, 'dados'), p(3, disco.MIB + 101 * g, 50 * g, 'linux')],
                  'vazios': [(disco.MIB + 151 * g, 60 * g)]}
        self.fim = disco.MIB + 151 * g

    def raiz(self, inicio=None, tamanho=None, **mais):
        return {'inicio': self.fim if inicio is None else inicio, 'tamanho': tamanho or 40 * self.G, 'uso': '/', 'fs': 'btrfs'} | mais

    def nao(self, **plano):
        with self.subTest(**plano), self.assertRaises(disco.Erro):
            disco.planejar(self.t, plano)

    def test_aceita_criar_usar_e_juntar_espacos(self):
        g = self.G
        casa = {'inicio': self.fim + 40 * g, 'tamanho': 20 * g, 'uso': '/home', 'fs': 'ext4'}
        self.assertEqual([x['uso'] for x in disco.planejar(self.t, {'criar': [casa, self.raiz()]})['criar']], ['/', '/home'])
        disco.planejar(self.t, {'criar': [self.raiz()], 'usar': [{'dev': '/dev/x3', 'uso': '/home'}]})
        # A partição apagada e o vazio ao lado viram um espaço só.
        disco.planejar(self.t, {'apagar': ['/dev/x3'], 'criar': [self.raiz(self.fim - 50 * g, 110 * g)]})
        disco.planejar(self.t, {'diminuir': [{'dev': '/dev/x2', 'novo': 60 * g}], 'apagar': ['/dev/x3'], 'criar': [self.raiz(disco.MIB + 61 * g, 150 * g)]})

    def test_recusa_o_que_nao_cabe_ou_se_sobrepoe(self):
        g = self.G
        self.nao(criar=[self.raiz(tamanho=61 * g)])
        self.nao(criar=[self.raiz(self.fim - g)])
        self.nao(criar=[self.raiz(), {'inicio': self.fim + 39 * g, 'tamanho': 10 * g, 'uso': '/home', 'fs': 'ext4'}])
        self.nao(criar=[self.raiz(tamanho=40 * g + 1)])
        self.nao(criar=[self.raiz(tamanho=10 * g)])
        self.nao(criar=[self.raiz(fs='ntfs')])
        self.nao(criar=[self.raiz(uso='/etc')])

    def test_exige_um_sistema_e_usos_sem_repetir(self):
        g = self.G
        self.nao()
        self.nao(criar=[{'inicio': self.fim, 'tamanho': 20 * g, 'uso': '/home', 'fs': 'ext4'}])
        self.nao(criar=[self.raiz(tamanho=30 * g), self.raiz(self.fim + 30 * g, 30 * g)])
        self.nao(criar=[self.raiz(tamanho=30 * g), {'inicio': self.fim + 30 * g, 'tamanho': g, 'uso': '/home', 'fs': 'ext4'}], usar=[{'dev': '/dev/x3', 'uso': '/home'}])

    def test_protege_a_partida_e_o_que_nao_existe(self):
        self.nao(apagar=['/dev/x1'], criar=[self.raiz()])
        self.nao(usar=[{'dev': '/dev/x1', 'uso': '/home'}], criar=[self.raiz()])
        self.nao(apagar=['/dev/y9'], criar=[self.raiz()])
        self.nao(apagar=['/dev/x3'], usar=[{'dev': '/dev/x3', 'uso': '/home'}], criar=[self.raiz()])
        self.nao(usar=[{'dev': '/dev/x3', 'uso': '/'}], criar=[self.raiz()])
        self.nao(zerar=True, apagar=['/dev/x3'], criar=[self.raiz()])
        self.nao(diminuir=[{'dev': '/dev/x2', 'novo': 101 * self.G}], criar=[self.raiz()])

    def test_recusa_antes_de_soltar(self):
        escolha = {'modo': 'montar', 'disco': '/dev/x', 'marca': '', 'criar': [self.raiz(tamanho=61 * self.G)]}
        with patch.object(disco, 'validar_alvo'), patch.object(disco, 'conferir'), patch.object(disco, 'tabela', return_value=self.t), patch.object(disco, 'soltar') as soltar:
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
