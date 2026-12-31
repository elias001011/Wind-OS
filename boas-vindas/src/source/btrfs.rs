//! Leitura de um disco Btrfs, sem montar nada: o padrão do Fedora, do openSUSE e do CachyOS.
//!
//! Vale para o que há em um computador pessoal: um disco só, com ou sem cópia dobrada dos índices, com subvolumes e com
//! compressão. Vários discos juntos ficam de fora. Tudo o que vem do disco é conferido antes de usar.

use super::volume::{Content, Disk, Entry, Id, Result, Trouble, Type, Volume, bytes, u16_at, u32_at, u64_at};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

const SUPER: u64 = 64 * 1024;
const MAGIC: &[u8] = b"_BHRfS_M";

// Tipos de item nos índices.
const INODE: u8 = 1;
const DIR_INDEX: u8 = 96;
const EXTENT: u8 = 108;
const ROOT_ITEM: u8 = 132;
const CHUNK: u8 = 228;

/// O subvolume de cima de todos, e a pasta principal de cada um.
const TOP: u64 = 5;
const FIRST: u64 = 256;
/// Quantos nós dos índices ficam na memória: 8 MB, no tamanho de sempre.
const KEPT: usize = 512;

type Key = (u64, u8, u64);

fn key_at(b: &[u8], at: usize) -> Result<Key> {
    Ok((u64_at(b, at)?, bytes(b, at + 8, 1)?[0], u64_at(b, at + 9)?))
}

/// Um trecho dos endereços internos e onde ele fica no disco. Quando há cópia, são dois lugares.
struct Chunk {
    start: u64,
    len: u64,
    at: Vec<u64>,
}

pub struct Btrfs {
    disk: Arc<dyn Disk>,
    node: usize,
    sector: usize,
    /// Só o CRC-32C é conferido. Os outros jeitos são raros.
    crc: bool,
    chunks: Vec<Chunk>,
    root: (u64, u8),
    trees: Mutex<HashMap<u64, (u64, u8)>>,
    nodes: Mutex<HashMap<u64, Arc<Vec<u8>>>>,
    pub uuid: String,
    pub label: String,
}

impl Btrfs {
    pub fn open(disk: Arc<dyn Disk>) -> Result<Btrfs> {
        let mut s = vec![0; 4096];
        disk.read_at(SUPER, &mut s)?;
        if &s[64..72] != MAGIC {
            return Err(Trouble::Unsupported);
        }
        let (devices, sector, node) = (u64_at(&s, 0x88)?, u32_at(&s, 0x90)?, u32_at(&s, 0x94)?);
        // Marcas do que quem lê precisa conhecer. Fora destas, o formato mudou.
        const KNOWN: u64 = 0x1 | 0x2 | 0x4 | 0x8 | 0x10 | 0x20 | 0x40 | 0x100 | 0x200 | 0x400;
        if devices != 1 || u64_at(&s, 0xbc)? & !KNOWN != 0 {
            return Err(Trouble::Unsupported);
        }
        let sizes_ok = |n: u32| n.is_power_of_two() && (4096..=65536).contains(&n);
        if !sizes_ok(sector) || !sizes_ok(node) {
            return Err(Trouble::Damaged);
        }
        let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let id = hex(&s[0x20..0x30]);
        let label = s[0x12b..0x22b].split(|b| *b == 0).next().unwrap_or_default();
        let mut me = Btrfs {
            disk,
            node: node as usize,
            sector: sector as usize,
            // Nos testes, sem a conferência um disco estragado chega mais fundo.
            crc: u16_at(&s, 0xc4)? == 0 && !(cfg!(debug_assertions) && std::env::var_os("SEM_SOMA").is_some()),
            chunks: Vec::new(),
            root: (u64_at(&s, 0x50)?, s[0xc6]),
            trees: Mutex::default(),
            nodes: Mutex::default(),
            uuid: [&id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]].join("-"),
            label: String::from_utf8_lossy(label).into_owned(),
        };
        // Um pedaço da tabela de endereços vem aqui, para achar o resto dela.
        let table = bytes(&s, 0x32b, (u32_at(&s, 0xa0)? as usize).min(2048))?;
        let mut at = 0;
        while at < table.len() {
            let key = key_at(table, at)?;
            let c = chunk(key.2, table.get(at + 17..).ok_or(Trouble::Damaged)?)?;
            at += 17 + 48 + 32 * u16_at(table, at + 17 + 44)? as usize;
            me.chunks.push(c);
        }
        let mut all = Vec::new();
        me.each((u64_at(&s, 0x58)?, s[0xc7]), (FIRST, CHUNK, 0), (FIRST, CHUNK, u64::MAX), &mut |k, b| {
            all.push(chunk(k.2, b)?);
            Ok(())
        })?;
        all.sort_by_key(|c| c.start);
        me.chunks = all;
        me.tree(TOP)?;
        Ok(me)
    }

    /// Lê de um endereço interno. `copy` escolhe entre os lugares onde ele está.
    fn read_from(&self, mut at: u64, mut out: &mut [u8], copy: usize) -> Result<()> {
        while !out.is_empty() {
            let c = self.chunks.iter().find(|c| at >= c.start && at - c.start < c.len).ok_or(Trouble::Damaged)?;
            let inner = at - c.start;
            let n = (c.len - inner).min(out.len() as u64) as usize;
            let place = c.at.get(copy).ok_or(Trouble::Damaged)?.checked_add(inner).ok_or(Trouble::Damaged)?;
            let (now, rest) = out.split_at_mut(n);
            self.disk.read_at(place, now)?;
            (out, at) = (rest, at.checked_add(n as u64).ok_or(Trouble::Damaged)?);
        }
        Ok(())
    }

    fn data(&self, at: u64, out: &mut [u8]) -> Result<()> {
        self.read_from(at, out, 0).or_else(|e| self.read_from(at, out, 1).map_err(|_| e))
    }

    fn load(&self, at: u64, level: u8) -> Result<Arc<Vec<u8>>> {
        if let Some(n) = self.nodes.lock().unwrap().get(&at) {
            return Ok(n.clone());
        }
        let mut b = vec![0; self.node];
        let mut good = |copy| -> Result<()> {
            self.read_from(at, &mut b, copy)?;
            let sum_ok = !self.crc || u32_at(&b, 0)? == crc32c(&b[32..]);
            if sum_ok && u64_at(&b, 48)? == at && b[100] == level { Ok(()) } else { Err(Trouble::Damaged) }
        };
        good(0).or_else(|e| good(1).map_err(|_| e))?;
        let b = Arc::new(b);
        let mut kept = self.nodes.lock().unwrap();
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(at, b.clone());
        Ok(b)
    }

    /// Passa por cada item do índice entre as duas chaves, na ordem.
    fn each(&self, (at, level): (u64, u8), from: Key, to: Key, f: &mut dyn FnMut(Key, &[u8]) -> Result<()>) -> Result<()> {
        self.each_once((at, level), from, to, f, &mut HashSet::new())
    }

    fn each_once(&self, (at, level): (u64, u8), from: Key, to: Key,
        f: &mut dyn FnMut(Key, &[u8]) -> Result<()>, seen: &mut HashSet<u64>) -> Result<()> {
        if level > 8 || seen.len() >= 1_000_000 || !seen.insert(at) {
            return Err(Trouble::Damaged);
        }
        let b = self.load(at, level)?;
        let count = u32_at(&b, 96)? as usize;
        let step = if level == 0 { 25 } else { 33 };
        if count > (self.node - 101) / step {
            return Err(Trouble::Damaged);
        }
        // O primeiro lugar que pode ter a chave. Nos nós de cima, é o anterior ao que passa dela.
        let (mut low, mut high) = (0, count);
        while low < high {
            let mid = (low + high) / 2;
            if key_at(&b, 101 + mid * step)? < from { low = mid + 1 } else { high = mid }
        }
        if level > 0 && low > 0 && (low == count || key_at(&b, 101 + low * step)? > from) {
            low -= 1;
        }
        for i in low..count {
            let line = 101 + i * step;
            let key = key_at(&b, line)?;
            if key > to {
                break;
            }
            if level == 0 {
                let (start, len) = (u32_at(&b, line + 17)? as usize, u32_at(&b, line + 21)? as usize);
                f(key, bytes(&b, 101 + start, len)?)?;
            } else {
                self.each_once((u64_at(&b, line + 17)?, level - 1), from, to, f, seen)?;
            }
        }
        Ok(())
    }

    /// Onde começa o índice de um subvolume.
    fn tree(&self, id: u64) -> Result<(u64, u8)> {
        if let Some(t) = self.trees.lock().unwrap().get(&id) {
            return Ok(*t);
        }
        let mut found = None;
        self.each(self.root, (id, ROOT_ITEM, 0), (id, ROOT_ITEM, u64::MAX), &mut |_, b| {
            found = Some((u64_at(b, 176)?, bytes(b, 238, 1)?[0]));
            Ok(())
        })?;
        let t = found.ok_or(Trouble::Damaged)?;
        self.trees.lock().unwrap().insert(id, t);
        Ok(t)
    }

    fn node_of(&self, tree: u64, file: u64) -> Result<Node> {
        let mut out = Err(Trouble::Damaged);
        self.each(self.tree(tree)?, (file, INODE, 0), (file, INODE, 0), &mut |_, b| {
            out = Ok(Node { size: u64_at(b, 16)?, mode: u32_at(b, 52)?, modified: (u64_at(b, 136)? as i64, u32_at(b, 144)?) });
            Ok(())
        })?;
        out
    }
}

struct Node {
    size: u64,
    mode: u32,
    modified: (i64, u32),
}

fn chunk(start: u64, b: &[u8]) -> Result<Chunk> {
    // Espalhado por discos: só faz sentido com todos eles.
    const SPREAD: u64 = 0x8 | 0x10 | 0x40 | 0x80 | 0x100 | 0x200 | 0x400;
    if u64_at(b, 24)? & SPREAD != 0 {
        return Err(Trouble::Unsupported);
    }
    let len = u64_at(b, 0)?;
    start.checked_add(len).ok_or(Trouble::Damaged)?;
    let at = (0..u16_at(b, 44)?.min(2) as usize).map(|i| u64_at(b, 48 + 32 * i + 8)).collect::<Result<_>>()?;
    Ok(Chunk { start, len, at })
}

/// Um pedaço do conteúdo de um arquivo.
#[derive(Clone)]
struct Extent {
    /// Onde começa no arquivo, e quanto vale dele.
    start: u64,
    len: u64,
    packed: u8,
    kind: Place,
}

#[derive(Clone)]
enum Place {
    /// Guardado junto do índice, com o tamanho depois de aberto.
    Inside(Vec<u8>, usize),
    /// Endereço e tamanho no disco, tamanho depois de aberto e onde este pedaço começa nele.
    Outside {
        at: u64,
        stored: u64,
        plain: u64,
        skip: u64,
    },
    Zeros,
}

/// O maior pedaço comprimido que o formato permite, com folga.
const MOST_PACKED: u64 = 1 << 20;

struct Open<'a> {
    volume: &'a Btrfs,
    node: Node,
    extents: Vec<Extent>,
    /// O último pedaço comprimido já aberto.
    last: Option<(usize, Vec<u8>)>,
}

impl Open<'_> {
    fn unpacked(&mut self, i: usize) -> Result<&[u8]> {
        if self.last.as_ref().is_none_or(|(n, _)| *n != i) {
            let e = &self.extents[i];
            let plain = match &e.kind {
                Place::Inside(b, size) => unpack(e.packed, b, *size, self.volume.sector)?,
                Place::Outside { at, stored, plain, .. } => {
                    if *stored > MOST_PACKED || *plain > MOST_PACKED {
                        return Err(Trouble::Damaged);
                    }
                    let mut b = vec![0; *stored as usize];
                    self.volume.data(*at, &mut b)?;
                    unpack(e.packed, &b, *plain as usize, self.volume.sector)?
                }
                Place::Zeros => Vec::new(),
            };
            self.last = Some((i, plain));
        }
        Ok(&self.last.as_ref().unwrap().1)
    }
}

impl Content for Open<'_> {
    fn size(&self) -> u64 {
        self.node.size
    }

    fn modified(&self) -> (i64, u32) {
        self.node.modified
    }

    fn read(&mut self, at: u64, out: &mut [u8]) -> Result<usize> {
        let len = self.node.size.saturating_sub(at).min(out.len() as u64) as usize;
        let out = &mut out[..len];
        // Onde não há pedaço nenhum, são zeros.
        out.fill(0);
        let end = at + len as u64;
        let first = self.extents.partition_point(|e| e.start + e.len <= at);
        for i in first..self.extents.len() {
            let e = self.extents[i].clone();
            if e.start >= end {
                break;
            }
            let (from, to) = (e.start.max(at), (e.start + e.len).min(end));
            let piece = &mut out[(from - at) as usize..(to - at) as usize];
            let inner = from - e.start;
            match e.kind {
                Place::Zeros => {}
                Place::Outside { at, skip, .. } if e.packed == 0 => {
                    self.volume.data(at.checked_add(skip).and_then(|a| a.checked_add(inner)).ok_or(Trouble::Damaged)?, piece)?
                }
                ref kind => {
                    let skip = if let Place::Outside { skip, .. } = kind { *skip } else { 0 };
                    let n = piece.len();
                    let b = self.unpacked(i)?;
                    piece.copy_from_slice(bytes(b, skip.checked_add(inner).ok_or(Trouble::Damaged)? as usize, n)?);
                }
            }
        }
        Ok(len)
    }
}

fn number(id: &Id) -> Result<(u64, u64)> {
    if let Id::Number(a, b) = id { Ok((*a, *b)) } else { Err(Trouble::Damaged) }
}

impl Volume for Btrfs {
    fn root(&self) -> Id {
        Id::Number(TOP, FIRST)
    }

    fn list(&self, dir: &Id) -> Result<Vec<Entry>> {
        let (tree, dir) = number(dir)?;
        let mut out = Vec::new();
        self.each(self.tree(tree)?, (dir, DIR_INDEX, 0), (dir, DIR_INDEX, u64::MAX), &mut |_, b| {
            let (id, ty, _) = key_at(b, 0)?;
            let name = bytes(b, 30, u16_at(b, 27)? as usize)?;
            let id = match ty {
                // Um subvolume dentro deste parece uma pasta.
                ROOT_ITEM => Id::Number(id, FIRST),
                INODE => Id::Number(tree, id),
                _ => return Ok(()),
            };
            let ty = match b[29] & 0x7f {
                1 => Type::File,
                2 => Type::Dir,
                7 => Type::Link,
                _ => Type::Other,
            };
            out.push(Entry { name: String::from_utf8_lossy(name).into_owned(), id, ty, size: 0, away: false, system: false });
            Ok(())
        })?;
        for e in out.iter_mut().filter(|e| e.ty == Type::File) {
            let (tree, file) = number(&e.id)?;
            // Sem o tamanho, o arquivo ainda aparece: se estiver mesmo com defeito, a cópia diz.
            e.size = self.node_of(tree, file).map_or(0, |n| n.size);
        }
        Ok(out)
    }

    fn open(&self, file: &Id) -> Result<Box<dyn Content + '_>> {
        let (tree, file) = number(file)?;
        let node = self.node_of(tree, file)?;
        if node.mode & 0o170_000 != 0o100_000 {
            return Err(Trouble::Unsupported);
        }
        let mut extents: Vec<Extent> = Vec::new();
        self.each(self.tree(tree)?, (file, EXTENT, 0), (file, EXTENT, u64::MAX), &mut |k, b| {
            let (plain, packed) = (u64_at(b, 8)?, bytes(b, 16, 1)?[0]);
            // Outra marca é de um jeito de guardar que não existe por aí.
            if bytes(b, 17, 3)? != [0; 3] {
                return Err(Trouble::Unsupported);
            }
            let (len, kind) = match bytes(b, 20, 1)?[0] {
                0 => {
                    let inside = b.get(21..).ok_or(Trouble::Damaged)?.to_vec();
                    if plain > MOST_PACKED {
                        return Err(Trouble::Damaged);
                    }
                    (plain, Place::Inside(inside, plain as usize))
                }
                ty @ 1..=2 => {
                    let at = u64_at(b, 21)?;
                    // Sem endereço é um buraco; o tipo 2 é espaço reservado e nunca escrito.
                    let kind = if at == 0 || ty == 2 {
                        Place::Zeros
                    } else {
                        Place::Outside { at, stored: u64_at(b, 29)?, plain, skip: u64_at(b, 37)? }
                    };
                    (u64_at(b, 45)?, kind)
                }
                _ => return Err(Trouble::Damaged),
            };
            // Fora de ordem ou um por cima do outro, o índice está com defeito.
            if k.2.checked_add(len).is_none() || extents.last().is_some_and(|l| l.start + l.len > k.2) {
                return Err(Trouble::Damaged);
            }
            extents.push(Extent { start: k.2, len, packed, kind });
            Ok(())
        })?;
        Ok(Box::new(Open { volume: self, node, extents, last: None }))
    }
}

/// Abre um pedaço comprimido. `size` é quanto ele vale depois de aberto.
fn unpack(kind: u8, b: &[u8], size: usize, sector: usize) -> Result<Vec<u8>> {
    let mut out = match kind {
        0 => b.to_vec(),
        // O fim do pedaço no disco é enchimento.
        1 => match miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(b, size) {
            Ok(v) => v,
            Err(e) if e.status == miniz_oxide::inflate::TINFLStatus::HasMoreOutput => e.output,
            Err(_) => return Err(Trouble::Damaged),
        },
        2 => unpack_lzo(b, size, sector)?,
        3 => {
            use std::io::Read;
            let mut out = Vec::with_capacity(size);
            let mut d = ruzstd::decoding::StreamingDecoder::new(b).map_err(|_| Trouble::Damaged)?;
            d.by_ref().take(size as u64).read_to_end(&mut out).map_err(|_| Trouble::Damaged)?;
            out
        }
        _ => return Err(Trouble::Unsupported),
    };
    // O que falta até o tamanho são zeros.
    out.resize(size, 0);
    Ok(out)
}

/// No Btrfs o LZO vem em pedaços de um setor, cada um com o tamanho na frente.
fn unpack_lzo(b: &[u8], size: usize, sector: usize) -> Result<Vec<u8>> {
    let total = u32_at(b, 0)? as usize;
    let b = bytes(b, 0, total)?;
    let (mut out, mut at) = (Vec::with_capacity(size), 4);
    while at < total && out.len() < size {
        // O tamanho nunca fica dividido entre dois setores.
        let left = sector - at % sector;
        if left < 4 {
            at += left;
        }
        let len = u32_at(b, at)? as usize;
        lzo(bytes(b, at + 4, len)?, &mut out, sector)?;
        at += 4 + len;
    }
    Ok(out)
}

/// Um bloco LZO1X. Cada instrução copia letras novas ou repete o que já saiu.
fn lzo(b: &[u8], out: &mut Vec<u8>, most: usize) -> Result<()> {
    let start = out.len();
    let mut at = 0;
    let mut next = |n: usize| -> Result<&[u8]> {
        let p = bytes(b, at, n)?;
        at += n;
        Ok(p)
    };
    // Depois de uma cópia vêm de 0 a 3 letras soltas; 4 quer dizer que a última instrução foi de letras.
    let mut state = 0usize;
    let first = next(1)?[0] as usize;
    let mut op = first;
    if first > 17 {
        let n = first - 17;
        out.extend_from_slice(next(n)?);
        state = n.min(4);
        op = next(1)?[0] as usize;
    }
    loop {
        // Um número grande vem em bytes zerados, que valem 255 cada.
        let mut long = |low: usize, base: usize| -> Result<usize> {
            if low != 0 {
                return Ok(low);
            }
            let mut n = base;
            loop {
                match next(1)?[0] {
                    0 if n < 1 << 20 => n += 255,
                    0 => return Err(Trouble::Damaged),
                    last => return Ok(n + last as usize),
                }
            }
        };
        let (back, len, tail);
        if op >= 64 {
            len = (op >> 5) + 1;
            tail = op & 3;
            back = ((next(1)?[0] as usize) << 3) + (op >> 2 & 7) + 1;
        } else if op >= 32 {
            len = long(op & 31, 31)? + 2;
            let w = u16_at(next(2)?, 0)? as usize;
            (back, tail) = ((w >> 2) + 1, w & 3);
        } else if op >= 16 {
            len = long(op & 7, 7)? + 2;
            let w = u16_at(next(2)?, 0)? as usize;
            let far = ((op & 8) << 11) + (w >> 2);
            if far == 0 {
                return if len == 3 { Ok(()) } else { Err(Trouble::Damaged) };
            }
            (back, tail) = (far + 0x4000, w & 3);
        } else if state == 0 {
            let n = long(op, 15)? + 3;
            out.extend_from_slice(next(n)?);
            state = 4;
            op = next(1)?[0] as usize;
            continue;
        } else {
            let h = next(1)?[0] as usize;
            tail = op & 3;
            (back, len) = if state == 4 { ((h << 2) + (op >> 2) + 0x801, 3) } else { ((h << 2) + (op >> 2) + 1, 2) };
        }
        let done = out.len() - start;
        if back > done || done + len + tail > most {
            return Err(Trouble::Damaged);
        }
        for _ in 0..len {
            out.push(out[out.len() - back]);
        }
        out.extend_from_slice(next(tail)?);
        state = tail;
        op = next(1)?[0] as usize;
    }
}

fn crc32c(b: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut t = [0; 256];
        let mut i = 0;
        while i < 256 {
            let (mut c, mut n) = (i as u32, 0);
            while n < 8 {
                c = if c & 1 == 1 { c >> 1 ^ 0x82f6_3b78 } else { c >> 1 };
                n += 1;
            }
            t[i] = c;
            i += 1;
        }
        t
    };
    !b.iter().fold(!0, |c, b| c >> 8 ^ TABLE[(c as u8 ^ b) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_like_the_rest_of_the_world() {
        assert_eq!(crc32c(b"123456789"), 0xe306_9283);
    }

    #[test]
    fn unpacks_lzo() {
        // "aaaa..." de 40 letras: uma letra solta, uma repetição de 39 e o fim.
        let packed = [18, b'a', 32, 6, 0, 0, 17, 0, 0];
        let mut out = Vec::new();
        lzo(&packed, &mut out, 4096).unwrap();
        assert_eq!(out, vec![b'a'; 1 + 31 + 6 + 2]);
        // Um pedaço cortado ou que aponta para antes do começo é erro.
        for bad in [&packed[..5], &[], &[18, b'a', 64, 200, 17, 0, 0]] {
            assert!(lzo(bad, &mut Vec::new(), 4096).is_err());
        }
    }

    #[test]
    fn a_disk_that_makes_no_sense_is_an_error() {
        struct Noise;
        impl Disk for Noise {
            fn read_at(&self, at: u64, out: &mut [u8]) -> Result<()> {
                out.iter_mut().enumerate().for_each(|(i, b)| *b = (at as usize + i * 7) as u8);
                if at == SUPER {
                    out[64..72].copy_from_slice(MAGIC);
                }
                Ok(())
            }
        }
        assert!(Btrfs::open(Arc::new(Noise)).is_err());
    }
}
