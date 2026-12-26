//! Ext2, ext3 e ext4, pela biblioteca `ext4-view`, que só sabe ler. O que o outro Linux não terminou de gravar (o diário do
//! disco) é levado em conta na memória, sem tocar no disco.

use super::volume::{Content, Disk, Entry, Id, Result, Trouble, Type, Volume};
use ext4_view::{Ext4, Ext4Error, Ext4Read, FileType, PathBuf};
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub struct Ext {
    disk: Arc<dyn Disk>,
    number: u64,
    pub uuid: String,
    pub label: String,
}

thread_local! {
    /// A biblioteca não passa de uma thread para outra: cada uma abre a sua, uma vez.
    static OPEN: RefCell<Option<(u64, Ext4)>> = const { RefCell::new(None) };
}

/// Solta o disco que esta thread deixou aberto.
pub fn close() {
    OPEN.take();
}

/// Lê em pedaços grandes, porque a biblioteca pede um bloco de cada vez.
struct Ahead {
    disk: Arc<dyn Disk>,
    at: u64,
    buffer: Vec<u8>,
}

const AHEAD: usize = 128 * 1024;

impl Ext4Read for Ahead {
    fn read(&mut self, at: u64, out: &mut [u8]) -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let have = |at: u64, me: &Self| {
            let start = usize::try_from(at.checked_sub(me.at)?).ok()?;
            Some(start..start.checked_add(out.len())?).filter(|r| r.end <= me.buffer.len())
        };
        if have(at, self).is_none() && out.len() <= AHEAD {
            let from = at / 4096 * 4096;
            self.buffer.resize(AHEAD + 4096, 0);
            self.at = from;
            if self.disk.read_at(from, &mut self.buffer).is_err() {
                // Perto do fim do disco, ou de um defeito: só o que foi pedido.
                self.buffer.clear();
            }
        }
        match have(at, self) {
            Some(r) => out.copy_from_slice(&self.buffer[r]),
            None => self.disk.read_at(at, out).map_err(|_| "leitura")?,
        }
        Ok(())
    }
}

impl From<Ext4Error> for Trouble {
    fn from(e: Ext4Error) -> Self {
        match e {
            Ext4Error::Io(_) => Trouble::Disk,
            Ext4Error::Encrypted => Trouble::Encrypted,
            Ext4Error::Incompatible(_) => Trouble::Unsupported,
            _ => Trouble::Damaged,
        }
    }
}

impl Ext {
    pub fn open(disk: Arc<dyn Disk>) -> Result<Ext> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let mut me = Ext { disk, number: NEXT.fetch_add(1, Ordering::Relaxed), uuid: String::new(), label: String::new() };
        let (uuid, label) = me.with(|fs| Ok((fs.uuid().to_string(), fs.label().to_str().unwrap_or_default().to_string())))?;
        (me.uuid, me.label) = (uuid, label);
        Ok(me)
    }

    fn with<T>(&self, f: impl FnOnce(&Ext4) -> Result<T>) -> Result<T> {
        let fs = OPEN.with_borrow_mut(|o| -> Result<Ext4> {
            match o {
                Some((n, fs)) if *n == self.number => Ok(fs.clone()),
                _ => {
                    let fs = Ext4::load(Box::new(Ahead { disk: self.disk.clone(), at: 0, buffer: Vec::new() }))?;
                    *o = Some((self.number, fs.clone()));
                    Ok(fs)
                }
            }
        })?;
        f(&fs)
    }
}

fn path(id: &Id) -> Result<PathBuf> {
    let Id::Path(p) = id else { return Err(Trouble::Damaged) };
    PathBuf::try_from(&p[..]).map_err(|_| Trouble::Damaged)
}

struct Open {
    file: ext4_view::File,
}

impl Content for Open {
    fn size(&self) -> u64 {
        self.file.metadata().len()
    }

    fn modified(&self) -> (i64, u32) {
        let t = self.file.metadata().modified();
        (t.seconds(), t.nanoseconds())
    }

    fn read(&mut self, at: u64, out: &mut [u8]) -> Result<usize> {
        if self.file.position() != at {
            self.file.seek_to(at)?;
        }
        let mut done = 0;
        while done < out.len() {
            match self.file.read_bytes(&mut out[done..])? {
                0 => break,
                n => done += n,
            }
        }
        Ok(done)
    }
}

impl Volume for Ext {
    fn root(&self) -> Id {
        Id::Path(Arc::from(&b"/"[..]))
    }

    fn list(&self, dir: &Id) -> Result<Vec<Entry>> {
        let path = path(dir)?;
        self.with(|fs| {
            let mut out = Vec::new();
            for e in fs.read_dir(&path)? {
                let e = e?;
                let name = e.file_name();
                let name: &[u8] = name.as_ref();
                if name == b"." || name == b".." {
                    continue;
                }
                let ty = match e.file_type()? {
                    FileType::Regular => Type::File,
                    FileType::Directory => Type::Dir,
                    FileType::Symlink => Type::Link,
                    _ => Type::Other,
                };
                // Sem o tamanho, o arquivo ainda aparece: se estiver mesmo com defeito, a cópia diz.
                let size = if ty == Type::File { e.metadata().map_or(0, |m| m.len()) } else { 0 };
                let full = e.path();
                let id = Id::Path(Arc::from(AsRef::<[u8]>::as_ref(&full)));
                out.push(Entry { name: String::from_utf8_lossy(name).into_owned(), id, ty, size, away: false, system: false });
            }
            Ok(out)
        })
    }

    fn open(&self, file: &Id) -> Result<Box<dyn Content + '_>> {
        let path = path(file)?;
        self.with(|fs| {
            // Só arquivo comum: abrir pelo caminho seguiria um atalho.
            if !matches!(fs.symlink_metadata(&path)?.file_type(), FileType::Regular) {
                return Err(Trouble::Unsupported);
            }
            Ok(Box::new(Open { file: fs.open(&path)? }) as Box<dyn Content>)
        })
    }
}
