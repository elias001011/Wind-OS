//! O que falta para este computador funcionar inteiro. Se não falta nada, a tela nem aparece.

use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Missing {
    /// Nome no `windos-aplicativos`.
    pub id: &'static str,
    pub icon: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
}

pub const NVIDIA: Missing =
    Missing { id: "nvidia", icon: "chip", title: "Driver da NVIDIA", detail: "Sem ele os jogos ficam lentos. Ainda é experimental aqui." };
pub const BROADCOM: Missing = Missing {
    id: "broadcom",
    icon: "wifi",
    title: "Driver do Wi-Fi Broadcom",
    detail: "Esta placa não funciona só com o que vem no sistema. Use um cabo para baixar.",
};
pub const CODECS: Missing =
    Missing { id: "codecs", icon: "film", title: "Codecs de vídeo e música", detail: "Para abrir MP4, MP3 e outros formatos comuns." };

/// Um aparelho PCI: fabricante, tipo e se algum driver cuida dele.
#[derive(Debug, PartialEq)]
struct Device {
    vendor: u32,
    class: u32,
    driver: String,
}

fn devices(root: &Path) -> Vec<Device> {
    let number = |f: &Path| fs::read_to_string(f).ok().and_then(|t| u32::from_str_radix(t.trim().trim_start_matches("0x"), 16).ok());
    let one = |d: fs::DirEntry| {
        let p = d.path();
        let driver = fs::read_link(p.join("driver")).ok().and_then(|l| Some(l.file_name()?.to_string_lossy().into_owned()));
        Some(Device { vendor: number(&p.join("vendor"))?, class: number(&p.join("class"))? >> 8, driver: driver.unwrap_or_default() })
    };
    fs::read_dir(root).into_iter().flatten().flatten().filter_map(one).collect()
}

pub fn missing() -> Vec<Missing> {
    let plugin =
        |n: &str| ["x86_64-linux-gnu", "aarch64-linux-gnu"].iter().any(|a| Path::new(&format!("/usr/lib/{a}/gstreamer-1.0/{n}")).exists());
    let mut all = which(&devices(Path::new("/sys/bus/pci/devices")), plugin("libgstlibav.so"));
    // Só oferece o que o sistema sabe instalar.
    all.retain(|m| crate::apps::has(m.id));
    all
}

fn which(all: &[Device], codecs: bool) -> Vec<Missing> {
    let mut out = Vec::new();
    // 0x03: vídeo. O driver livre é o "nouveau"; "nvidia" já é o do fabricante.
    if all.iter().any(|d| d.vendor == 0x10de && d.class >> 8 == 0x03 && d.driver != "nvidia") {
        out.push(NVIDIA);
    }
    // 0x0280: Wi-Fi. Só quando nenhum driver do sistema serve.
    if all.iter().any(|d| d.vendor == 0x14e4 && d.class == 0x0280 && d.driver.is_empty()) {
        out.push(BROADCOM);
    }
    if !codecs {
        out.push(CODECS);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_only_for_what_is_missing() {
        let d = |vendor, class, driver: &str| Device { vendor, class, driver: driver.into() };
        assert_eq!(which(&[d(0x1002, 0x0300, "amdgpu"), d(0x10ec, 0x0280, "rtw88")], true), []);
        assert_eq!(which(&[d(0x10de, 0x0302, "nouveau"), d(0x14e4, 0x0280, "")], true), [NVIDIA, BROADCOM]);
        assert_eq!(which(&[d(0x10de, 0x0300, "nvidia"), d(0x14e4, 0x0280, "brcmfmac"), d(0x10de, 0x0403, "")], false), [CODECS]);
    }
}
