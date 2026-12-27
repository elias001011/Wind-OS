//! O que o app precisa saber do sistema onde está rodando.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::OnceLock;

/// O nome do sistema, para as telas. Vem do os-release: trocar lá troca em todo lugar.
pub fn name() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        let text = ["/etc/os-release", "/usr/lib/os-release"].iter().find_map(|f| std::fs::read_to_string(f).ok());
        text.as_deref().and_then(|t| field(t, "NAME")).unwrap_or_else(|| "Linux".into())
    })
}

/// Um campo do os-release, sem as aspas.
fn field(text: &str, key: &str) -> Option<String> {
    let line = text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='))?;
    let value = line.trim().trim_matches(['"', '\'']);
    (!value.is_empty()).then(|| value.to_string())
}

/// Rodando direto do pendrive, onde nada do que se escolhe fica guardado.
pub fn live() -> bool {
    Path::new("/run/live").exists()
}

/// Na Wind, as preferências de tema e clima são dela. Em outro ambiente essas duas telas não aparecem.
pub fn on_wind() -> bool {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    desktop.split(':').any(|d| d.eq_ignore_ascii_case("wind"))
}

/// O programa existe?
pub fn has(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

/// Livre e total do disco onde `path` está.
pub fn space(path: &Path) -> Option<(u64, u64)> {
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // Seguro: o caminho termina em zero, e a estrutura só é lida se a chamada deu certo.
    let s = unsafe {
        if libc::statvfs(path.as_ptr(), s.as_mut_ptr()) != 0 {
            return None;
        }
        s.assume_init()
    };
    Some((s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize))
}

/// Um tamanho para ler: "42,3 GB". Conta de mil em mil, como o fabricante do disco e a loja.
pub fn size(bytes: u64) -> String {
    let units = [(1_000_000_000_000u64, "TB"), (1_000_000_000, "GB"), (1_000_000, "MB"), (1_000, "kB")];
    let Some((unit, name)) = units.into_iter().find(|(u, _)| bytes >= *u) else {
        return format!("{bytes}\u{a0}B");
    };
    let n = bytes as f64 / unit as f64;
    let text = if n >= 100.0 || name == "kB" { format!("{n:.0}") } else { format!("{n:.1}") };
    let text = text.strip_suffix(".0").unwrap_or(&text).to_string();
    format!("{}\u{a0}{name}", if wind_ui::i18n::portuguese() { text.replace('.', ",") } else { text })
}

/// Um número com separador de milhar: "12.480".
pub fn count(n: u64) -> String {
    let digits = n.to_string();
    let mark = if wind_ui::i18n::portuguese() { '.' } else { ',' };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(mark);
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_name_of_the_system() {
        assert_eq!(field("PRETTY_NAME=\"X 1\"\nNAME=\"Wind OS\"\n", "NAME").as_deref(), Some("Wind OS"));
        assert_eq!(field("ID=x\n", "NAME"), None);
    }

    #[test]
    fn sizes_and_counts_read_well() {
        assert_eq!(size(0), "0\u{a0}B");
        assert_eq!(size(42_310_000_000), "42,3\u{a0}GB");
        assert_eq!(size(476_000_000_000), "476\u{a0}GB");
        assert_eq!(size(2_000_000_000), "2\u{a0}GB");
        assert_eq!(size(12_400), "12\u{a0}kB");
        assert_eq!(count(12_480), "12.480");
        assert_eq!(count(999), "999");
        assert_eq!(count(1_000_000), "1.000.000");
    }
}
