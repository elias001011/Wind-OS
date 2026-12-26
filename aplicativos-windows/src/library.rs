//! Os programas de Windows guardados e as preferências deste aplicativo.
//!
//! Cada programa tem uma pasta só dele em ~/.local/share/windos-windows/programas/<código>/:
//! `programa.json`, os ícones e `prefixo/`, que faz as vezes do disco C: e não é dividido com nenhum outro.

use crate::proton::Family;
use gtk::glib;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Um jeito de abrir o programa: um pacote de escritório tem vários.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Entry {
    pub name: String,
    /// `C:\...` quando está no prefixo, ou o caminho de um arquivo do computador.
    pub target: String,
    pub args: String,
    pub dir: String,
    /// Nome do arquivo do ícone, dentro da pasta do programa.
    pub icon: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Program {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub maker: String,
    pub version: String,
    pub entries: Vec<Entry>,
    /// Enxerga a pasta pessoal inteira.
    pub files: bool,
    /// Vazio segue a escolha de todos.
    pub proton: Option<Family>,
    /// Pastas do computador que ele usa além da dele, como a de um jogo que não se instala.
    pub folders: Vec<PathBuf>,
    /// Nome que o instalador dava ao programa, para o próximo instalador dele atualizar este em vez de criar outro.
    pub origin: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub proton: Family,
    /// Versão presa de cada Proton. Sem ela vale a mais nova que estiver instalada.
    pub pinned: std::collections::BTreeMap<Family, String>,
    pub gamemode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { proton: Family::Cachy, pinned: Default::default(), gamemode: true }
    }
}

pub fn root() -> PathBuf {
    glib::user_data_dir().join("windos-windows")
}

fn load<T: Default + serde::de::DeserializeOwned>(path: &Path) -> T {
    fs::read(path).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

/// Grava ao lado e troca de uma vez: uma queda de luz não deixa o arquivo pela metade.
fn store<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
    let new = path.with_extension("novo");
    let file = fs::File::create(&new)?;
    serde_json::to_writer_pretty(&file, value)?;
    file.sync_all()?;
    fs::rename(new, path)
}

impl Settings {
    pub fn load() -> Self {
        load(&root().join("preferencias.json"))
    }

    pub fn change(f: impl FnOnce(&mut Settings)) {
        let mut s = Settings::load();
        f(&mut s);
        if let Err(e) = store(&root().join("preferencias.json"), &s) {
            eprintln!("windos-windows: não consegui gravar as preferências: {e}");
        }
        crate::proton::settled(&s);
    }
}

impl Program {
    pub fn folder(&self) -> PathBuf {
        root().join("programas").join(&self.id)
    }

    pub fn prefix(&self) -> PathBuf {
        self.folder().join("prefixo")
    }

    pub fn load(id: &str) -> Option<Self> {
        // O código vem de um atalho ou da linha de comando, e vira parte de um caminho.
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return None;
        }
        let file = root().join("programas").join(id).join("programa.json");
        let p: Program = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        Some(Program { id: id.into(), ..p })
    }

    pub fn save(&self) -> io::Result<()> {
        store(&self.folder().join("programa.json"), self)
    }

    pub fn change(&self, f: impl FnOnce(&mut Program)) {
        let Some(mut p) = Program::load(&self.id) else { return };
        f(&mut p);
        if let Err(e) = p.save() {
            eprintln!("windos-windows: não consegui gravar {}: {e}", self.id);
        }
    }

    pub fn icon(&self) -> Option<PathBuf> {
        let e = self.entries.iter().find(|e| !e.icon.is_empty())?;
        Some(self.folder().join(&e.icon)).filter(|p| p.exists())
    }
}

/// Todos os programas, em ordem de nome.
pub fn all() -> Vec<Program> {
    let dirs = fs::read_dir(root().join("programas")).into_iter().flatten().flatten();
    let mut out: Vec<Program> = dirs.filter_map(|d| Program::load(d.file_name().to_str()?)).filter(|p| !p.entries.is_empty()).collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// Apaga o que sobrou de uma instalação que parou no meio, como quando o computador desliga. Espera uma semana.
pub fn tidy() {
    for d in fs::read_dir(root().join("programas")).into_iter().flatten().flatten() {
        let folder = d.path();
        let old = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 7 * 24 * 3600);
        // O registro do Windows muda sempre que alguma coisa roda ali.
        if !folder.join("programa.json").exists() && old(&folder) && {
            let registry = folder.join("prefixo/system.reg");
            !registry.exists() || old(&registry)
        } {
            let _ = fs::remove_dir_all(&folder);
        }
    }
}

/// Um código novo a partir do nome: "Notepad++" vira "notepad", ou "notepad-2" se já houver.
pub fn new_id(name: &str) -> String {
    let mut base = String::new();
    for c in name.to_lowercase().chars() {
        match c {
            c if c.is_ascii_alphanumeric() => base.push(c),
            _ if !base.is_empty() && !base.ends_with('-') => base.push('-'),
            _ => {}
        }
    }
    let base = base.trim_matches('-').chars().take(40).collect::<String>();
    let base = if base.is_empty() { "programa".to_string() } else { base };
    let taken = |id: &str| root().join("programas").join(id).exists();
    let mut id = base.clone();
    let mut n = 2;
    while taken(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}
