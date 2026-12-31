"""Confere a cadeia de hashes depois da assinatura, sem chave secreta ou rede."""
import gzip
import hashlib
import importlib.util
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("verificar_repositorio", Path(__file__).resolve().parents[1] / "publicar/verificar-repositorio.py")
repositorio = importlib.util.module_from_spec(spec)
spec.loader.exec_module(repositorio)


class Repositorio(unittest.TestCase):
    def setUp(self):
        self.pasta = tempfile.TemporaryDirectory()
        self.addCleanup(self.pasta.cleanup)
        self.raiz = Path(self.pasta.name)
        self.deb = self.raiz / 'wind_1_amd64.deb'
        self.deb.write_bytes(b'pacote')
        soma = hashlib.sha256(b'pacote').hexdigest()
        (self.raiz / 'Packages.gz').write_bytes(gzip.compress(f'Filename: {self.deb.name}\nSize: 6\nSHA256: {soma}\n'.encode()))
        dados = (self.raiz / 'Packages.gz').read_bytes()
        self.release = f'Origin: Wind\nSHA256:\n {hashlib.sha256(dados).hexdigest()} {len(dados)} Packages.gz\n'
        self.assinatura = '[GNUPG:] VALIDSIG abc\n'

    def gpg(self, args, **_):
        if '--decrypt' in args:
            Path(args[args.index('--output') + 1]).write_text(self.release)
        return subprocess.CompletedProcess(args, 0, self.assinatura, '')

    def verificar(self):
        with patch.object(repositorio.subprocess, 'run', side_effect=self.gpg):
            return repositorio.verificar(self.raiz, self.raiz / 'wind.asc')

    def test_valido(self):
        self.assertEqual(self.verificar(), 1)

    def test_pacote_trocado_mesmo_tamanho(self):
        self.deb.write_bytes(b'outros')
        with self.assertRaises(repositorio.Erro):
            self.verificar()

    def test_pacote_extra_nao_assinado(self):
        (self.raiz / 'extra.deb').write_bytes(b'outros')
        with self.assertRaises(repositorio.Erro):
            self.verificar()

    def test_indice_trocado(self):
        (self.raiz / 'Packages.gz').write_bytes(b'outro')
        with self.assertRaises(repositorio.Erro):
            self.verificar()

    def test_assinatura_ausente(self):
        self.assinatura = ''
        with self.assertRaises(repositorio.Erro):
            self.verificar()


if __name__ == '__main__':
    unittest.main()
