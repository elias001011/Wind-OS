"""O registro é um resumo privado, limitado e sem entrada de comandos."""
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] /
                       'pacotes/windos-instalador/raiz/usr/share/windos/instalador'))
import registro


class Registro(unittest.TestCase):
    def setUp(self):
        self.pasta = tempfile.TemporaryDirectory()
        self.addCleanup(self.pasta.cleanup)
        self.path = Path(self.pasta.name)
        self.p = patch.object(registro, 'PASTA', self.path)
        self.p.start()
        self.addCleanup(self.p.stop)

    def test_nao_le_pasta_publica(self):
        self.path.chmod(0o775)
        (self.path / registro.ARQUIVO).write_text('segredo\n')
        registro.comando('apt-get', 'update')
        self.assertEqual(registro.ler(), '')
        self.assertEqual((self.path / registro.ARQUIVO).read_text(), 'segredo\n')

    def test_modo_0600_e_texto_sem_controles(self):
        with patch.object(registro, 'privada', return_value=True):
            registro.comando('apt-get', 'update\n\x1b')
            texto = registro.ler()
        self.assertRegex(texto, r'^\d\d:\d\d:\d\d \$ apt-get ')
        self.assertNotIn('\x1b', texto)
        self.assertEqual(texto.count('\n'), 1)
        self.assertEqual((self.path / registro.ARQUIVO).stat().st_mode & 0o777, 0o600)

    def test_le_so_final_limitado(self):
        with patch.object(registro, 'privada', return_value=True):
            (self.path / registro.ARQUIVO).write_text('inicio\n' + 'a' * registro.LIMITE + '\nfim\n')
            self.assertEqual(registro.ler(), 'fim\n')

    def test_recusa_link_simbolico(self):
        segredo = self.path / 'segredo'
        segredo.write_text('secreto')
        os.symlink(segredo, self.path / registro.ARQUIVO)
        with patch.object(registro, 'privada', return_value=True):
            self.assertEqual(registro.ler(), '')
            registro.comando('apt-get', 'update')
        self.assertEqual(segredo.read_text(), 'secreto')

    def test_native_commands_are_whole_bounded_and_never_show_secrets(self):
        log = """2026-12-31 - 03:48:34 [6]:     .. Running QList("rsync", "--password-file", "private")
2026-12-31 - 03:48:34 [6]:     .. Running QList("chpasswd", "fake-password")
2026-12-31 - 03:48:35 [6]:     .. Running QList("mount", "-t", "btrfs", "-o", "subvol=/@,noatime", "/dev/vda3", "/tmp/my root/") 
2026-12-31 - 03:48:36 [6]:     .. Running QList("mount", "$y$j9T$abc", "private")
2026-12-31 - 03:48:37 [6]:     .. Running QList("sync", "\\xff")
2026-12-31 - 03:48:38 [6]:     .. Running "usermod" "-p" "$y$j9T$abc" "ana"
raw log fake-password
"""
        visible = registro.comandos_nativos(log)
        self.assertIn("03:48:34 $ rsync …", visible)
        self.assertIn("$ mount -t btrfs -o subvol=/@,noatime /dev/vda3 '/tmp/my root/'\n", visible)
        self.assertIn("$ mount …", visible)
        self.assertIn("$ sync …", visible)
        for hidden in ("private", "fake-password", "chpasswd", "usermod", "j9T"):
            self.assertNotIn(hidden, visible)
        many = "\n".join(f"2026-12-31 - 03:48:{i%60:02d} [6]:     .. Running QList(\"rsync\", \"arg\")" for i in range(200))
        self.assertLessEqual(len(registro.comandos_nativos(many).splitlines()), 100)

    def test_both_sources_follow_the_clock_even_past_midnight(self):
        with patch.object(registro, 'ler_nativos', return_value='23:59:58 $ mount a\n00:00:03 $ rsync b\n'), \
             patch.object(registro, 'ler', return_value='23:59:50 $ sfdisk c\n00:00:01 $ sync\n'):
            self.assertEqual([x.split()[2] for x in registro.ler_comandos().splitlines()], ['sfdisk', 'mount', 'sync', 'rsync'])


if __name__ == '__main__':
    unittest.main()
