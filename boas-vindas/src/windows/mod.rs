//! O Windows que está no mesmo computador: o que dá para trazer dele.

pub mod copy;
pub mod disk;
pub mod favorites;
mod ntfs;

use favorites::Browser;
use nt_hive::Hive;
use ntfs::{Entry, ROOT, Trouble, Volume};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Documents,
    Pictures,
    Music,
    Videos,
    Desktop,
    Downloads,
    /// O que está solto na pasta do OneDrive, fora das de cima.
    OneDrive,
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Documents, Kind::Pictures, Kind::Music, Kind::Videos, Kind::Desktop, Kind::Downloads, Kind::OneDrive];

    /// Nome no registro do Windows, e o caminho de sempre se o registro não disser.
    fn known(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Kind::Documents => ("Personal", "Documents"),
            Kind::Pictures => ("My Pictures", "Pictures"),
            Kind::Music => ("My Music", "Music"),
            Kind::Videos => ("My Video", "Videos"),
            Kind::Desktop => ("Desktop", "Desktop"),
            Kind::Downloads => ("{374DE290-123F-4565-9164-39C4925E467B}", "Downloads"),
            Kind::OneDrive => return None,
        })
    }
}

/// O tamanho de uma pasta, somado arquivo por arquivo.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Total {
    pub files: u64,
    pub bytes: u64,
    /// Só na nuvem: o conteúdo não está no disco.
    pub away: u64,
}

#[derive(Clone, Debug)]
pub struct Folder {
    pub kind: Kind,
    /// Vazio quando ela fica em outro disco.
    record: Option<u64>,
    /// A letra desse outro disco.
    pub other_disk: Option<char>,
    pub total: Total,
}

#[derive(Clone)]
pub struct Account {
    pub name: String,
    pub folders: Vec<Folder>,
    pub browsers: Vec<Browser>,
    /// Imagem de fundo em uso.
    wallpaper: Option<u64>,
}

impl Account {
    pub fn has_wallpaper(&self) -> bool {
        self.wallpaper.is_some()
    }
}

/// O que há em um disco do Windows.
#[derive(Clone)]
pub struct Found {
    volume: Arc<Volume>,
    pub accounts: Vec<Account>,
    /// O Windows foi desligado com a inicialização rápida, ou hibernou.
    pub sleeping: bool,
}

#[cfg(debug_assertions)]
impl Found {
    /// Para fotografar as telas.
    pub fn example() -> Found {
        use favorites::{Mark, Marks};
        let folder = |kind, files, mb: u64, away| Folder {
            kind,
            record: Some(1),
            other_disk: None,
            total: Total { files, bytes: mb * 1_000_000, away },
        };
        let marks = |name, n| {
            let page = Mark::Page { name: String::new(), url: String::new() };
            Browser { name, marks: Marks { bar: vec![page; n], other: vec![] } }
        };
        let account = Account {
            name: "Ana".into(),
            folders: vec![
                folder(Kind::Documents, 3_204, 12_400, 37),
                folder(Kind::Pictures, 18_950, 21_700, 0),
                folder(Kind::Music, 640, 5_100, 0),
                folder(Kind::Videos, 82, 2_900, 0),
                folder(Kind::Desktop, 46, 210, 0),
                folder(Kind::Downloads, 1_377, 38_600, 0),
            ],
            browsers: vec![marks("Chrome", 214), marks("Edge", 31)],
            wallpaper: Some(1),
        };
        Found { volume: Arc::new(Volume::example()), accounts: vec![account], sleeping: false }
    }
}

#[derive(Debug, PartialEq)]
pub enum Problem {
    /// Tem arquivos, mas nenhum Windows.
    NoWindows,
    /// A pessoa desistiu.
    Stopped,
    Broken,
}

impl From<Trouble> for Problem {
    fn from(_: Trouble) -> Self {
        Problem::Broken
    }
}

/// Contas que o próprio Windows cria.
const NOT_PEOPLE: [&str; 6] = ["public", "default", "default user", "all users", "defaultuser0", "defaultapppool"];

/// Olha o disco inteiro: contas, tamanho das pastas e favoritos. Demora em disco cheio: `stop` interrompe.
pub fn look(disk: std::fs::File, stop: &AtomicBool) -> Result<Found, Problem> {
    let volume = Arc::new(Volume::open(disk)?);
    let users = volume.find(ROOT, "Users")?.filter(Entry::is_dir).ok_or(Problem::NoWindows)?;
    if volume.find(ROOT, "Windows")?.is_none() {
        return Err(Problem::NoWindows);
    }
    let mut accounts = Vec::new();
    for user in volume.list(users.record)? {
        if !user.is_dir() || user.is_link() || NOT_PEOPLE.contains(&user.name.to_lowercase().as_str()) {
            continue;
        }
        // Uma conta com defeito não esconde as outras.
        match account(&volume, &user, stop) {
            Err(_) if stop.load(Ordering::Relaxed) => return Err(Problem::Stopped),
            Ok(Some(a)) => accounts.push(a),
            _ => {}
        }
    }
    accounts.sort_by_key(|a| std::cmp::Reverse(a.folders.iter().map(|f| f.total.bytes).sum::<u64>()));
    if accounts.is_empty() {
        return Err(Problem::NoWindows);
    }
    let sleeping = asleep(&volume);
    Ok(Found { volume, accounts, sleeping })
}

/// O arquivo de hibernação começa com "hibr" enquanto há uma sessão guardada nele.
fn asleep(v: &Volume) -> bool {
    let start = || {
        let e = v.find(ROOT, "hiberfil.sys").ok()??;
        let s = v.content(&v.node(e.record).ok()?).ok()?;
        let mut b = [0; 4];
        (v.read(&s, 0, &mut b).ok()? == 4).then_some(b)
    };
    start().is_some_and(|b| b.eq_ignore_ascii_case(b"hibr"))
}

fn account(v: &Volume, user: &Entry, stop: &AtomicBool) -> Result<Option<Account>, Trouble> {
    let Some(hive) = v.find(user.record, "NTUSER.DAT")? else { return Ok(None) };
    // O registro diz onde as pastas estão de verdade: o OneDrive costuma mudar as três principais de lugar.
    let registry = v.small_file(hive.record, 256 * 1024 * 1024).unwrap_or_default();
    let places = Places::read(&registry);

    let mut folders: Vec<Folder> = Vec::new();
    let onedrive = match places.onedrive.as_deref().map(|p| locate(p, &user.name)) {
        Some(Place::Here(p)) => v.walk(ROOT, &p)?,
        Some(_) => None,
        None => v.find(user.record, "OneDrive")?,
    }
    .filter(Entry::is_dir);
    for kind in Kind::ALL {
        let Some((key, usual)) = kind.known() else { continue };
        let said = places.folders.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, p)| locate(p, &user.name));
        let (at, other_disk) = match said {
            Some(Place::Elsewhere(letter)) => (None, Some(letter)),
            Some(Place::Here(p)) => (v.walk(ROOT, &p)?, None),
            _ => (None, None),
        };
        let at = match (at, other_disk) {
            (None, None) => v.find(user.record, usual)?,
            (at, _) => at,
        };
        let record = at.filter(|e| e.is_dir() && !e.is_link()).map(|e| e.record);
        // Duas pastas no mesmo lugar: conta uma vez só.
        if other_disk.is_none() && (record.is_none() || folders.iter().any(|f| f.record == record)) {
            continue;
        }
        folders.push(Folder { kind, record, other_disk, total: Total::default() });
    }
    if let Some(o) = onedrive {
        folders.push(Folder { kind: Kind::OneDrive, record: Some(o.record), other_disk: None, total: Total::default() });
    }
    let all = folders.clone();
    for f in &mut folders {
        if let Some(r) = f.record {
            f.total = measure(v, r, &skipped(&all, r), stop)?;
        }
    }
    folders.retain(|f| f.other_disk.is_some() || f.total.files > 0 || f.total.away > 0);

    let wallpaper = v.walk(user.record, r"AppData\Roaming\Microsoft\Windows\Themes\TranscodedWallpaper")?.map(|e| e.record);
    let browsers = favorites::find(v, user.record);
    let name = user.name.clone();
    Ok(Some(Account { name, folders, browsers, wallpaper }))
}

/// Pastas dentro desta que já entram por conta própria, para nada ser copiado duas vezes.
fn skipped(all: &[Folder], own: u64) -> Vec<u64> {
    all.iter().filter_map(|f| f.record).filter(|r| *r != own).collect()
}

/// Arquivos que só servem ao Windows.
fn useless(e: &Entry) -> bool {
    let name = e.name.to_lowercase();
    e.is_link()
        || ["desktop.ini", "thumbs.db", "ehthumbs.db", "$recycle.bin", ".849c9593-d756-4e56-8d6e-42412f2a707b"].contains(&name.as_str())
        || name.ends_with(".lnk")
        // "~$" é a trava que o Office deixa enquanto um documento está aberto.
        || name.starts_with("~$")
        || (e.flags & (ntfs::HIDDEN | ntfs::SYSTEM) == ntfs::HIDDEN | ntfs::SYSTEM && !e.is_dir())
}

/// Cada pasta conta uma vez só: um disco com defeito pode ter uma dentro dela mesma.
fn measure(v: &Volume, dir: u64, skip: &[u64], stop: &AtomicBool) -> Result<Total, Trouble> {
    let mut total = Total::default();
    let mut next = vec![dir];
    let mut seen = HashSet::new();
    while let Some(d) = next.pop() {
        if !seen.insert(d) {
            continue;
        }
        if stop.load(Ordering::Relaxed) {
            return Err(Trouble::Disk);
        }
        // Uma pasta ilegível aparece no fim, na lista do que não deu para copiar.
        for e in v.list(d).unwrap_or_default() {
            if useless(&e) || skip.contains(&e.record) {
                continue;
            }
            if e.is_dir() {
                next.push(e.record);
            } else if e.is_away() {
                total.away += 1;
            } else if !e.is_dir() {
                total.files += 1;
                total.bytes += e.size;
            }
        }
    }
    Ok(total)
}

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
    let path = path.trim_end_matches('\0').replace('/', "\\");
    let home = format!(r"\Users\{user}");
    if let Some(rest) = path.get(..13).filter(|p| p.eq_ignore_ascii_case("%USERPROFILE%")).map(|_| &path[13..]) {
        return Place::Here(home + rest);
    }
    match path.as_bytes() {
        // O disco do sistema é sempre C: para o Windows que está nele.
        [b'C' | b'c', b':', b'\\', ..] => Place::Here(path[2..].to_string()),
        [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic() => Place::Elsewhere(letter.to_ascii_uppercase() as char),
        _ => Place::Unknown,
    }
}

/// O que a pessoa escolheu de uma conta.
#[derive(Clone)]
pub struct Choice {
    pub account: String,
    pub kinds: Vec<Kind>,
    pub wallpaper: bool,
    /// Navegadores de onde vêm os favoritos.
    pub browsers: Vec<&'static str>,
}

/// Onde cada pasta chega.
pub fn target(kind: Kind) -> PathBuf {
    use gtk::glib::{self, UserDirectory as U};
    let home = glib::home_dir();
    let special = |d: U, usual: &str| glib::user_special_dir(d).filter(|p| *p != home).unwrap_or_else(|| home.join(usual));
    match kind {
        Kind::Documents => special(U::Documents, "Documentos"),
        Kind::Pictures => special(U::Pictures, "Imagens"),
        Kind::Music => special(U::Music, "Músicas"),
        Kind::Videos => special(U::Videos, "Vídeos"),
        Kind::Desktop => special(U::Desktop, "Área de trabalho"),
        Kind::Downloads => special(U::Downloads, "Downloads"),
        Kind::OneDrive => special(U::Documents, "Documentos").join("OneDrive"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_registry() {
        let here = |s: &str| Place::Here(s.into());
        assert_eq!(locate(r"%USERPROFILE%\OneDrive\Documentos", "ana"), here(r"\Users\ana\OneDrive\Documentos"));
        assert_eq!(locate(r"%userprofile%\Desktop", "ana"), here(r"\Users\ana\Desktop"));
        assert_eq!(locate(r"C:\Users\ana\Music", "ana"), here(r"\Users\ana\Music"));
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
