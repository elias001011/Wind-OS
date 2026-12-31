//! O que dá para trazer de outro sistema que está no mesmo computador: um Windows ou outro Linux.
//!
//! Nada é montado nem escrito: cada disco chega aberto só para leitura e é lido aqui mesmo.

mod btrfs;
pub mod copy;
pub mod disk;
mod ext;
pub mod favorites;
pub mod linux;
mod lvm;
mod ntfs;
pub mod volume;
pub mod windows;

use copy::Why;
use favorites::Browser;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use volume::{Entry, Id, Trouble, Type, Volume};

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
    /// As pastas que a pessoa criou na pasta pessoal, em um Linux.
    Others,
}

impl Kind {
    /// A ordem é a que fica guardada quando uma cópia para no meio.
    pub const ALL: [Kind; 8] =
        [Kind::Documents, Kind::Pictures, Kind::Music, Kind::Videos, Kind::Desktop, Kind::Downloads, Kind::OneDrive, Kind::Others];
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
    id: Option<Id>,
    /// Por que não está aqui, em uma frase.
    pub elsewhere: Option<String>,
    /// O que há dentro dela que entra por conta própria, ou não entra.
    skip: Vec<Id>,
    /// Os nomes que há nela, quando o tipo não diz o bastante.
    pub names: Vec<String>,
    pub total: Total,
}

impl Folder {
    fn here(kind: Kind, id: Id) -> Folder {
        Folder { kind, id: Some(id), elsewhere: None, skip: Vec::new(), names: Vec::new(), total: Total::default() }
    }

    fn elsewhere(kind: Kind, why: String) -> Folder {
        Folder { kind, id: None, elsewhere: Some(why), skip: Vec::new(), names: Vec::new(), total: Total::default() }
    }
}

#[derive(Clone)]
pub struct Account {
    pub name: String,
    /// Nome do sistema dela, como "Windows" ou "Linux Mint".
    pub system: String,
    volume: Arc<dyn Volume>,
    pub folders: Vec<Folder>,
    pub browsers: Vec<Browser>,
    /// Imagem de fundo em uso.
    wallpaper: Option<Id>,
}

impl Account {
    /// Duas contas com o mesmo nome podem estar em sistemas diferentes.
    pub fn key(&self) -> String {
        format!("{}/{}", self.system, self.name)
    }

    pub fn has_wallpaper(&self) -> bool {
        self.wallpaper.is_some()
    }
}

/// O que há em um disco de origem.
#[derive(Clone)]
pub struct Found {
    /// Da que tem mais coisas para a que tem menos.
    pub accounts: Vec<Account>,
    /// O Windows foi desligado com a inicialização rápida, ou hibernou.
    pub sleeping: bool,
}

impl Found {
    fn new(mut accounts: Vec<Account>, sleeping: bool) -> Result<Found, Problem> {
        accounts.retain(|a| !a.folders.is_empty() || !a.browsers.is_empty());
        accounts.sort_by_key(|a| std::cmp::Reverse(a.folders.iter().map(|f| f.total.bytes).fold(0u64, u64::saturating_add)));
        if accounts.is_empty() { Err(Problem::Nobody) } else { Ok(Found { accounts, sleeping }) }
    }

    /// A conta de uma escolha, pelo `key()` dela.
    pub fn account(&self, key: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.key() == key)
    }

    /// O nome do sistema de onde tudo vem, ou nada se for mais de um.
    pub fn system(&self) -> Option<&str> {
        let first = &self.accounts.first()?.system;
        self.accounts.iter().all(|a| a.system == *first).then_some(first)
    }
}

#[cfg(debug_assertions)]
impl Found {
    /// Para fotografar as telas.
    pub fn example(linux: bool) -> Found {
        use favorites::{Mark, Marks};
        let folder = |kind, files, mb: u64, away| Folder {
            total: Total { files, bytes: mb * 1_000_000, away },
            ..Folder::here(kind, Id::Number(0, 1))
        };
        let marks = |name, n| {
            let page = Mark::Page { name: String::new(), url: String::new() };
            Browser { name, marks: Marks { bar: vec![page; n], other: vec![] } }
        };
        let account = |name: &str, system: &str, folders, browsers, wallpaper| Account {
            name: name.into(),
            system: system.into(),
            volume: Arc::new(ntfs::Ntfs::example()),
            folders,
            browsers,
            wallpaper,
        };
        let accounts = if linux {
            let mut others = folder(Kind::Others, 9_120, 6_300, 0);
            others.names = vec!["Projetos".into(), "Nextcloud".into(), "Fontes".into(), "Jogos".into()];
            vec![
                account(
                    "ana",
                    "Linux Mint",
                    vec![
                        folder(Kind::Documents, 3_204, 12_400, 0),
                        folder(Kind::Pictures, 8_950, 9_700, 0),
                        folder(Kind::Videos, 82, 2_900, 0),
                        folder(Kind::Downloads, 1_377, 38_600, 0),
                        others,
                    ],
                    vec![marks("Firefox", 187)],
                    None,
                ),
                account("bruno", "Linux Mint", vec![folder(Kind::Documents, 210, 830, 0)], vec![], None),
            ]
        } else {
            let folders = vec![
                folder(Kind::Documents, 3_204, 12_400, 37),
                folder(Kind::Pictures, 18_950, 21_700, 0),
                folder(Kind::Music, 640, 5_100, 0),
                folder(Kind::Videos, 82, 2_900, 0),
                folder(Kind::Desktop, 46, 210, 0),
                folder(Kind::Downloads, 1_377, 38_600, 0),
            ];
            vec![account("Ana", "Windows", folders, vec![marks("Chrome", 214), marks("Edge", 31)], Some(Id::Number(0, 1)))]
        };
        Found { accounts, sleeping: false }
    }
}

#[derive(Debug, PartialEq)]
pub enum Problem {
    /// Tem arquivos, mas nenhuma conta de um sistema.
    Nobody,
    /// As pastas pessoais estão embaralhadas com a senha de cada conta.
    Protected,
    /// Um formato de disco que não é lido aqui.
    Format,
    /// A pessoa desistiu.
    Stopped,
    Broken,
}

impl From<Trouble> for Problem {
    fn from(t: Trouble) -> Self {
        match t {
            Trouble::Unsupported => Problem::Format,
            Trouble::Encrypted => Problem::Protected,
            _ => Problem::Broken,
        }
    }
}

/// Soma o tamanho das pastas de uma conta e tira as vazias e as repetidas.
fn measured(v: &dyn Volume, all: Vec<Folder>, stop: &AtomicBool) -> Result<Vec<Folder>, Trouble> {
    let mut out: Vec<Folder> = Vec::new();
    for f in all {
        // Duas pastas no mesmo lugar: conta uma vez só.
        if f.id.is_none() || out.iter().all(|o| o.id != f.id) {
            out.push(f);
        }
    }
    let ids: Vec<Id> = out.iter().filter_map(|f| f.id.clone()).collect();
    for f in &mut out {
        let Some(id) = f.id.clone() else { continue };
        // Uma pasta dentro desta que já entra por conta própria não é copiada duas vezes.
        f.skip.extend(ids.iter().filter(|i| **i != id).cloned());
        f.total = measure(v, &id, &f.skip, stop)?;
    }
    out.retain(|f| f.elsewhere.is_some() || f.total.files > 0 || f.total.away > 0);
    Ok(out)
}

/// O que fazer com cada coisa que há em uma pasta.
#[derive(Debug, PartialEq)]
enum Fate {
    Bring,
    /// Só serve ao sistema de lá.
    Ignore,
    /// Não vem, e a pessoa precisa saber.
    Tell(Why),
}

fn fate(v: &dyn Volume, e: &Entry) -> Fate {
    let name = e.name.to_lowercase();
    // O que o Windows e os programas deixam nas pastas, em qualquer disco. "~$" e ".~lock." são travas de documento aberto.
    let litter =
        ["desktop.ini", "thumbs.db", "ehthumbs.db", "$recycle.bin", ".849c9593-d756-4e56-8d6e-42412f2a707b", ".directory", "lost+found"];
    if litter.contains(&&name[..]) || name.starts_with("~$") || name.starts_with(".~lock.") || name.starts_with(".trash-") {
        return Fate::Ignore;
    }
    if v.windows() {
        let shortcut = e.ty == Type::Link || name.ends_with(".lnk") || (e.system && !e.is_dir());
        return if shortcut { Fate::Ignore } else { Fate::Bring };
    }
    match e.ty {
        // Atalhos de programas de lá, que aqui podem nem existir.
        Type::File if name.ends_with(".desktop") => Fate::Ignore,
        Type::Dir if [".ssh", ".gnupg", ".password-store", ".pki", "keyrings"].contains(&&name[..]) => Fate::Tell(Why::Secret),
        Type::Link => Fate::Tell(Why::Link),
        Type::Other => Fate::Ignore,
        _ => Fate::Bring,
    }
}

/// Cada pasta conta uma vez só: um disco com defeito pode ter uma dentro dela mesma.
fn measure(v: &dyn Volume, dir: &Id, skip: &[Id], stop: &AtomicBool) -> Result<Total, Trouble> {
    let mut total = Total::default();
    let mut next = vec![dir.clone()];
    let mut seen = HashSet::new();
    while let Some(d) = next.pop() {
        if !seen.insert(d.clone()) {
            continue;
        }
        if stop.load(Ordering::Relaxed) {
            return Err(Trouble::Disk);
        }
        // Uma pasta ilegível aparece no fim, na lista do que não deu para copiar.
        for e in v.list(&d).unwrap_or_default() {
            if fate(v, &e) != Fate::Bring || skip.contains(&e.id) {
                continue;
            }
            if e.is_dir() {
                // Um caminho sem fim é defeito do disco.
                let deep = matches!(&e.id, Id::Path(p) if p.len() > 8192);
                if !deep {
                    next.push(e.id);
                }
            } else if e.away {
                total.away += 1;
            } else {
                total.files += 1;
                total.bytes = total.bytes.saturating_add(e.size);
            }
        }
    }
    Ok(total)
}

/// O que a pessoa escolheu de uma conta.
#[derive(Clone)]
pub struct Choice {
    /// `Account::key` dela.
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
        Kind::Others => home,
        Kind::OneDrive => special(U::Documents, "Documentos").join("OneDrive"),
    }
}
