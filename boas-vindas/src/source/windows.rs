//! As contas de um Windows: onde ficam as pastas de cada uma, os favoritos e o papel de parede.

use super::ntfs::Ntfs;
use super::volume::{Entry, Trouble, Type, Volume};
use super::{Account, Folder, Found, Kind, Problem, favorites};
use nt_hive::Hive;
use std::fs::File;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Contas que o próprio Windows cria.
const NOT_PEOPLE: [&str; 6] = ["public", "default", "default user", "all users", "defaultuser0", "defaultapppool"];

/// Olha o disco inteiro: contas, tamanho das pastas e favoritos. Demora em disco cheio: `stop` interrompe.
pub fn look(disk: File, stop: &AtomicBool) -> Result<Found, Problem> {
    let volume: Arc<dyn Volume> = Arc::new(Ntfs::open(disk)?);
    let root = volume.root();
    let users = volume.find(&root, "Users")?.filter(Entry::is_dir).ok_or(Problem::Nobody)?;
    if volume.find(&root, "Windows")?.is_none() {
        return Err(Problem::Nobody);
    }
    let mut accounts = Vec::new();
    for user in volume.list(&users.id)? {
        if !user.is_dir() || NOT_PEOPLE.contains(&user.name.to_lowercase().as_str()) {
            continue;
        }
        // Uma conta com defeito não esconde as outras.
        match account(&volume, &user, stop) {
            Err(_) if stop.load(Ordering::Relaxed) => return Err(Problem::Stopped),
            Ok(Some(a)) => accounts.push(a),
            _ => {}
        }
    }
    let sleeping = asleep(&*volume);
    Found::new(accounts, sleeping)
}

/// O arquivo de hibernação começa com "hibr" enquanto há uma sessão guardada nele.
fn asleep(v: &dyn Volume) -> bool {
    let start = || {
        let e = v.find(&v.root(), "hiberfil.sys").ok()??;
        let mut b = [0; 4];
        (v.open(&e.id).ok()?.read(0, &mut b).ok()? == 4).then_some(b)
    };
    start().is_some_and(|b| b.eq_ignore_ascii_case(b"hibr"))
}

fn account(volume: &Arc<dyn Volume>, user: &Entry, stop: &AtomicBool) -> Result<Option<Account>, Trouble> {
    let v = &**volume;
    let Some(hive) = v.find(&user.id, "NTUSER.DAT")? else { return Ok(None) };
    // O registro diz onde as pastas estão de verdade: o OneDrive costuma mudar as três principais de lugar.
    let registry = v.small_file(&hive.id, 256 << 20).unwrap_or_default();
    let places = Places::read(&registry);

    let mut folders: Vec<Folder> = Vec::new();
    let onedrive = match places.onedrive.as_deref().map(|p| locate(p, &user.name)) {
        Some(Place::Here(p)) => v.walk(&v.root(), &p)?,
        Some(_) => None,
        None => v.find(&user.id, "OneDrive")?,
    };
    for (kind, key, usual) in KNOWN {
        let said = places.folders.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, p)| locate(p, &user.name));
        let at = match said {
            Some(Place::Elsewhere(letter)) => {
                folders.push(Folder::elsewhere(kind, tf!("Fica no disco {}:, fora daqui", letter)));
                continue;
            }
            Some(Place::Here(p)) => v.walk(&v.root(), &p)?,
            _ => None,
        };
        let at = match at {
            None => v.find(&user.id, usual)?,
            at => at,
        };
        if let Some(e) = at.filter(|e| e.ty == Type::Dir) {
            folders.push(Folder::here(kind, e.id));
        }
    }
    if let Some(o) = onedrive.filter(Entry::is_dir) {
        folders.push(Folder::here(Kind::OneDrive, o.id));
    }
    let folders = super::measured(v, folders, stop)?;
    let wallpaper = v.walk(&user.id, "AppData/Roaming/Microsoft/Windows/Themes/TranscodedWallpaper")?.map(|e| e.id);
    let browsers = favorites::find(v, &user.id, &favorites::WINDOWS);
    Ok(Some(Account { name: user.name.clone(), system: "Windows".into(), volume: volume.clone(), folders, browsers, wallpaper }))
}

/// Cada pasta, com o nome dela no registro do Windows e o caminho de sempre se o registro não disser.
const KNOWN: [(Kind, &str, &str); 6] = [
    (Kind::Documents, "Personal", "Documents"),
    (Kind::Pictures, "My Pictures", "Pictures"),
    (Kind::Music, "My Music", "Music"),
    (Kind::Videos, "My Video", "Videos"),
    (Kind::Desktop, "Desktop", "Desktop"),
    (Kind::Downloads, "{374DE290-123F-4565-9164-39C4925E467B}", "Downloads"),
];

/// Onde o registro da conta diz que as coisas estão.
#[derive(Default)]
struct Places {
    folders: Vec<(String, String)>,
    onedrive: Option<String>,
}

impl Places {
    fn read(registry: &[u8]) -> Places {
        let read = || -> Option<Places> {
            // O tamanho gravado no cabeçalho pode estar atrasado, então a conferência inteira fica de fora.
            let hive = Hive::without_validation(registry).ok()?;
            let root = hive.root_key_node().ok()?;
            let mut out = Places::default();
            if let Some(Ok(key)) = root.subpath(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders") {
                for value in key.values().and_then(|v| v.ok()).into_iter().flatten().flatten() {
                    if let (Ok(name), Ok(text)) = (value.name(), value.string_data()) {
                        out.folders.push((name.to_string_lossy(), text));
                    }
                }
            }
            if let Some(Ok(key)) = root.subpath("Environment")
                && let Some(Ok(value)) = key.value("OneDrive")
            {
                out.onedrive = value.string_data().ok();
            }
            Some(out)
        };
        read().unwrap_or_default()
    }
}

#[derive(Debug, PartialEq)]
enum Place {
    /// Neste disco, a partir da raiz.
    Here(String),
    Elsewhere(char),
    Unknown,
}

fn locate(path: &str, user: &str) -> Place {
    let path = path.trim_end_matches('\0').replace('\\', "/");
    let home = format!("/Users/{user}");
    if let Some(rest) = path.get(..13).filter(|p| p.eq_ignore_ascii_case("%USERPROFILE%")).map(|_| &path[13..]) {
        return Place::Here(home + rest);
    }
    match path.as_bytes() {
        // O disco do sistema é sempre C: para o Windows que está nele.
        [b'C' | b'c', b':', b'/', ..] => Place::Here(path[2..].to_string()),
        [letter, b':', b'/', ..] if letter.is_ascii_alphabetic() => Place::Elsewhere(letter.to_ascii_uppercase() as char),
        _ => Place::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_registry() {
        let here = |s: &str| Place::Here(s.into());
        assert_eq!(locate(r"%USERPROFILE%\OneDrive\Documentos", "ana"), here("/Users/ana/OneDrive/Documentos"));
        assert_eq!(locate(r"%userprofile%\Desktop", "ana"), here("/Users/ana/Desktop"));
        assert_eq!(locate(r"C:\Users\ana\Music", "ana"), here("/Users/ana/Music"));
        assert_eq!(locate(r"D:\Fotos", "ana"), Place::Elsewhere('D'));
        assert_eq!(locate(r"\\servidor\pasta", "ana"), Place::Unknown);
        assert_eq!(locate("", "ana"), Place::Unknown);
        assert_eq!(locate("ação", "ana"), Place::Unknown);
    }

    #[test]
    fn a_broken_registry_says_nothing() {
        assert!(Places::read(&[]).folders.is_empty() && Places::read(&[7; 9000]).folders.is_empty());
    }
}
