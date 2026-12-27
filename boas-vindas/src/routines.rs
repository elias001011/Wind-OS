//! O que o sistema pode fazer sozinho: como está agora, e o pedido de mudar o que precisa da senha de administrador.
//!
//! Quem faz é a Wind, com o ajudante dela, o mesmo das Configurações. O nosso, `rotinas`, só repassa pedidos fixos a ele, para
//! uma senha só valer para todos.

use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};
use wind_ui::i18n::tr;

const HELPER: &str = "/usr/share/windos/boas-vindas/rotinas";
const WIND: &str = "/usr/lib/wind/wind-sistema";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clean {
    Never,
    TenDays,
    Month,
}

impl Clean {
    pub const ALL: [Clean; 3] = [Clean::Never, Clean::TenDays, Clean::Month];

    pub fn name(self) -> &'static str {
        match self {
            Clean::Never => tr("Não"),
            Clean::TenDays => tr("A cada 10 dias"),
            Clean::Month => tr("Uma vez por mês"),
        }
    }

    fn word(self) -> &'static str {
        match self {
            Clean::Never => "nao",
            Clean::TenDays => "dez",
            Clean::Month => "mes",
        }
    }

    /// Como está. Nada onde não dá para agendar.
    fn now(root: &Path) -> Option<Clean> {
        let at = |p: &str| root.join(p);
        if !at("run/systemd/system").is_dir() || !at("usr/lib/systemd/system/wind-limpeza.timer").exists() {
            return None;
        }
        let on = at("etc/systemd/system/timers.target.wants/wind-limpeza.timer").symlink_metadata().is_ok();
        let ten = at("etc/systemd/system/wind-limpeza.timer.d/dez-dias.conf").exists();
        Some(if !on {
            Clean::Never
        } else if ten {
            Clean::TenDays
        } else {
            Clean::Month
        })
    }
}

/// As cópias do sistema.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Copies {
    /// O Wind OS faz uma antes de cada atualização, sem nada para ligar.
    Always,
    /// Nos outros casos é o Timeshift, que só é baixado quando a pessoa liga.
    Choice(bool),
}

impl Copies {
    fn now(root: &Path) -> Copies {
        let text = std::fs::read_to_string(root.join("var/lib/windos/copias.json")).unwrap_or_default();
        let ready = serde_json::from_str::<Value>(&text).is_ok_and(|v| v["disponivel"] == true);
        if ready { Copies::Always } else { Copies::Choice(root.join("etc/wind/ponto-antes-de-atualizar").exists()) }
    }
}

/// Um estado, ou as escolhas da pessoa. O que não existe neste computador fica vazio e não vira linha.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Routines {
    pub clean: Option<Clean>,
    pub copies: Option<Copies>,
    /// Swap no disco, em GB. Zero é desligado. A Wind 0.8.0 ainda não tem este pedido: nela, fica vazio.
    pub swap: Option<u64>,
}

impl Routines {
    pub fn now() -> Self {
        #[cfg(debug_assertions)]
        if crate::example::on() {
            return Routines { clean: Some(Clean::Never), copies: Some(Copies::Always), swap: Some(0) };
        }
        Self::at(Path::new("/"))
    }

    fn at(root: &Path) -> Self {
        // Sem o ajudante da Wind não há a quem pedir. As cópias do Wind OS existem de qualquer jeito.
        let able = root.join(WIND.trim_start_matches('/')).exists();
        let copies = Copies::now(root);
        Routines {
            clean: Clean::now(root).filter(|_| able),
            copies: Some(copies).filter(|c| able || *c == Copies::Always),
            swap: swap(root),
        }
    }

    /// O que pedir para ir de `self` a `to`. Vazio quando nada mudou.
    fn asks(&self, to: &Routines) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(c) = to.clean.filter(|_| to.clean != self.clean) {
            out.push(format!("limpeza={}", c.word()));
        }
        if let Some(s) = to.swap.filter(|_| to.swap != self.swap) {
            out.push(format!("swap={}", if s == 0 { "nao".into() } else { s.to_string() }));
        }
        // Por último o que pode precisar baixar algo.
        if let Some(Copies::Choice(on)) = to.copies.filter(|_| to.copies != self.copies) {
            out.push(format!("copias={}", if on { "sim" } else { "nao" }));
        }
        out
    }

    pub fn differs(&self, to: &Routines) -> bool {
        !self.asks(to).is_empty()
    }

    /// Pede a senha, uma vez, e espera terminar. O erro vazio quer dizer que a pessoa cancelou.
    pub async fn change(self, to: Routines) -> Result<(), String> {
        let asks = self.asks(&to);
        let done = gtk::gio::spawn_blocking(move || {
            let run = Command::new("pkexec").arg(HELPER).args(asks).stdin(Stdio::null()).stderr(Stdio::null()).output();
            match run.map(|o| (o.status.code(), String::from_utf8_lossy(&o.stdout).trim().to_string())) {
                Ok((Some(0), _)) => Ok(()),
                Ok((Some(126), _)) => Err(String::new()),
                Ok((Some(127), _)) => Err(tr("A senha de administrador não foi confirmada.").into()),
                Ok((_, what)) if what == "copias" => Err(tr("Não deu para ligar as cópias. Confira a internet.").into()),
                Ok((_, what)) if what == "swap" => Err(tr("Não deu para mudar o swap. Veja em Configurações, Armazenamento.").into()),
                _ => Err(tr("Não deu certo.").into()),
            }
        });
        done.await.unwrap_or_else(|_| Err(tr("Não deu certo.").into()))
    }
}

const NOTE: &str = "# Swap no disco, ligado nas configurações da Wind: ";

/// O tamanho de agora, que pode ter sido escolhido no instalador. Nada se a Wind instalada não sabe fazer, ou se o disco não aceita.
fn swap(root: &Path) -> Option<u64> {
    let read = |f: &str| std::fs::read_to_string(root.join(f)).unwrap_or_default();
    if !read(WIND.trim_start_matches('/')).lines().any(|l| l == "swap)") {
        return None;
    }
    // A marca vale mais que o fstab, porque não volta no tempo com as cópias do sistema.
    let table = read("etc/fstab");
    let written = table.lines().find_map(|l| l.strip_prefix(NOTE)?.strip_suffix(" GB")?.parse().ok());
    if let Some(now) = read("var/cache/wind/swap").trim().parse().ok().or(written) {
        return Some(now);
    }
    let mounts = read("proc/self/mountinfo");
    let ours = mounts.lines().rfind(|l| l.split(' ').nth(4) == Some("/"));
    let kind = ours.and_then(|l| l.split_once(" - ")?.1.split(' ').next());
    // O arquivo de outro programa fica com quem o fez.
    let free = !root.join("swap").exists() && !root.join("swapfile").exists();
    (free && matches!(kind, Some("btrfs" | "ext4" | "xfs"))).then_some(0)
}

/// Os tamanhos que cabem no disco, com a folga que a Wind exige, e o de agora. Zero é nenhum.
pub fn sizes(now: u64) -> Vec<u64> {
    #[cfg(debug_assertions)]
    if crate::example::on() {
        return fits(400_000_000_000, 500_000_000_000, now);
    }
    let (free, total) = crate::system::space(Path::new("/")).unwrap_or_default();
    fits(free, total, now)
}

fn fits(free: u64, total: u64, now: u64) -> Vec<u64> {
    let keep = (total / 10).clamp(5_000_000_000, 20_000_000_000);
    let free = free + (now << 30);
    let sizes = [2, 4, 8, 16, 32].into_iter().filter(|s| now == *s || free >= keep + (s << 30));
    std::iter::once(0).chain(sizes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn put(root: &Path, file: &str, text: &str) {
        let f = root.join(file);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, text).unwrap();
    }

    #[test]
    fn reads_how_it_is_now() {
        let root = std::env::temp_dir().join(format!("rotinas-{}", std::process::id()));
        fs::create_dir_all(root.join("run/systemd/system")).unwrap();
        assert_eq!(Routines::at(&root), Routines { clean: None, copies: None, swap: None });
        put(&root, "var/lib/windos/copias.json", r#"{"disponivel": true, "copias": []}"#);
        assert_eq!(Routines::at(&root).copies, Some(Copies::Always));
        put(&root, "usr/lib/wind/wind-sistema", "");
        put(&root, "usr/lib/systemd/system/wind-limpeza.timer", "");
        assert_eq!(Routines::at(&root).clean, Some(Clean::Never));
        put(&root, "etc/systemd/system/timers.target.wants/wind-limpeza.timer", "");
        assert_eq!(Routines::at(&root).clean, Some(Clean::Month));
        put(&root, "etc/systemd/system/wind-limpeza.timer.d/dez-dias.conf", "");
        assert_eq!(Routines::at(&root).clean, Some(Clean::TenDays));
        // Um disco que não permite cópias.
        put(&root, "var/lib/windos/copias.json", r#"{"disponivel": false}"#);
        assert_eq!(Routines::at(&root).copies, Some(Copies::Choice(false)));
        put(&root, "etc/wind/ponto-antes-de-atualizar", "");
        assert_eq!(Routines::at(&root).copies, Some(Copies::Choice(true)));
        // A Wind 0.8.0 não tem o swap. Com a seguinte, vale o disco, depois o fstab e por fim a marca.
        assert_eq!(Routines::at(&root).swap, None);
        put(&root, "usr/lib/wind/wind-sistema", "case x in\nswap)\n;;\nesac\n");
        assert_eq!(Routines::at(&root).swap, None);
        put(&root, "proc/self/mountinfo", "1 0 0:1 /@ / rw - btrfs /dev/x rw\n2 1 0:2 / /boot rw - vfat /dev/y rw\n");
        assert_eq!(Routines::at(&root).swap, Some(0));
        put(&root, "swapfile", "");
        assert_eq!(Routines::at(&root).swap, None);
        put(&root, "etc/fstab", "UUID=a / ext4 x 0 1\n# Swap no disco, ligado nas configurações da Wind: 4 GB\n");
        assert_eq!(Routines::at(&root).swap, Some(4));
        put(&root, "var/cache/wind/swap", "8\n");
        assert_eq!(Routines::at(&root).swap, Some(8));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn offers_only_what_fits() {
        let gb = 1_000_000_000;
        assert_eq!(fits(400 * gb, 500 * gb, 0), [0, 2, 4, 8, 16, 32]);
        assert_eq!(fits(30 * gb, 100 * gb, 0), [0, 2, 4, 8, 16]);
        assert_eq!(fits(6 * gb, 100 * gb, 0), [0]);
        assert_eq!(fits(6 * gb, 100 * gb, 8), [0, 2, 4, 8]);
    }

    #[test]
    fn asks_only_for_what_changed() {
        let now = Routines { clean: Some(Clean::Never), copies: Some(Copies::Choice(false)), swap: None };
        assert!(!now.differs(&now));
        let to = Routines { clean: Some(Clean::TenDays), ..now };
        assert_eq!(now.asks(&to), ["limpeza=dez"]);
        let to = Routines { copies: Some(Copies::Choice(true)), ..to };
        assert_eq!(now.asks(&to), ["limpeza=dez", "copias=sim"]);
        assert_eq!(to.asks(&now), ["limpeza=nao", "copias=nao"]);
        let off = Routines { swap: Some(0), ..now };
        assert_eq!(off.asks(&Routines { swap: Some(8), ..off }), ["swap=8"]);
        assert_eq!(Routines { swap: Some(8), ..off }.asks(&off), ["swap=nao"]);
        let always = Routines { copies: Some(Copies::Always), ..now };
        assert!(!always.differs(&always));
    }
}
