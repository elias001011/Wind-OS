"""Conferências da recuperação sem montar discos, sem root e sem chroot."""
import contextlib
import tempfile
import unittest
import sys
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] /
                       'pacotes/windos-instalador/raiz/usr/share/windos/instalador'))
import recuperacao


class Recuperacao(unittest.TestCase):
    uuid = "12345678-1234-1234-1234-123456789012"

    def setUp(self):
        self.pasta = tempfile.TemporaryDirectory()
        self.addCleanup(self.pasta.cleanup)
        self.raiz = Path(self.pasta.name)
        (self.raiz / 'etc').mkdir()
        (self.raiz / 'etc/group').write_text("sudo:x:27:elias\n")
        (self.raiz / 'etc/shadow').write_text("elias:$6$fake:1:2:3:4:5:6:7\n")
        recuperacao.aberto.clear()
        recuperacao.erradas.clear()
        recuperacao.tarefa["andando"] = False
        self.addCleanup(recuperacao.aberto.clear)
        self.addCleanup(recuperacao.erradas.clear)
        self.addCleanup(recuperacao.tarefa.__setitem__, "andando", False)

    def test_nao_segue_atalhos(self):
        (self.raiz / 'etc/shadow').unlink()
        (self.raiz / 'etc/shadow').symlink_to('/etc/shadow')
        with self.assertRaises(OSError):
            list(recuperacao.administradores(self.raiz))

    def test_nao_segue_atalho_de_diretorio(self):
        (self.raiz / 'outro').symlink_to('/etc', target_is_directory=True)
        with self.assertRaises(OSError):
            recuperacao.ler_sem_atalhos(self.raiz, 'outro/shadow')

    def test_recusa_arquivo_grande(self):
        with self.assertRaises(ValueError):
            recuperacao.ler_sem_atalhos(self.raiz, 'etc/group', 1)

    def test_monta_apenas_depois_de_conferir_senha(self):
        with patch.object(recuperacao, 'sistemas', return_value=[{'uuid': self.uuid}]),              patch.object(recuperacao, 'somente_leitura', side_effect=lambda *_: contextlib.nullcontext(self.raiz)) as ler,              patch.object(recuperacao, 'montar') as montar,              patch.object(recuperacao, 'crypt', return_value='errada'),              patch.object(recuperacao.time, 'sleep'):
            self.assertEqual(recuperacao.entrar({'sistema':self.uuid, 'senha':'errada'}), {'certo': False})
            ler.assert_called_once_with('/dev/disk/by-uuid/' + self.uuid, 'subvol=@')
            montar.assert_not_called()
        with patch.object(recuperacao, 'sistemas', return_value=[{'uuid': self.uuid}]),              patch.object(recuperacao, 'somente_leitura', side_effect=lambda *_: contextlib.nullcontext(self.raiz)),              patch.object(recuperacao, 'montar') as montar,              patch.object(recuperacao, 'ALVO', self.raiz),              patch.object(recuperacao, 'crypt', return_value='$6$fake'),              patch.object(recuperacao.time, 'sleep'):
            self.assertEqual(recuperacao.entrar({'sistema':self.uuid, 'senha':'certa'}), {'certo': True})
            montar.assert_called_once_with(self.uuid)

    def test_cache_nao_segue_atalho_intermediario(self):
        home = self.raiz / "home/pessoa"
        home.mkdir(parents=True)
        elsewhere = self.raiz / "outro/share/Trash"
        elsewhere.mkdir(parents=True)
        (home / ".local").symlink_to(self.raiz / "outro", target_is_directory=True)
        with patch.object(recuperacao, 'ALVO', self.raiz):
            self.assertEqual(recuperacao.lixeiras(), [])

    def test_terminal_aberto_bloqueia_troca(self):
        with patch.object(recuperacao, 'terminal_aberto', return_value=True), patch.object(recuperacao, 'soltar') as soltar:
            self.assertFalse(recuperacao.sair()['certo'])
            self.assertFalse(recuperacao.entrar({'sistema':self.uuid, 'senha':'certa'})['certo'])
            self.assertFalse(recuperacao.comecar(lambda: None)['certo'])
            soltar.assert_not_called()

    def test_nao_desmonta_durante_operacao(self):
        recuperacao.tarefa['andando'] = True
        with patch.object(recuperacao, 'soltar') as soltar:
            self.assertFalse(recuperacao.sair()['certo'])
            self.assertFalse(recuperacao.entrar({'sistema':self.uuid, 'senha':'certa'})['certo'])
            self.assertFalse(recuperacao.reiniciar({})['certo'])
            soltar.assert_not_called()


if __name__ == '__main__':
    unittest.main()
