//! Lê um .exe sem executar nada: nome, fabricante, assinatura, ícone e se é um instalador.
//!
//! O arquivo pode ser hostil. Toda leitura confere os limites e nenhuma passa de `MOST` bytes.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Tamanho máximo lido de uma vez: a parte de recursos de um programa grande.
const MOST: u64 = 96 << 20;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Info {
    /// Nome do produto, ou a descrição do arquivo.
    pub name: String,
    /// Nome de dentro do arquivo, que um renomear não muda: "7zG.exe".
    pub original: String,
    pub maker: String,
    pub version: String,
    /// De quem é o certificado da assinatura. Só diz o que está escrito nele: a assinatura não é conferida.
    pub signer: Option<String>,
    pub bits: u8,
    /// Programa de janela, e não de terminal.
    pub graphical: bool,
    pub installer: bool,
    /// Feito em .NET, que usa outra parte do Proton.
    pub dotnet: bool,
    /// Uma peça de outro programa, que não se abre sozinha.
    pub library: bool,
    /// O arquivo é menor do que ele mesmo diz: o download parou no meio.
    pub cut: bool,
}

/// Bytes com leitura que nunca passa do fim.
#[derive(Clone, Copy)]
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn get(self, at: usize, n: usize) -> Option<&'a [u8]> {
        self.0.get(at..at.checked_add(n)?)
    }
    fn u16(self, at: usize) -> Option<u16> {
        Some(u16::from_le_bytes(self.get(at, 2)?.try_into().ok()?))
    }
    fn u32(self, at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.get(at, 4)?.try_into().ok()?))
    }
    /// Texto UTF-16 até o primeiro zero, e onde ele termina.
    fn wide(self, at: usize, most: usize) -> (String, usize) {
        let mut units = Vec::new();
        let mut p = at;
        while units.len() < most {
            match self.u16(p) {
                Some(0) => return (String::from_utf16_lossy(&units), p + 2),
                Some(u) => units.push(u),
                None => break,
            }
            p += 2;
        }
        (String::from_utf16_lossy(&units), p)
    }
}

/// O arquivo aberto e onde estão as partes que interessam.
struct Image {
    file: File,
    size: u64,
    bits: u8,
    graphical: bool,
    dotnet: bool,
    manifest_admin: bool,
    /// Parte de recursos: os bytes e o endereço virtual onde ela começa.
    resources: Vec<u8>,
    base: u32,
    certificates: (u64, u64),
    /// O que vem colado depois do programa. Instaladores guardam os arquivos ali.
    tail: u64,
    library: bool,
    cut: bool,
}

fn read_at(f: &mut File, at: u64, n: u64) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(at)).ok()?;
    let mut out = Vec::new();
    f.take(n.min(MOST)).read_to_end(&mut out).ok()?;
    Some(out)
}

impl Image {
    fn open(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let size = file.metadata().ok()?.len();
        let head = read_at(&mut file, 0, 64 << 10)?;
        let b = Bytes(&head);
        if b.get(0, 2)? != b"MZ" {
            return None;
        }
        let pe = b.u32(0x3c)? as usize;
        // Um cabeçalho longe do começo é válido, mas nenhum programa de verdade faz isso.
        if b.get(pe, 4)? != b"PE\0\0" {
            return None;
        }
        let machine = b.u16(pe + 4)?;
        let sections = b.u16(pe + 6)? as usize;
        let optional = pe + 24;
        let optional_size = b.u16(pe + 20)? as usize;
        let wide = b.u16(optional)? == 0x20b;
        let graphical = b.u16(optional + 68)? == 2;
        let dirs = optional + if wide { 112 } else { 96 };
        let count = b.u32(dirs - 4)? as usize;
        let dir = |i: usize| if i < count.min(16) { Some((b.u32(dirs + i * 8)?, b.u32(dirs + i * 8 + 4)?)) } else { None };
        let (rva, _) = dir(2).unwrap_or_default();
        let certificates = dir(4).map_or((0, 0), |(a, n)| (a as u64, n as u64));
        let mut found = (0, 0, 0);
        let mut end = 0u64;
        for i in 0..sections.min(96) {
            let s = optional + optional_size + i * 40;
            let (vsize, vaddr, raw, at) = (b.u32(s + 8)?, b.u32(s + 12)?, b.u32(s + 16)?, b.u32(s + 20)?);
            end = end.max(at as u64 + raw as u64);
            if rva != 0 && rva >= vaddr && rva - vaddr < vsize.max(raw) {
                found = (vaddr, at as u64, raw as u64);
            }
        }
        let resources = if found.2 > 0 {
            let skip = (rva - found.0) as u64;
            read_at(&mut file, found.1 + skip, found.2.saturating_sub(skip)).unwrap_or_default()
        } else {
            Vec::new()
        };
        // A assinatura também fica no fim, e não conta como conteúdo.
        let signed = if certificates.0 >= end { certificates.1 } else { 0 };
        let mut me = Image {
            file,
            size,
            bits: if matches!(machine, 0x8664 | 0xaa64) { 64 } else { 32 },
            graphical,
            dotnet: dir(14).is_some_and(|d| d.0 != 0),
            manifest_admin: false,
            resources,
            base: rva,
            certificates,
            tail: size.saturating_sub(end).saturating_sub(signed),
            library: b.u16(pe + 22)? & 0x2000 != 0,
            cut: size < end || size < certificates.0.saturating_add(certificates.1),
        };
        me.manifest_admin =
            me.first(24).is_some_and(|m| contains(m, b"requireAdministrator") || contains(m, b"highestAvailable"));
        Some(me)
    }

    /// Os itens de um nível da árvore de recursos: número, deslocamento, e se ele leva a outro nível.
    fn level(&self, at: usize) -> Vec<(u32, usize, bool)> {
        let b = Bytes(&self.resources);
        let (Some(named), Some(ids)) = (b.u16(at + 12), b.u16(at + 14)) else { return Vec::new() };
        let n = (named as usize + ids as usize).min(4096);
        (0..n)
            .filter_map(|i| {
                let e = at + 16 + i * 8;
                let (id, to) = (b.u32(e)?, b.u32(e + 4)?);
                Some((id, (to & 0x7fff_ffff) as usize, to >> 31 == 1))
            })
            .collect()
    }

    /// O primeiro dado abaixo de um item, descendo no máximo os níveis que o formato tem.
    fn leaf(&self, mut at: usize, mut deeper: bool) -> Option<&[u8]> {
        for _ in 0..3 {
            if !deeper {
                let b = Bytes(&self.resources);
                let start = b.u32(at)?.checked_sub(self.base)? as usize;
                return b.get(start, b.u32(at + 4)? as usize);
            }
            let next = *self.level(at).first()?;
            (at, deeper) = (next.1, next.2);
        }
        None
    }

    /// Itens de um tipo: 3 são ícones, 14 os grupos deles, 16 a versão e 24 o manifesto.
    fn kind(&self, kind: u32) -> Vec<(u32, usize, bool)> {
        self.level(0).into_iter().find(|e| e.0 == kind && e.2).map_or(Vec::new(), |e| self.level(e.1))
    }

    fn first(&self, kind: u32) -> Option<&[u8]> {
        let e = *self.kind(kind).first()?;
        self.leaf(e.1, e.2)
    }

    fn icon(&self) -> Option<Picture> {
        let group = Bytes(self.first(14)?);
        let n = (group.u16(4)? as usize).min(64);
        let icons = self.kind(3);
        let mut parts: Vec<([u8; 12], &[u8])> = Vec::new();
        for i in 0..n {
            let e = group.get(6 + i * 14, 14)?;
            let id = u16::from_le_bytes([e[12], e[13]]) as u32;
            if let Some(d) = icons.iter().find(|x| x.0 == id).and_then(|x| self.leaf(x.1, x.2)) {
                parts.push((e[..12].try_into().ok()?, d));
            }
        }
        // Do maior para o menor; 0 quer dizer 256.
        let side = |p: &([u8; 12], &[u8])| (if p.0[0] == 0 { 256 } else { p.0[0] as u32 }, u16::from_le_bytes([p.0[6], p.0[7]]));
        parts.sort_by_key(|p| std::cmp::Reverse(side(p)));
        parts.iter().find_map(|(_, d)| picture(d))
    }
}

/// O desenho de um ícone.
pub enum Picture {
    /// Um PNG pronto, como os ícones grandes vêm.
    Png(Vec<u8>),
    /// Largura, altura e pontos em RGBA.
    Dots(usize, usize, Vec<u8>),
}

/// Um ícone do formato antigo: cabeçalho de BMP, paleta, cores de baixo para cima e uma máscara de 1 bit.
fn picture(d: &[u8]) -> Option<Picture> {
    if d.starts_with(b"\x89PNG") {
        return Some(Picture::Png(d.to_vec()));
    }
    let b = Bytes(d);
    let (head, w, h, depth) = (b.u32(0)? as usize, b.u32(4)? as usize, b.u32(8)? as usize / 2, b.u16(14)? as usize);
    if !(40..=124).contains(&head) || !(1..=512).contains(&w) || !(1..=512).contains(&h) || b.u32(16)? != 0 {
        return None;
    }
    let colors = if depth <= 8 { Some(b.u32(32)? as usize).filter(|n| (1..=256).contains(n)).unwrap_or(1 << depth) } else { 0 };
    let line = |bits: usize| (w * bits).div_ceil(32) * 4;
    let dots = head + colors * 4;
    let mask = dots + line(depth) * h;
    let mut out = Vec::with_capacity(w * h * 4);
    let mut clear = true;
    for y in (0..h).rev() {
        for x in 0..w {
            let row = dots + y * line(depth);
            let (color, alpha) = match depth {
                32 => (b.get(row + x * 4, 4)?, b.get(row + x * 4, 4)?[3]),
                24 => (b.get(row + x * 3, 3)?, 0),
                1 | 4 | 8 => {
                    let byte = b.get(row + x * depth / 8, 1)?[0] as usize;
                    let i = byte >> (8 - depth - x * depth % 8) & ((1 << depth) - 1);
                    (b.get(head + i * 4, 4)?, 0)
                }
                _ => return None,
            };
            clear &= alpha == 0;
            out.extend([color[2], color[1], color[0], alpha]);
        }
    }
    // Sem transparência nas cores, quem diz o que é vazio é a máscara.
    if clear {
        for y in 0..h {
            for x in 0..w {
                let hidden = b.get(mask + (h - 1 - y) * line(1) + x / 8, 1).is_some_and(|m| m[0] >> (7 - x % 8) & 1 == 1);
                out[(y * w + x) * 4 + 3] = if hidden { 0 } else { 255 };
            }
        }
    }
    Some(Picture::Dots(w, h, out))
}

fn contains(all: &[u8], part: &[u8]) -> bool {
    all.windows(part.len()).any(|w| w == part)
}

/// O que o arquivo diz de si. `None` se não for um programa de Windows.
pub fn read(path: &Path) -> Option<Info> {
    if let Some(i) = msi(path) {
        return Some(i);
    }
    let mut image = Image::open(path)?;
    let texts = image.first(16).map(strings).unwrap_or_default();
    let get = |k: &str| texts.iter().find(|t| t.0 == k).map(|t| plain(&t.1)).filter(|t| !t.is_empty());
    let (product, about) = (get("ProductName"), get("FileDescription"));
    let original = get("OriginalFilename").unwrap_or_default();
    let maker = get("CompanyName").unwrap_or_default();
    let version = get("ProductVersion").or(get("FileVersion")).unwrap_or_default();
    let (at, n) = image.certificates;
    let signer = if at > 0 && n > 8 && at < image.size {
        read_at(&mut image.file, at + 8, (n - 8).min(4 << 20)).and_then(|d| signer(&d))
    } else {
        None
    };
    let file = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let installer = {
        let words = [&file, &product.clone().unwrap_or_default(), &about.clone().unwrap_or_default(), &original].map(|t| t.to_lowercase());
        let said = words.iter().any(|t| ["setup", "install", "instala"].iter().any(|w| t.contains(w)) && !t.contains("uninst"));
        // Pede administrador e traz muita coisa colada no fim: o 7-Zip e outros não dizem que são instaladores.
        said || (image.manifest_admin && image.tail > 64 << 10)
    };
    Some(Info {
        name: product.or(about).unwrap_or_default(),
        original,
        maker,
        version,
        signer,
        bits: image.bits,
        graphical: image.graphical,
        installer,
        dotnet: image.dotnet,
        library: image.library,
        cut: image.cut,
    })
}

/// Um instalador .msi é um banco de dados, e não um programa. O nome e quem fez ficam no resumo dele.
fn msi(path: &Path) -> Option<Info> {
    let mut f = File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let head = read_at(&mut f, 0, size.min(4 << 20))?;
    if !head.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") || !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("msi")) {
        return None;
    }
    // O resumo é procurado pelo código que o começa: ele é pequeno e fica inteiro num lugar só.
    const SUMMARY: [u8; 16] = [0xe0, 0x85, 0x9f, 0xf2, 0xf9, 0x4f, 0x68, 0x10, 0xab, 0x91, 0x08, 0x00, 0x2b, 0x27, 0xb3, 0xd9];
    let ends = if size > 4 << 20 { read_at(&mut f, size - (4 << 20), 4 << 20)? } else { Vec::new() };
    let texts = [&head, &ends].into_iter().find_map(|d| {
        let at = d.windows(16).position(|w| w == SUMMARY)?;
        summary(Bytes(d), at)
    });
    let (name, maker) = texts.unwrap_or_default();
    Some(Info { name, maker, installer: true, graphical: true, bits: 64, ..Default::default() })
}

/// O assunto, que é o nome do produto, e o autor.
fn summary(b: Bytes, at: usize) -> Option<(String, String)> {
    let section = at.checked_sub(28)? + b.u32(at + 16)? as usize;
    let count = b.u32(section + 4)?.min(64) as usize;
    let text = |id: u32| {
        let i = (0..count).find(|i| b.u32(section + 8 + i * 8) == Some(id))?;
        let v = section + b.u32(section + 12 + i * 8)? as usize;
        // 0x1e é texto, com o tamanho antes.
        let n = (b.u32(v)? == 0x1e).then(|| b.u32(v + 4))??.min(200) as usize;
        let d = b.get(v + 8, n)?;
        Some(plain(&d.iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>()))
    };
    // "7-Zip 26.06 (x64 edition) Package" é o nome com a versão e o resto junto.
    let name = text(3).unwrap_or_default();
    let name = name.split(" Package").next().unwrap_or_default().trim().to_string();
    Some((name, text(4).unwrap_or_default()))
}

/// O maior ícone do programa.
pub fn icon(path: &Path) -> Option<Picture> {
    Image::open(path)?.icon()
}

/// Pares de nome e valor da parte de versão. Cada bloco traz tamanho, tamanho do valor, tipo e nome.
fn strings(data: &[u8]) -> Vec<(String, String)> {
    fn walk(b: Bytes, from: usize, to: usize, depth: u8, out: &mut Vec<(String, String)>) {
        let mut at = from;
        while at + 6 < to && out.len() < 64 {
            let (Some(size), Some(value)) = (b.u16(at), b.u16(at + 2)) else { return };
            let end = at + size as usize;
            if size < 6 || end > to {
                return;
            }
            let (name, next) = b.wide(at + 6, 128);
            let next = (next + 3) & !3;
            if depth == 3 {
                out.push((name, if value > 0 && next < end { b.wide(next, 512).0 } else { String::new() }));
            } else {
                walk(b, (next + if depth == 0 { value as usize } else { 0 } + 3) & !3, end, depth + 1, out);
            }
            at = (end + 3) & !3;
        }
    }
    let mut out = Vec::new();
    walk(Bytes(data), 0, data.len(), 0, &mut out);
    out
}

/// Um item DER: tipo, conteúdo, e o que vem depois.
fn der(data: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = data.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (n, rest) = if first < 0x80 {
        (first as usize, rest)
    } else {
        let k = (first & 0x7f) as usize;
        if k == 0 || k > 4 {
            return None;
        }
        (rest.get(..k)?.iter().fold(0usize, |n, b| n << 8 | *b as usize), rest.get(k..)?)
    };
    Some((tag, rest.get(..n)?, &rest[n..]))
}

fn items(mut data: &[u8]) -> Vec<(u8, &[u8])> {
    let mut out = Vec::new();
    while let Some((tag, body, rest)) = der(data) {
        out.push((tag, body));
        data = rest;
        if out.len() > 256 {
            break;
        }
    }
    out
}

/// O nome (CN, ou a organização) do certificado que serve para assinar programas.
fn signer(pkcs7: &[u8]) -> Option<String> {
    const CODE: &[u8] = &[0x06, 0x08, 0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x03];
    const AUTHORITY: &[u8] = &[0x06, 0x03, 0x55, 0x1d, 0x13, 0x01, 0x01, 0xff, 0x04, 0x05, 0x30, 0x03, 0x01, 0x01, 0xff];
    const AUTHORITY_PATH: &[u8] = &[0x06, 0x03, 0x55, 0x1d, 0x13, 0x01, 0x01, 0xff, 0x04, 0x08, 0x30, 0x06, 0x01, 0x01, 0xff];
    let outer = items(der(pkcs7)?.1);
    let signed = items(outer.get(1).filter(|i| i.0 == 0xa0)?.1);
    let parts = items(signed.first()?.1);
    let certificates = parts.iter().find(|p| p.0 == 0xa0)?.1;
    for (_, cert) in items(certificates) {
        if !contains(cert, CODE) || contains(cert, AUTHORITY) || contains(cert, AUTHORITY_PATH) {
            continue;
        }
        let fields = items(items(cert).first()?.1);
        // [versão], número, algoritmo, emissor, validade, dono.
        let skip = usize::from(fields.first()?.0 == 0xa0);
        let owner = fields.get(4 + skip)?.1;
        let named = |id: u8| {
            items(owner).into_iter().flat_map(|(_, set)| items(set)).find_map(|(_, pair)| {
                let p = items(pair);
                p.get(1).filter(|_| p[0].1 == [0x55, 0x04, id]).map(|v| text(v.0, v.1))
            })
        };
        if let Some(n) = named(3).or_else(|| named(10)) {
            return Some(n);
        }
    }
    None
}

fn text(tag: u8, body: &[u8]) -> String {
    let t = if tag == 0x1e {
        String::from_utf16_lossy(&body.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(body).into_owned()
    };
    plain(&t)
}

/// Texto que veio de fora, sem quebras nem sinais invisíveis que mudem a ordem do que aparece.
pub fn plain(t: &str) -> String {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    t.chars().filter(|c| !hidden(*c)).take(120).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lixo_nao_derruba() {
        let dir = std::env::temp_dir().join(format!("windos-pe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.exe");
        let mut seed = 7u32;
        let mut noise = |n: usize| {
            (0..n).map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (seed >> 16) as u8
            }).collect::<Vec<u8>>()
        };
        for round in 0..400 {
            let mut d = noise(2048);
            d[0..2].copy_from_slice(b"MZ");
            d[0x3c..0x40].copy_from_slice(&128u32.to_le_bytes());
            d[128..132].copy_from_slice(b"PE\0\0");
            if round % 2 == 0 {
                d[134..136].copy_from_slice(&3u16.to_le_bytes());
            }
            std::fs::write(&f, &d).unwrap();
            let _ = (read(&f), icon(&f));
            let _ = (signer(&d), strings(&d), picture(&d[40..]));
        }
        std::fs::write(&f, b"MZ").unwrap();
        assert_eq!(read(&f), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn texto_de_fora_sai_limpo() {
        assert_eq!(plain("foto\u{202e}gpj.exe\n"), "fotogpj.exe");
    }
}
