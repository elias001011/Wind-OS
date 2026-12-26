//! Lê um programa de Linux sem executar: tipo, arquitetura e onde começa o conteúdo de um AppImage.

use std::fs::File;
use std::io::Read;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    AppImage,
    Program,
    Script,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub kind: Kind,
    /// Feito para outro processador, com o nome dele.
    pub foreign: Option<&'static str>,
    /// Onde começa o sistema de arquivos do AppImage: logo depois do programa que o abre.
    pub offset: u64,
}

pub fn read(path: &Path) -> Option<Info> {
    let mut d = [0u8; 64];
    let n = File::open(path).ok()?.read(&mut d).ok()?;
    if d.starts_with(b"#!") {
        return Some(Info { kind: Kind::Script, foreign: None, offset: 0 });
    }
    if n < 64 || !d.starts_with(b"\x7fELF") || d[5] != 1 {
        return None;
    }
    let u16_at = |at: usize| u16::from_le_bytes([d[at], d[at + 1]]) as u64;
    let (table, size, count) = if d[4] == 2 {
        (u64::from_le_bytes(d[0x28..0x30].try_into().ok()?), u16_at(0x3a), u16_at(0x3c))
    } else {
        (u32::from_le_bytes(d[0x20..0x24].try_into().ok()?) as u64, u16_at(0x2e), u16_at(0x30))
    };
    let foreign = match u16_at(0x12) {
        0x3e | 0x03 if cfg!(target_arch = "x86_64") => None,
        0xb7 if cfg!(target_arch = "aarch64") => None,
        0x3e | 0x03 => Some("PC"),
        0xb7 | 0x28 => Some("ARM"),
        0xf3 => Some("RISC-V"),
        _ => Some("?"),
    };
    let kind = if d[8..10] == *b"AI" && matches!(d[10], 1 | 2) { Kind::AppImage } else { Kind::Program };
    Some(Info { kind, foreign, offset: table.saturating_add(size * count) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conhece_o_proprio_programa() {
        let i = read(&std::env::current_exe().unwrap()).unwrap();
        assert_eq!((i.kind, i.foreign), (Kind::Program, None));
    }
}
