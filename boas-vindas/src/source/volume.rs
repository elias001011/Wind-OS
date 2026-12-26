//! O que todo disco de origem oferece, seja qual for o formato: listar pastas e ler arquivos. Escrever não existe aqui.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trouble {
    /// O disco não conseguiu ler esse pedaço.
    Disk,
    /// O que está escrito ali não faz sentido.
    Damaged,
    /// Protegido com a senha da conta de lá.
    Encrypted,
    /// Guardado em um formato que só o sistema de lá lê.
    Unsupported,
    /// Só na nuvem: no disco há apenas o nome.
    Away,
}

pub type Result<T> = std::result::Result<T, Trouble>;

impl From<std::io::Error> for Trouble {
    fn from(_: std::io::Error) -> Self {
        Trouble::Disk
    }
}

/// Onde um arquivo ou pasta está, do jeito que cada formato sabe achar.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Id {
    /// Número da subdivisão do disco e do arquivo nela.
    Number(u64, u64),
    /// Caminho desde a raiz. Os nomes no Linux são bytes, e nem sempre texto.
    Path(Arc<[u8]>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    File,
    Dir,
    /// Atalho para outro lugar. Nunca é seguido.
    Link,
    /// Aparelhos e afins, que não guardam nada.
    Other,
}

/// Uma linha da lista de uma pasta.
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub id: Id,
    pub ty: Type,
    pub size: u64,
    /// O conteúdo está só na nuvem.
    pub away: bool,
    /// Escondido de propósito pelo sistema de lá.
    pub system: bool,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.ty == Type::Dir
    }
}

/// O conteúdo de um arquivo aberto.
pub trait Content {
    fn size(&self) -> u64;
    /// Segundos desde 1970 e nanossegundos.
    fn modified(&self) -> (i64, u32);
    /// Lê a partir de `at` e diz quantos bytes vieram. Zero, só no fim do arquivo.
    fn read(&mut self, at: u64, out: &mut [u8]) -> Result<usize>;
}

/// Limite do que se lê inteiro na memória.
const SMALL: u64 = 1 << 30;

pub trait Volume: Send + Sync {
    fn root(&self) -> Id;
    fn list(&self, dir: &Id) -> Result<Vec<Entry>>;
    fn open(&self, file: &Id) -> Result<Box<dyn Content + '_>>;

    /// É um disco do Windows?
    fn windows(&self) -> bool {
        false
    }

    /// Os dois nomes são o mesmo arquivo? No Windows, maiúsculas não contam.
    fn same(&self, a: &str, b: &str) -> bool {
        a == b
    }

    fn find(&self, dir: &Id, name: &str) -> Result<Option<Entry>> {
        Ok(self.list(dir)?.into_iter().find(|e| self.same(&e.name, name)))
    }

    /// Segue um caminho a partir de uma pasta, sem passar por atalhos nem subir de nível.
    fn walk(&self, dir: &Id, path: &str) -> Result<Option<Entry>> {
        let mut last: Option<Entry> = None;
        for name in path.split('/').filter(|n| !n.is_empty() && *n != ".") {
            let at = match &last {
                None => dir,
                Some(e) if e.is_dir() => &e.id,
                Some(_) => return Ok(None),
            };
            if name == ".." {
                return Ok(None);
            }
            let Some(e) = self.find(at, name)? else { return Ok(None) };
            last = Some(e);
        }
        Ok(last)
    }

    /// Lê um arquivo inteiro para a memória, se for pequeno o bastante.
    fn small_file(&self, file: &Id, most: u64) -> Result<Vec<u8>> {
        let mut c = self.open(file)?;
        if c.size() > most.min(SMALL) {
            return Err(Trouble::Unsupported);
        }
        let mut b = vec![0; c.size() as usize];
        let mut at = 0;
        while at < b.len() {
            match c.read(at as u64, &mut b[at..])? {
                0 => return Err(Trouble::Damaged),
                n => at += n,
            }
        }
        Ok(b)
    }

    /// Um arquivo de texto pelo caminho. Sem ele, ou se não der para ler, é como se estivesse vazio.
    fn text(&self, dir: &Id, path: &str) -> Option<String> {
        let e = self.walk(dir, path).ok()?.filter(|e| e.ty == Type::File)?;
        Some(String::from_utf8_lossy(&self.small_file(&e.id, 4 << 20).ok()?).into_owned())
    }
}

/// De onde os bytes vêm: a partição, ou um pedaço dela.
pub trait Disk: Send + Sync {
    fn read_at(&self, at: u64, out: &mut [u8]) -> Result<()>;
}

impl Disk for File {
    fn read_at(&self, at: u64, out: &mut [u8]) -> Result<()> {
        Ok(self.read_exact_at(out, at)?)
    }
}

// Números escritos do menor byte para o maior, como em todos estes formatos.

pub fn bytes(b: &[u8], at: usize, len: usize) -> Result<&[u8]> {
    at.checked_add(len).and_then(|end| b.get(at..end)).ok_or(Trouble::Damaged)
}

pub fn u16_at(b: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(bytes(b, at, 2)?.try_into().unwrap()))
}

pub fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(bytes(b, at, 4)?.try_into().unwrap()))
}

pub fn u64_at(b: &[u8], at: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(bytes(b, at, 8)?.try_into().unwrap()))
}
