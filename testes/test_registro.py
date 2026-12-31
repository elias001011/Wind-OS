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
        self.assertTrue(texto.startswith('$ apt-get '))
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

    def test_native_command_headers_are_bounded_and_never_show_arguments(self):
        log = """2026-12-31 - 03:48:34 [6]:     .. Running QList("rsync", "--secret", "private")
2026-12-31 - 03:48:34 [6]:     .. Running QList("chpasswd", "fake-password")
2026-12-31 - 03:48:35 [6]:     .. Running QList("mount", "private-path")
raw log fake-password
"""
        visible = registro.comandos_nativos(log)
        self.assertIn("Calamares: $ rsync", visible)
        self.assertIn("Calamares: $ mount", visible)
        self.assertNotIn("private", visible)
        self.assertNotIn("fake-password", visible)
        self.assertNotIn("chpasswd", visible)
        many = "\n".join(f"2026-12-31 - 03:48:{i%60:02d} [6]:     .. Running QList(\"rsync\", \"arg\")" for i in range(200))
        self.assertLessEqual(len(registro.comandos_nativos(many).splitlines()), 100)


if __name__ == '__main__':
    unittest.main()
