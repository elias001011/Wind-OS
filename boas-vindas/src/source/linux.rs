//! As contas de outro Linux: quem são, onde fica a pasta pessoal de cada uma e o que há nela.
//!
//! A pasta pessoal pode estar em outra partição ou em outro subvolume: o `fstab` de lá diz onde. Um atalho nunca é seguido.

use super::btrfs::Btrfs;
use super::ext::{self, Ext};
use super::volume::{Disk, Entry, Id, Trouble, Type, Volume};
use super::{Account, Folder, Found, Kind, Problem, favorites, lvm};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wind_ui::i18n::tr;

/// Uma partição de dados, aberta.
struct Part {
    volume: Arc<dyn Volume>,
    uuid: String,
    label: String,
    /// "grupo/nome", quando fica dentro de um LVM.
    lv: Option<String>,
}

fn parts(disk: Arc<dyn Disk>, lv: Option<String>, out: &mut Vec<Part>) -> Result<(), Trouble> {
    let mut b = vec![0; 2048];
    disk.read_at(0, &mut b)?;
    if lv.is_none() && lvm::is_lvm(&*disk) {
        for inner in lvm::open(disk)? {
            // Uma partição de troca, ou com defeito, não esconde as outras.
            let _ = parts(inner.disk, Some(inner.name), out);
        }
        return Ok(());
    }
    if b[1080..1082] == [0x53, 0xef] {
        let v = Ext::open(disk)?;
        out.push(Part { uuid: v.uuid.clone(), label: v.label.clone(), lv, volume: Arc::new(v) });
        return Ok(());
    }
    if b[..6] == *b"LUKS\xba\xbe" {
        return Err(Trouble::Encrypted);
    }
    let v = Btrfs::open(disk)?;
    out.push(Part { uuid: v.uuid.clone(), label: v.label.clone(), lv, volume: Arc::new(v) });
    Ok(())
}

/// Olha todas as partições de um Linux juntas. Demora em disco cheio: `stop` interrompe.
pub fn look(disks: Vec<Arc<dyn Disk>>, stop: &AtomicBool) -> Result<Found, Problem> {
    let mut all = Vec::new();
    let mut trouble = None;
    for d in disks {
        if let Err(t) = parts(d, None, &mut all) {
            trouble = Some(t);
        }
    }
    let mut homes = homes(&all);
    // O mesmo nome em duas versões do mesmo sistema não diz qual é qual.
    let names: Vec<(String, String)> = homes.iter().map(|h| (h.system.clone(), h.version.clone())).collect();
    for h in &mut homes {
        if names.iter().any(|(s, v)| *s == h.system && *v != h.version) {
            h.system = format!("{} {}", h.system, h.version).trim_end().to_string();
        }
    }
    let mut accounts = Vec::new();
    for h in homes {
        match account(&h, stop) {
            Err(_) if stop.load(Ordering::Relaxed) => return Err(Problem::Stopped),
            Ok(a) => accounts.push(a),
            Err(t) => trouble = Some(t),
        }
    }
    ext::close();
    match (Found::new(accounts, false), trouble) {
        (Err(Problem::Nobody), Some(t)) => Err(t.into()),
        (found, _) => found,
    }
}

struct Home {
    volume: Arc<dyn Volume>,
    id: Id,
    user: String,
    system: String,
    version: String,
}

/// Uma linha do fstab que interessa: de onde vem, onde aparece e em que subvolume.
#[derive(Debug, PartialEq)]
struct Mount {
    from: String,
    at: String,
    inner: String,
}

fn mounts(fstab: &str) -> Vec<Mount> {
    let one = |l: &str| {
        let mut w = l.split_whitespace();
        let (from, at, _, options) = (w.next()?, w.next()?, w.next()?, w.next().unwrap_or_default());
        if from.starts_with('#') || !at.starts_with('/') {
            return None;
        }
        let inner = options.split(',').find_map(|o| o.strip_prefix("subvol=")).unwrap_or_default();
        let plain = |t: &str| t.replace("\\040", " ").trim_matches('"').to_string();
        Some(Mount { from: plain(from), at: plain(at).trim_end_matches('/').to_string(), inner: plain(inner) })
    };
    let mut all: Vec<Mount> = fstab.lines().filter_map(one).collect();
    // O lugar mais específico vale mais.
    all.sort_by_key(|m| std::cmp::Reverse(m.at.len()));
    all
}

/// O que está escrito no fstab é esta partição?
fn is_from(p: &Part, from: &str) -> bool {
    let value = |k: &str| from.strip_prefix(k).map(|v| v.trim_matches('"'));
    if let Some(u) = value("UUID=").or(from.strip_prefix("/dev/disk/by-uuid/")) {
        return p.uuid.eq_ignore_ascii_case(u);
    }
    if let Some(l) = value("LABEL=").or(from.strip_prefix("/dev/disk/by-label/")) {
        return p.label == l;
    }
    let Some(lv) = &p.lv else { return false };
    // Em /dev/mapper o traço separa o grupo do nome, e um traço de verdade é dobrado.
    let mapped = lv.split('/').map(|n| n.replace('-', "--")).collect::<Vec<_>>().join("-");
    from == format!("/dev/{lv}") || from.strip_prefix("/dev/mapper/") == Some(&mapped)
}

fn field(text: &str, key: &str) -> Option<String> {
    let v = text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='))?.trim().trim_matches(['"', '\'']);
    (!v.is_empty()).then(|| v.chars().filter(|c| !c.is_control()).take(40).collect())
}

/// Contas de pessoas, com a pasta pessoal de cada uma.
fn people(passwd: &str) -> Vec<(String, String)> {
    let one = |l: &str| {
        let f: Vec<&str> = l.split(':').collect();
        let [name, _, uid, _, _, home, ..] = f[..] else { return None };
        let uid: u32 = uid.parse().ok()?;
        ((1000..60_000).contains(&uid) && home.starts_with('/') && home.len() > 1).then(|| (name.to_string(), home.to_string()))
    };
    passwd.lines().filter_map(one).collect()
}

fn homes(all: &[Part]) -> Vec<Home> {
    let mut out: Vec<Home> = Vec::new();
    let mut add = |p: &Part, e: Entry, user: String, system: &str, version: &str| {
        // Duas entradas para a mesma pasta: a primeira, que é a do sistema, vale.
        if e.ty == Type::Dir && !out.iter().any(|h| h.id == e.id && Arc::ptr_eq(&h.volume, &p.volume)) {
            out.push(Home { volume: p.volume.clone(), id: e.id, user, system: system.into(), version: version.into() });
        }
    };
    for p in all {
        let v = &*p.volume;
        // No Btrfs o sistema costuma ficar em um subvolume, que aparece como uma pasta.
        let below = v.list(&v.root()).unwrap_or_default().into_iter().filter(|e| e.is_dir()).map(|e| e.id);
        for base in std::iter::once(v.root()).chain(below) {
            let release = v.text(&base, "usr/lib/os-release").or_else(|| v.text(&base, "etc/os-release"));
            let (Some(release), Some(passwd)) = (release, v.text(&base, "etc/passwd")) else { continue };
            let system = field(&release, "NAME").unwrap_or_else(|| "Linux".into());
            let version = field(&release, "VERSION_ID").unwrap_or_default();
            let mounts = mounts(&v.text(&base, "etc/fstab").unwrap_or_default());
            for (user, home) in people(&passwd) {
                let elsewhere = mounts.iter().filter(|m| !m.at.is_empty()).find_map(|m| {
                    let rest = home.strip_prefix(&m.at).filter(|r| r.is_empty() || r.starts_with('/'))?;
                    let from = all.iter().find(|p| is_from(p, &m.from))?;
                    let e = from.volume.walk(&from.volume.root(), &format!("{}/{rest}", m.inner)).ok()??;
                    Some((from, e))
                });
                let here = || Some((p, v.walk(&base, &home).ok()??));
                if let Some((p, e)) = elsewhere.or_else(here) {
                    add(p, e, user, &system, &version);
                }
            }
        }
    }
    // Uma partição só com as pastas pessoais, de um sistema que não está aqui ou não disse onde elas ficam.
    for p in all {
        let v = &*p.volume;
        for base in ["", "home", "@home", "var/home", "@/home", "root/home"] {
            let dir =
                if base.is_empty() { Some(v.root()) } else { v.walk(&v.root(), base).ok().flatten().filter(Entry::is_dir).map(|e| e.id) };
            for e in dir.and_then(|d| v.list(&d).ok()).unwrap_or_default() {
                let lived_in =
                    |e: &Entry| e.is_dir() && [".config", ".bashrc", ".profile"].iter().any(|n| matches!(v.find(&e.id, n), Ok(Some(_))));
                if !e.name.starts_with('.') && e.name != "root" && e.name != "skel" && lived_in(&e) {
                    let user = e.name.clone();
                    add(p, e, user, "Linux", "");
                }
            }
        }
    }
    out
}

/// O nome de cada pasta no arquivo que diz onde elas ficam, e como costumam se chamar sem ele.
const KNOWN: [(Kind, &str, [&str; 2]); 6] = [
    (Kind::Documents, "XDG_DOCUMENTS_DIR", ["Documents", "Documentos"]),
    (Kind::Pictures, "XDG_PICTURES_DIR", ["Pictures", "Imagens"]),
    (Kind::Music, "XDG_MUSIC_DIR", ["Music", "Músicas"]),
    (Kind::Videos, "XDG_VIDEOS_DIR", ["Videos", "Vídeos"]),
    (Kind::Desktop, "XDG_DESKTOP_DIR", ["Desktop", "Área de Trabalho"]),
    (Kind::Downloads, "XDG_DOWNLOAD_DIR", ["Downloads", "Transferências"]),
];

/// Onde o arquivo diz que uma pasta está: dentro da pasta pessoal, fora dela, ou em lugar nenhum.
#[derive(Debug, PartialEq)]
enum Place {
    Inside(String),
    Outside,
    Unsaid,
}

fn place(dirs: &str, key: &str) -> Place {
    let line = dirs.lines().rev().find_map(|l| l.trim().strip_prefix(key)?.trim_start().strip_prefix('='));
    let Some(path) = line.map(|v| v.trim().trim_matches('"').trim_end_matches('/')) else { return Place::Unsaid };
    match path.strip_prefix("$HOME").or(path.strip_prefix("${HOME}")) {
        // A própria pasta pessoal quer dizer "não uso esta".
        Some("") => Place::Unsaid,
        Some(rest) if rest.starts_with('/') && !rest.split('/').any(|p| p == "..") => Place::Inside(rest.to_string()),
        _ => Place::Outside,
    }
}

fn account(h: &Home, stop: &AtomicBool) -> Result<Account, Trouble> {
    let v = &*h.volume;
    let top = v.list(&h.id)?;
    // Pasta pessoal guardada embaralhada, de versões antigas do Ubuntu e do Mint.
    if top.iter().any(|e| e.name == ".ecryptfs") && !top.iter().any(|e| e.name == ".config") {
        return Err(Trouble::Encrypted);
    }
    let dirs = v.text(&h.id, ".config/user-dirs.dirs").unwrap_or_default();
    let mut folders = Vec::new();
    for (kind, key, usual) in KNOWN {
        let said = place(&dirs, key);
        let at = match &said {
            Place::Inside(p) => v.walk(&h.id, p)?,
            Place::Outside => None,
            Place::Unsaid => usual.iter().find_map(|n| top.iter().find(|e| e.name == *n).cloned()),
        };
        match at {
            Some(e) if e.is_dir() => folders.push(Folder::here(kind, e.id)),
            Some(e) if e.ty != Type::Link => {}
            None if said != Place::Outside => {}
            _ => folders.push(Folder::elsewhere(kind, tr("Fica em outro lugar, fora daqui").into())),
        }
    }
    // O que a pessoa criou por conta própria. As configurações, que são escondidas, e os programas ficam lá.
    let taken: Vec<Id> = folders.iter().filter_map(|f| f.id.clone()).collect();
    let mine = |e: &Entry| !e.name.starts_with('.') && e.name != "snap" && !taken.contains(&e.id);
    let mut others = Folder::here(Kind::Others, h.id.clone());
    others.names = top.iter().filter(|e| e.is_dir() && mine(e)).map(|e| e.name.clone()).collect();
    others.names.sort_by_key(|n| n.to_lowercase());
    others.skip = top.iter().filter(|e| !mine(e)).map(|e| e.id.clone()).collect();
    folders.push(others);

    let folders = super::measured(v, folders, stop)?;
    let browsers = favorites::find(v, &h.id, &favorites::LINUX);
    Ok(Account { name: h.user.clone(), system: h.system.clone(), volume: h.volume.clone(), folders, browsers, wallpaper: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_where_the_folders_are() {
        let dirs = "# comentário\nXDG_DESKTOP_DIR=\"$HOME/Área de trabalho\"\nXDG_MUSIC_DIR=\"$HOME/\"\nXDG_VIDEOS_DIR=\"/mnt/dados/Vídeos\"\nXDG_PICTURES_DIR=\"$HOME/../bia\"\n";
        assert_eq!(place(dirs, "XDG_DESKTOP_DIR"), Place::Inside("/Área de trabalho".into()));
        assert_eq!(place(dirs, "XDG_MUSIC_DIR"), Place::Unsaid);
        assert_eq!(place(dirs, "XDG_DOCUMENTS_DIR"), Place::Unsaid);
        assert_eq!((place(dirs, "XDG_VIDEOS_DIR"), place(dirs, "XDG_PICTURES_DIR")), (Place::Outside, Place::Outside));
    }

    #[test]
    fn reads_the_accounts_of_people() {
        let text = "root:x:0:0:root:/root:/bin/bash\nana:x:1000:1000:Ana,,,:/home/ana:/bin/bash\nnobody:x:65534:65534::/nonexistent:/x\nvazia:x:1001:1001::/:/x\nlixo\n";
        assert_eq!(people(text), [("ana".to_string(), "/home/ana".to_string())]);
    }

    #[test]
    fn reads_the_mounts() {
        let text = "# x\nUUID=ab / btrfs subvol=/@,defaults 0 0\nUUID=ab /home btrfs defaults,subvol=/@home 0 0\n/dev/mapper/vg--a-home /home/ana ext4 defaults 0 2\nswap none swap sw 0 0\n";
        let all = mounts(text);
        assert_eq!(all.iter().map(|m| &m.at[..]).collect::<Vec<_>>(), ["/home/ana", "/home", ""]);
        assert_eq!(all[1].inner, "/@home");
        let part = Part {
            volume: Arc::new(super::super::ntfs::Ntfs::example()),
            uuid: "AB".into(),
            label: "x".into(),
            lv: Some("vg-a/home".into()),
        };
        assert!(is_from(&part, "/dev/mapper/vg--a-home") && is_from(&part, "/dev/vg-a/home") && is_from(&part, "UUID=ab"));
        assert!(!is_from(&part, "UUID=cd") && !is_from(&part, "/dev/sda1") && is_from(&part, "LABEL=x"));
    }
}
