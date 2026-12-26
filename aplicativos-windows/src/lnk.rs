//! Lê os atalhos (.lnk) que um instalador cria, para saber qual é o programa.

/// Para onde um atalho aponta. Os caminhos são do Windows: `C:\Program Files\...`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub target: String,
    pub args: String,
    pub dir: String,
}

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn wide(d: &[u8]) -> String {
    let units: Vec<u16> = d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|u| *u != 0).collect();
    String::from_utf16_lossy(&units)
}

/// Texto de 8 bits. O Windows usaria a página de código dele; os acentos do Português estão na mesma posição.
fn narrow(d: &[u8]) -> String {
    d.iter().take_while(|b| **b != 0).map(|b| *b as char).collect()
}

pub fn read(d: &[u8]) -> Option<Link> {
    if u32_at(d, 0)? != 0x4c || d.get(4..20)? != [1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46] {
        return None;
    }
    let flags = u32_at(d, 0x14)?;
    let has = |bit: usize| flags >> bit & 1 == 1;
    let mut at = 0x4c;
    if has(0) {
        at += 2 + u16_at(d, at)?;
    }
    let mut out = Link::default();
    if has(1) {
        let size = u32_at(d, at)?;
        let info = d.get(at..at.checked_add(size)?)?;
        if u32_at(info, 8)? & 1 == 1 {
            let part = |n: usize| info.get(u32_at(info, n)?..);
            let long = u32_at(info, 4)? >= 0x24;
            let base = long.then(|| part(0x1c).map(wide)).flatten().filter(|t| !t.is_empty());
            let rest = long.then(|| part(0x20).map(wide)).flatten().filter(|t| !t.is_empty());
            out.target = base.or_else(|| part(0x10).map(narrow))? + &rest.or_else(|| part(0x18).map(narrow)).unwrap_or_default();
        }
        at += size;
    }
    // Nome, caminho relativo, pasta, argumentos e ícone, cada um só se existir.
    for bit in 2..7 {
        if !has(bit) {
            continue;
        }
        let n = u16_at(d, at)? * if has(7) { 2 } else { 1 };
        let raw = d.get(at + 2..at + 2 + n)?;
        let text = if has(7) { wide(raw) } else { narrow(raw) };
        match bit {
            4 => out.dir = text,
            5 => out.args = text,
            _ => {}
        }
        at += 2 + n;
    }
    // Atalho com variável, como %ProgramFiles%: o caminho vem em um bloco no fim.
    while out.target.is_empty() {
        let size = u32_at(d, at)?;
        if size < 8 {
            return None;
        }
        if u32_at(d, at + 4)? == 0xa000_0001 {
            out.target = wide(d.get(at + 268..at + 788)?);
        }
        at += size;
    }
    Some(out)
}

/// Separa os argumentos de um atalho: por espaço, menos dentro de aspas.
pub fn split(args: &str) -> Vec<String> {
    let (mut out, mut now, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for c in args.chars() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut now));
                }
                any = false;
            }
            c => {
                now.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(now);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(target: &str, args: &str) -> Vec<u8> {
        let mut d = vec![0x4c, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];
        d.extend((1u32 << 1 | 1 << 5 | 1 << 7).to_le_bytes());
        d.resize(0x4c, 0);
        let size = 0x1c + target.len() + 2;
        for v in [size, 0x1c, 1, 0, 0x1c, 0, size - 1] {
            d.extend((v as u32).to_le_bytes());
        }
        d.extend(target.bytes());
        d.extend([0, 0]);
        d.extend((args.len() as u16).to_le_bytes());
        args.encode_utf16().for_each(|u| d.extend(u.to_le_bytes()));
        d
    }

    #[test]
    fn le_destino_e_argumentos() {
        let l = read(&sample("C:\\Jogos\\a.exe", "-x 1")).unwrap();
        assert_eq!((l.target.as_str(), l.args.as_str()), ("C:\\Jogos\\a.exe", "-x 1"));
    }

    #[test]
    fn atalho_cortado_nao_derruba() {
        let d = sample("C:\\Jogos\\a.exe", "-x 1");
        for n in 0..d.len() {
            let _ = read(&d[..n]);
        }
        let mut d = d;
        for i in 0..d.len() {
            let old = std::mem::replace(&mut d[i], 0xff);
            let _ = read(&d);
            d[i] = old;
        }
    }

    #[test]
    fn separa_argumentos() {
        assert_eq!(split(r#"-a "C:\\Meus Jogos\\x.ini"  -b "" "#.replace("\\\\", "\\").as_str()), ["-a", "C:\\Meus Jogos\\x.ini", "-b", ""]);
    }
}
