//! Leitura de um disco NTFS, sem montar nada.
//!
//! O disco chega como um arquivo aberto só para leitura, então nem um erro aqui consegue escrever no Windows.
//! Fica de fora o que não faz falta para copiar arquivos: permissões, diário e criptografia (EFS).
//! Tudo o que vem do disco é conferido antes de usar: um disco com defeito dá erro, e não trava nem derruba.

use super::volume::{self, Content, Id, Result, Trouble, Type, bytes, u16_at, u32_at, u64_at};
use std::fs::File;
use std::os::unix::fs::FileExt;

const DATA: u32 = 0x80;
const STANDARD_INFORMATION: u32 = 0x10;
const ATTRIBUTE_LIST: u32 = 0x20;
const INDEX_ROOT: u32 = 0x90;
const INDEX_ALLOCATION: u32 = 0xa0;
const BITMAP: u32 = 0xb0;
const REPARSE_POINT: u32 = 0xc0;
const END: u32 = 0xffff_ffff;

/// Nome da lista de arquivos de uma pasta.
const FILES: &str = "$I30";
const ROOT: u64 = 5;
/// O tamanho máximo aceito para o que se lê inteiro na memória (listas e índices).
const SMALL: u64 = 256 * 1024 * 1024;

// Marcas do Windows em cada arquivo.
const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;
const OFFLINE: u32 = 0x1000;
const RECALL_ON_OPEN: u32 = 0x4_0000;
const RECALL_ON_DATA: u32 = 0x40_0000;
const REPARSE: u32 = 0x400;
const DIRECTORY: u32 = 0x1000_0000;

const TAG_JUNCTION: u32 = 0xa000_0003;
const TAG_LINK: u32 = 0xa000_000c;
const TAG_WOF: u32 = 0x8000_0017;

/// Marca de arquivo ligado a uma nuvem (OneDrive e outros que usam o mesmo sistema).
fn is_cloud(tag: u32) -> bool {
    tag & 0xffff_0fff == 0x9000_001a
}

fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16_lossy(&units)
}

/// Pedaço contínuo de um arquivo. Sem lugar no disco, são zeros.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Run {
    clusters: u64,
    at: Option<u64>,
}

/// Conteúdo de um arquivo, ou de uma das partes internas dele.
#[derive(Debug, Clone)]
struct Stream {
    /// Tamanho em bytes.
    size: u64,
    kind: Kind,
}

#[derive(Debug, Clone)]
enum Kind {
    /// Cabe dentro do próprio registro do arquivo.
    Inside(Vec<u8>),
    Runs {
        runs: Vec<Run>,
        /// Dali em diante são zeros, seja o que for que esteja no disco.
        filled: u64,
        /// Clusters por bloco comprimido. Zero se não houver compressão.
        unit: u64,
    },
}

/// Uma linha da lista de uma pasta, como está no disco.
#[derive(Debug)]
struct Line {
    name: String,
    record: u64,
    flags: u32,
    tag: u32,
    /// Pode estar um pouco atrasado em relação ao arquivo.
    size: u64,
}

impl From<Line> for volume::Entry {
    fn from(l: Line) -> Self {
        let dir = l.flags & DIRECTORY != 0;
        let ty = match dir {
            // Atalho do Windows para outra pasta, como "Meus documentos" dentro de Documentos.
            _ if l.flags & REPARSE != 0 && [TAG_JUNCTION, TAG_LINK].contains(&l.tag) => Type::Link,
            true => Type::Dir,
            false => Type::File,
        };
        volume::Entry {
            name: l.name,
            id: Id::Number(0, l.record),
            ty,
            size: l.size,
            away: !dir && away(l.flags, l.tag),
            system: l.flags & (HIDDEN | SYSTEM) == HIDDEN | SYSTEM,
        }
    }
}

/// O conteúdo está só na nuvem: no disco há apenas o nome.
fn away(flags: u32, tag: u32) -> bool {
    flags & REPARSE != 0 && is_cloud(tag) && flags & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA) != 0
}

/// Um arquivo ou pasta, com o que o registro dele diz agora.
#[derive(Debug)]
struct Node {
    is_dir: bool,
    flags: u32,
    tag: u32,
    /// Segundos desde 1970 e nanossegundos.
    modified: (i64, u32),
    parts: Vec<Part>,
}

/// Um atributo do registro, já juntado se estava em vários.
#[derive(Debug, Clone)]
struct Part {
    ty: u32,
    name: String,
    encrypted: bool,
    stream: Stream,
}

pub struct Ntfs {
    disk: File,
    cluster: u64,
    clusters: u64,
    record: usize,
    index: usize,
    mft: Stream,
}

impl Ntfs {
    #[cfg(debug_assertions)]
    pub fn example() -> Ntfs {
        let mft = Stream { size: 0, kind: Kind::Inside(Vec::new()) };
        Ntfs { disk: File::open("/dev/null").unwrap(), cluster: 4096, clusters: 0, record: 1024, index: 4096, mft }
    }

    pub fn open(disk: File) -> Result<Ntfs> {
        let mut boot = [0u8; 512];
        disk.read_exact_at(&mut boot, 0)?;
        if &boot[3..11] != b"NTFS    " {
            return Err(Trouble::Unsupported);
        }
        let sector = u16_at(&boot, 11)? as u64;
        // Acima de 0x80 o número é negativo e vira potência de dois (clusters maiores que 64 KB).
        let per_cluster = match boot[13] {
            n if n > 0xf0 => 1u64 << (256 - n as u32),
            n => n as u64,
        };
        let cluster = sector * per_cluster;
        let sizes_ok = [512, 1024, 2048, 4096].contains(&sector) && per_cluster.is_power_of_two() && cluster <= 2 * 1024 * 1024;
        if !sizes_ok {
            return Err(Trouble::Damaged);
        }
        // Positivo é em clusters; negativo, potência de dois em bytes.
        let block = |n: u8| -> Result<usize> {
            let size = match n as i8 {
                n if n > 0 => cluster * n as u64,
                n if (-31..0).contains(&n) => 1u64 << -(n as i32),
                _ => return Err(Trouble::Damaged),
            };
            if size.is_power_of_two() && (512..=2 * 1024 * 1024).contains(&size) { Ok(size as usize) } else { Err(Trouble::Damaged) }
        };
        let mut v = Ntfs {
            disk,
            cluster,
            clusters: u64_at(&boot, 40)? / per_cluster,
            record: block(boot[64])?,
            index: block(boot[68])?,
            mft: Stream { size: 0, kind: Kind::Inside(Vec::new()) },
        };
        // A lista de arquivos também é um arquivo, o de número zero. O começo dela está no setor de início.
        let at = u64_at(&boot, 48)?.checked_mul(cluster).ok_or(Trouble::Damaged)?;
        let mut first = vec![0; v.record];
        v.disk.read_exact_at(&mut first, at)?;
        fix(&mut first, b"FILE")?;
        // Muito fragmentada, ela continua em outros registros, que são achados com o pedaço já conhecido.
        let start = pieces(&first)?.into_iter().find(|p| p.ty == DATA && p.name.is_empty() && p.first == 0).ok_or(Trouble::Damaged)?;
        v.mft = start.whole()?;
        let node = v.node(0)?;
        v.mft = node.parts.into_iter().find(|p| p.ty == DATA && p.name.is_empty()).ok_or(Trouble::Damaged)?.stream;
        Ok(v)
    }

    fn read_record(&self, n: u64) -> Result<Vec<u8>> {
        let mut b = vec![0; self.record];
        let at = n.checked_mul(self.record as u64).ok_or(Trouble::Damaged)?;
        if self.read(&self.mft, at, &mut b)? != b.len() {
            return Err(Trouble::Damaged);
        }
        fix(&mut b, b"FILE")?;
        Ok(b)
    }

    fn node(&self, n: u64) -> Result<Node> {
        let b = self.read_record(n)?;
        let state = u16_at(&b, 22)?;
        // Apagado, ou continuação de outro registro.
        if state & 1 == 0 || u64_at(&b, 32)? & 0xffff_ffff_ffff != 0 {
            return Err(Trouble::Damaged);
        }
        let mut all = pieces(&b)?;
        if let Some(list) = all.iter().find(|p| p.ty == ATTRIBUTE_LIST) {
            let list = self.all(&list.clone().whole()?)?;
            let mut others: Vec<u64> = Vec::new();
            let mut at = 0;
            while at + 26 <= list.len() {
                let len = u16_at(&list, at + 4)? as usize;
                let record = u64_at(&list, at + 16)? & 0xffff_ffff_ffff;
                if len < 26 {
                    break;
                }
                if record != n && !others.contains(&record) {
                    others.push(record);
                }
                at += len;
            }
            for o in others {
                let b = self.read_record(o)?;
                // A continuação tem de apontar de volta para este arquivo.
                if u64_at(&b, 32)? & 0xffff_ffff_ffff != n {
                    return Err(Trouble::Damaged);
                }
                all.append(&mut pieces(&b)?);
            }
        }
        let parts = join(all)?;
        let small = |ty| parts.iter().find(|p| p.ty == ty).and_then(|p| if let Kind::Inside(b) = &p.stream.kind { Some(b) } else { None });
        let info = small(STANDARD_INFORMATION).ok_or(Trouble::Damaged)?;
        let flags = u32_at(info, 32)?;
        let modified = unix_time(u64_at(info, 8)?);
        let tag = small(REPARSE_POINT).map_or(Ok(0), |b| u32_at(b, 0))?;
        Ok(Node { is_dir: state & 2 != 0, flags, tag, modified, parts })
    }

    /// O conteúdo de um arquivo comum.
    fn content(&self, node: &Node) -> Result<Stream> {
        if node.tag == TAG_WOF {
            return Err(Trouble::Unsupported);
        }
        let part = node.parts.iter().find(|p| p.ty == DATA && p.name.is_empty());
        let Some(part) = part else { return Err(if node.is_dir { Trouble::Unsupported } else { Trouble::Damaged }) };
        if part.encrypted {
            return Err(Trouble::Encrypted);
        }
        Ok(part.stream.clone())
    }

    /// O que há em uma pasta. Nomes curtos do MS-DOS ficam de fora.
    fn lines(&self, dir: u64) -> Result<Vec<Line>> {
        let node = self.node(dir)?;
        if !node.is_dir {
            return Err(Trouble::Damaged);
        }
        let part = |ty| node.parts.iter().find(|p| p.ty == ty && p.name == FILES).map(|p| &p.stream);
        let root = self.all(part(INDEX_ROOT).ok_or(Trouble::Damaged)?)?;
        let mut out = Vec::new();
        entries(bytes(&root, 16, root.len().saturating_sub(16))?, &mut out)?;
        if let Some(blocks) = part(INDEX_ALLOCATION) {
            let used = part(BITMAP).map(|b| self.all(b)).transpose()?.unwrap_or_default();
            let mut b = vec![0; self.index];
            let count = blocks.size / self.index as u64;
            if count > (used.len() as u64).saturating_mul(8) { return Err(Trouble::Damaged); }
            for i in 0..count {
                let on = used.get((i / 8) as usize).is_some_and(|b| b >> (i % 8) & 1 == 1);
                if !on {
                    continue;
                }
                if self.read(blocks, i * self.index as u64, &mut b)? != b.len() {
                    return Err(Trouble::Damaged);
                }
                fix(&mut b, b"INDX")?;
                entries(&b[24..], &mut out)?;
            }
        }
        out.sort_by_key(|e| e.record);
        out.dedup_by(|a, b| a.record == b.record && a.name == b.name);
        Ok(out)
    }

    fn all(&self, s: &Stream) -> Result<Vec<u8>> {
        if s.size > SMALL {
            return Err(Trouble::Damaged);
        }
        let mut b = vec![0; s.size as usize];
        if self.read(s, 0, &mut b)? != b.len() {
            return Err(Trouble::Damaged);
        }
        Ok(b)
    }

    /// Lê a partir de `at` até encher `out` ou acabar o arquivo. Diz quantos bytes vieram.
    fn read(&self, s: &Stream, at: u64, out: &mut [u8]) -> Result<usize> {
        let len = s.size.saturating_sub(at).min(out.len() as u64) as usize;
        let out = &mut out[..len];
        match &s.kind {
            Kind::Inside(b) => out.copy_from_slice(bytes(b, at as usize, len)?),
            Kind::Runs { runs, filled, unit } => {
                let real = filled.saturating_sub(at).min(len as u64) as usize;
                let (now, zeros) = out.split_at_mut(real);
                zeros.fill(0);
                if *unit == 0 { self.read_runs(runs, at, now)? } else { self.read_packed(runs, *unit, at, now)? }
            }
        }
        Ok(len)
    }

    fn read_runs(&self, runs: &[Run], at: u64, out: &mut [u8]) -> Result<()> {
        let (mut start, mut done) = (0u64, 0usize);
        for r in runs {
            if done == out.len() {
                break;
            }
            let size = r.clusters.checked_mul(self.cluster).ok_or(Trouble::Damaged)?;
            let now = at.checked_add(done as u64).ok_or(Trouble::Damaged)?;
            let end = start.checked_add(size).ok_or(Trouble::Damaged)?;
            if now < end {
                if now < start { return Err(Trouble::Damaged); }
                let inner = now - start;
                let n = (size - inner).min((out.len() - done) as u64) as usize;
                let piece = &mut out[done..done + n];
                match r.at {
                    Some(c) => {
                        if c.checked_add(r.clusters).is_none_or(|end| end > self.clusters) {
                            return Err(Trouble::Damaged);
                        }
                        self.disk.read_exact_at(piece, c.checked_mul(self.cluster).and_then(|v| v.checked_add(inner)).ok_or(Trouble::Damaged)?)?
                    }
                    None => piece.fill(0),
                }
                done += n;
            }
            start = end;
        }
        if done == out.len() { Ok(()) } else { Err(Trouble::Damaged) }
    }

    /// Conteúdo comprimido pelo NTFS (LZNT1), em blocos que se abrem um a um.
    fn read_packed(&self, runs: &[Run], unit: u64, at: u64, out: &mut [u8]) -> Result<()> {
        let block = unit.checked_mul(self.cluster).filter(|n| (1..=16 * 1024 * 1024).contains(n)).ok_or(Trouble::Damaged)?;
        let mut done = 0;
        while done < out.len() {
            let now = at.checked_add(done as u64).ok_or(Trouble::Damaged)?;
            let (n, inner) = (now / block, (now % block) as usize);
            let plain = self.unpack_block(runs, n.checked_mul(unit).ok_or(Trouble::Damaged)?, unit)?;
            let take = plain.len().checked_sub(inner).filter(|n| *n > 0).ok_or(Trouble::Damaged)?.min(out.len() - done);
            out[done..done + take].copy_from_slice(&plain[inner..inner + take]);
            done += take;
        }
        Ok(())
    }

    fn unpack_block(&self, runs: &[Run], first: u64, unit: u64) -> Result<Vec<u8>> {
        // Quantos clusters do bloco existem mesmo: nenhum são zeros, todos é sem compressão.
        let (mut start, mut stored) = (0u64, 0u64);
        for r in runs {
            let end = start.checked_add(r.clusters).ok_or(Trouble::Damaged)?;
            let (from, to) = (first.max(start), first.checked_add(unit).ok_or(Trouble::Damaged)?.min(end));
            if to > from && r.at.is_some() {
                stored += to - from;
            }
            start = end;
        }
        let size = (unit * self.cluster) as usize;
        if stored == 0 {
            return Ok(vec![0; size]);
        }
        let mut raw = vec![0; (stored * self.cluster) as usize];
        self.read_runs(runs, first.checked_mul(self.cluster).ok_or(Trouble::Damaged)?, &mut raw)?;
        if stored == unit { Ok(raw) } else { unpack(&raw, size) }
    }
}

struct Open<'a> {
    volume: &'a Ntfs,
    stream: Stream,
    modified: (i64, u32),
}

impl Content for Open<'_> {
    fn size(&self) -> u64 {
        self.stream.size
    }

    fn modified(&self) -> (i64, u32) {
        self.modified
    }

    fn read(&mut self, at: u64, out: &mut [u8]) -> Result<usize> {
        self.volume.read(&self.stream, at, out)
    }
}

fn number(id: &Id) -> Result<u64> {
    if let Id::Number(_, n) = id { Ok(*n) } else { Err(Trouble::Damaged) }
}

impl volume::Volume for Ntfs {
    fn root(&self) -> Id {
        Id::Number(0, ROOT)
    }

    fn list(&self, dir: &Id) -> Result<Vec<volume::Entry>> {
        Ok(self.lines(number(dir)?)?.into_iter().map(Into::into).collect())
    }

    fn open(&self, file: &Id) -> Result<Box<dyn Content + '_>> {
        let node = self.node(number(file)?)?;
        if away(node.flags, node.tag) {
            return Err(Trouble::Away);
        }
        let stream = self.content(&node)?;
        Ok(Box::new(Open { volume: self, stream, modified: node.modified }))
    }

    fn windows(&self) -> bool {
        true
    }

    fn same(&self, a: &str, b: &str) -> bool {
        a.to_lowercase() == b.to_lowercase()
    }
}

/// Cada setor termina com uma marca que diz se a gravação foi completa; os bytes certos ficam no começo.
fn fix(b: &mut [u8], magic: &[u8; 4]) -> Result<()> {
    if bytes(b, 0, 4)? != magic {
        return Err(Trouble::Damaged);
    }
    let (at, count) = (u16_at(b, 4)? as usize, u16_at(b, 6)? as usize);
    if count < 2 || (count - 1) * 512 != b.len() {
        return Err(Trouble::Damaged);
    }
    let mark = u16_at(b, at)?;
    for i in 1..count {
        let end = i * 512 - 2;
        if u16_at(b, end)? != mark {
            return Err(Trouble::Damaged);
        }
        let good = u16_at(b, at + i * 2)?;
        b[end..end + 2].copy_from_slice(&good.to_le_bytes());
    }
    Ok(())
}

/// Um atributo como está em um registro. O conteúdo pode continuar em outro.
#[derive(Clone)]
struct Piece {
    ty: u32,
    name: String,
    encrypted: bool,
    /// Em que cluster do arquivo este pedaço começa.
    first: u64,
    stream: Stream,
}

impl Piece {
    fn whole(self) -> Result<Stream> {
        Ok(join(vec![self])?.remove(0).stream)
    }
}

fn pieces(b: &[u8]) -> Result<Vec<Piece>> {
    let mut out = Vec::new();
    let mut at = u16_at(b, 20)? as usize;
    loop {
        let ty = u32_at(b, at)?;
        if ty == END {
            return Ok(out);
        }
        let len = u32_at(b, at + 4)? as usize;
        if len < 24 {
            return Err(Trouble::Damaged);
        }
        let a = bytes(b, at, len)?;
        let state = u16_at(a, 12)?;
        let name = utf16(bytes(a, u16_at(a, 10)? as usize, a[9] as usize * 2)?);
        let (first, stream) = if a[8] == 0 {
            let content = bytes(a, u16_at(a, 20)? as usize, u32_at(a, 16)? as usize)?;
            (0, Stream { size: content.len() as u64, kind: Kind::Inside(content.to_vec()) })
        } else {
            let first = u64_at(a, 16)?;
            let start = u16_at(a, 32)? as usize;
            let runs = runs(a.get(start..).ok_or(Trouble::Damaged)?)?;
            // Os tamanhos só valem no primeiro pedaço.
            let (size, filled) = if first == 0 { (u64_at(a, 48)?, u64_at(a, 56)?) } else { (0, 0) };
            let unit = match (state & 0xff, bytes(a, 34, 1)?[0]) {
                (0, _) => 0,
                (1, n @ 1..=8) => 1 << n,
                _ => return Err(Trouble::Unsupported),
            };
            (first, Stream { size, kind: Kind::Runs { runs, filled, unit } })
        };
        out.push(Piece { ty, name, encrypted: state & 0x4000 != 0, first, stream });
        at += len;
    }
}

/// Junta os pedaços do mesmo atributo, na ordem.
fn join(mut all: Vec<Piece>) -> Result<Vec<Part>> {
    all.sort_by(|a, b| (a.ty, &a.name, a.first).cmp(&(b.ty, &b.name, b.first)));
    let mut out: Vec<Part> = Vec::new();
    for p in all {
        let same = p.first > 0;
        let last = out.last_mut().filter(|l| same && l.ty == p.ty && l.name == p.name);
        match (last, p.stream.kind) {
            (Some(l), Kind::Runs { runs: more, .. }) => {
                let Kind::Runs { runs, .. } = &mut l.stream.kind else { return Err(Trouble::Damaged) };
                // Um pedaço que faltasse deixaria o arquivo trocado sem ninguém perceber.
                if runs.iter().try_fold(0u64, |sum, r| sum.checked_add(r.clusters)) != Some(p.first) {
                    return Err(Trouble::Damaged);
                }
                runs.extend(more);
            }
            (None, kind) if !same => {
                out.push(Part { ty: p.ty, name: p.name, encrypted: p.encrypted, stream: Stream { size: p.stream.size, kind } })
            }
            _ => return Err(Trouble::Damaged),
        }
    }
    Ok(out)
}

fn runs(b: &[u8]) -> Result<Vec<Run>> {
    let (mut out, mut at, mut place) = (Vec::new(), 0, 0i64);
    let mut total = 0u64;
    loop {
        let head = *b.get(at).ok_or(Trouble::Damaged)?;
        if head == 0 {
            return Ok(out);
        }
        let (n, m) = ((head & 15) as usize, (head >> 4) as usize);
        if n == 0 || n > 8 || m > 8 {
            return Err(Trouble::Damaged);
        }
        let number = |b: &[u8], signed: bool| {
            let start = if signed && b.last().is_some_and(|b| b & 0x80 != 0) { -1i64 } else { 0 };
            b.iter().rev().fold(start, |v, b| v << 8 | *b as i64)
        };
        let clusters = number(bytes(b, at + 1, n)?, false);
        let step = bytes(b, at + 1 + n, m)?;
        let run = if m == 0 {
            Run { clusters: clusters as u64, at: None }
        } else {
            place = place.checked_add(number(step, true)).filter(|p| *p >= 0).ok_or(Trouble::Damaged)?;
            Run { clusters: clusters as u64, at: Some(place as u64) }
        };
        // Nenhum disco chega perto disto: evita contas que dão a volta.
        total = total.checked_add(run.clusters).filter(|t| clusters > 0 && *t < 1 << 42).ok_or(Trouble::Damaged)?;
        out.push(run);
        at += 1 + n + m;
    }
}

/// `b` começa no cabeçalho da lista: onde ela começa e onde acaba.
fn entries(b: &[u8], out: &mut Vec<Line>) -> Result<()> {
    let (mut at, end) = (u32_at(b, 0)? as usize, u32_at(b, 4)? as usize);
    while at < end {
        let len = u16_at(b, at + 8)? as usize;
        let e = bytes(b, at, len)?;
        let flags = u16_at(e, 12)?;
        if len < 16 {
            return Err(Trouble::Damaged);
        }
        if flags & 2 != 0 {
            break;
        }
        let key = bytes(e, 16, u16_at(e, 10)? as usize)?;
        let (chars, space) = (*key.get(64).ok_or(Trouble::Damaged)? as usize, *key.get(65).ok_or(Trouble::Damaged)?);
        // 2 é o nome curto do MS-DOS, repetido do nome de verdade.
        if space != 2 {
            out.push(Line {
                name: utf16(bytes(key, 66, chars * 2)?),
                record: u64_at(e, 0)? & 0xffff_ffff_ffff,
                size: u64_at(key, 48)?,
                flags: u32_at(key, 56)?,
                tag: if u32_at(key, 56)? & REPARSE != 0 { u32_at(key, 60)? } else { 0 },
            });
        }
        at += len;
    }
    Ok(())
}

/// De centenas de nanossegundos desde 1601 para segundos desde 1970.
fn unix_time(t: u64) -> (i64, u32) {
    ((t / 10_000_000) as i64 - 11_644_473_600, (t % 10_000_000) as u32 * 100)
}

/// Abre um bloco LZNT1: pedaços de até 4 KB, cada um com letras soltas e cópias do que já saiu.
fn unpack(b: &[u8], size: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(size);
    let mut at = 0;
    while at + 2 <= b.len() && out.len() < size {
        let head = u16_at(b, at)?;
        if head == 0 {
            break;
        }
        let len = (head & 0x0fff) as usize + 1;
        let chunk = bytes(b, at + 2, len)?;
        let start = out.len();
        if head & 0x8000 == 0 {
            out.extend_from_slice(chunk);
        } else {
            let mut i = 0;
            'chunk: while i < chunk.len() {
                let marks = chunk[i];
                i += 1;
                for bit in 0..8 {
                    if i >= chunk.len() {
                        break 'chunk;
                    }
                    if marks >> bit & 1 == 0 {
                        out.push(chunk[i]);
                        i += 1;
                        continue;
                    }
                    let word = u16_at(chunk, i)? as usize;
                    i += 2;
                    // Quanto mais já saiu, mais bits vão para a distância e menos para o tamanho.
                    let done = out.len() - start;
                    if done == 0 {
                        return Err(Trouble::Damaged);
                    }
                    let mut shift = 12;
                    while shift > 4 && (done - 1) >> (16 - shift) != 0 {
                        shift -= 1;
                    }
                    let (back, n) = ((word >> shift) + 1, (word & ((1 << shift) - 1)) + 3);
                    if back > done || done + n > 4096 {
                        return Err(Trouble::Damaged);
                    }
                    for _ in 0..n {
                        out.push(out[out.len() - back]);
                    }
                }
            }
        }
        // Cada pedaço vale 4 KB; o que falta são zeros.
        let next = (start + 4096).min(size);
        if out.len() > start + 4096 {
            return Err(Trouble::Damaged);
        }
        out.resize(next, 0);
        at += 2 + len;
    }
    out.resize(size, 0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_nonresident_attribute_is_damaged_not_a_panic() {
        let mut record = vec![0; 58];
        record[20..22].copy_from_slice(&24u16.to_le_bytes());
        let a = &mut record[24..];
        a[..4].copy_from_slice(&DATA.to_le_bytes());
        a[4..8].copy_from_slice(&34u32.to_le_bytes());
        a[8] = 1;
        a[16..24].copy_from_slice(&1u64.to_le_bytes());
        a[32..34].copy_from_slice(&33u16.to_le_bytes());
        assert!(matches!(pieces(&record), Err(Trouble::Damaged)));
    }

    #[test]
    fn unpacks_lznt1() {
        // Exemplo da documentação da Microsoft (MS-XCA, 3.1).
        let packed = [
            0x38, 0xb0, 0x88, 0x46, 0x23, 0x20, 0x00, 0x20, 0x47, 0x20, 0x41, 0x00, 0x10, 0xa2, 0x47, 0x01, 0xa0, 0x45, 0x20, 0x44, 0x00,
            0x08, 0x45, 0x01, 0x50, 0x79, 0x00, 0xc0, 0x45, 0x20, 0x05, 0x24, 0x13, 0x88, 0x05, 0xb4, 0x02, 0x4a, 0x44, 0xef, 0x03, 0x58,
            0x02, 0x8c, 0x09, 0x16, 0x01, 0x48, 0x45, 0x00, 0xbe, 0x00, 0x9e, 0x00, 0x04, 0x01, 0x18, 0x90, 0x00,
        ];
        let plain = b"F# F# G A A G F# E D D E F# F# E E F# F# G A A G F# E D D E F# E D D E E F# D E F# G F# D E F# G F# E D E A F# F# G A A G F# E D D E F# E D D\0";
        let out = unpack(&packed, 8192).unwrap();
        assert_eq!(&out[..plain.len()], plain);
        assert!(out[plain.len()..].iter().all(|b| *b == 0) && out.len() == 8192);
    }

    #[test]
    fn reads_the_map_of_a_file() {
        let r = runs(&[0x21, 0x18, 0x34, 0x56, 0x11, 0x10, 0xf0, 0x01, 0x08, 0]).unwrap();
        let run = |clusters, at| Run { clusters, at };
        assert_eq!(r, [run(0x18, Some(0x5634)), run(0x10, Some(0x5624)), run(8, None)]);
        assert!(runs(&[0x21, 0x18]).is_err() && runs(&[0x11, 0x10, 0x80, 0]).is_err() && runs(&[]).is_err());
    }

    #[test]
    fn knows_what_is_only_in_the_cloud() {
        assert!(away(REPARSE | RECALL_ON_DATA, 0x9000_601a) && away(REPARSE | OFFLINE, 0x9000_001a));
        // Já baixado, ou ligado a outra coisa.
        assert!(!away(REPARSE, 0x9000_601a) && !away(OFFLINE, 0) && !away(REPARSE | OFFLINE, TAG_LINK));
    }

    #[test]
    fn time_since_1970() {
        assert_eq!(unix_time(116_444_736_000_000_000), (0, 0));
        assert_eq!(unix_time(132_223_104_001_234_567), (1_577_836_800, 123_456_700));
    }

    #[test]
    fn a_disk_that_makes_no_sense_is_an_error() {
        assert!(fix(&mut [0; 1024], b"FILE").is_err());
        let mut b = [0u8; 1024];
        b[..4].copy_from_slice(b"FILE");
        assert!(fix(&mut b, b"FILE").is_err() && pieces(&b).is_err());
    }
}
