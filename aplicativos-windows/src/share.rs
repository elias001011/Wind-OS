//! Um Proton só para todos: este aplicativo, a Steam, o Heroic e o Lutris usam a mesma cópia.
//!
//! A Steam procura Protons em `compatibilitytools.d`, dentro da pasta dela, e os outros também olham ali. As bibliotecas
//! da Valve ficam em `~/.local/share/umu`, a pasta que o umu divide entre todos que o usam. Cada programa continua com os
//! arquivos dele separados: o que se divide é só o Proton.

use crate::library::Settings;
use crate::proton::{self, Installed};
use gtk::glib;
use serde_json::{Value, json};
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const TOOLS: &str = "compatibilitytools.d";
const HEROIC: &str = "com.heroicgameslauncher.hgl";
/// O nome que aparece no Heroic. É um atalho para a versão escolhida aqui: quando ela muda, os jogos de lá acompanham.
const LINK: &str = "Wind-OS-Proton";

fn home() -> PathBuf {
    glib::home_dir()
}

fn data_steam() -> PathBuf {
    glib::user_data_dir().join("Steam")
}

/// A pasta da Steam de verdade, se já houver uma: a do Debian fica em outro lugar.
fn steam() -> Option<PathBuf> {
    ["root", "steam"].iter().find_map(|n| fs::canonicalize(home().join(".steam").join(n)).ok()).filter(|p| p.is_dir())
}

/// Onde os Protons ficam.
pub fn folder() -> PathBuf {
    steam().unwrap_or_else(data_steam).join(TOOLS)
}

/// Onde mais pode haver um Proton que alguém já baixou: serve do mesmo jeito.
pub fn places() -> Vec<PathBuf> {
    let mut all = vec![folder(), data_steam().join(TOOLS)];
    all.extend(heroics().into_iter().map(|h| h.join("tools/proton")));
    all
}

/// A pasta das bibliotecas da Valve.
pub fn umu() -> PathBuf {
    glib::user_data_dir().join("umu")
}

/// Deixa a pasta pronta onde todos a encontram, sem mexer no que já existir.
pub fn ready() -> io::Result<()> {
    let own = home().join(".steam");
    if steam().is_none() {
        // Sem a Steam ainda: os atalhos que ela própria cria, para ela se instalar aqui quando vier.
        fs::create_dir_all(data_steam())?;
        fs::create_dir_all(&own)?;
        for name in ["steam", "root"] {
            let at = own.join(name);
            if at.is_symlink() && !at.exists() {
                fs::remove_file(&at)?;
            }
            if !at.exists() {
                symlink(data_steam(), at)?;
            }
        }
    }
    fs::create_dir_all(folder())?;
    // O Lutris e o umu só olham em ~/.local/share/Steam.
    let other = data_steam().join(TOOLS);
    if !other.exists() && !other.is_symlink() {
        fs::create_dir_all(data_steam())?;
        symlink(folder(), other)?;
    }
    Ok(())
}

/// As pastas de configuração do Heroic: a do Flathub e a do pacote comum.
fn heroics() -> Vec<PathBuf> {
    let flat = home().join(".var/app").join(HEROIC).join("config/heroic");
    let common = glib::user_config_dir().join("heroic");
    [flat, common].into_iter().filter(|p| p.is_dir()).collect()
}

/// Faz o Heroic usar o Proton daqui em vez de baixar outro. Quem já escolheu um lá continua com a escolha.
///
/// O do Flathub fica preparado mesmo antes de ser instalado: é ao abrir pela primeira vez que ele baixa um só para ele,
/// e a pessoa pode instalá-lo por qualquer loja.
pub fn heroic(proton: &Installed) -> io::Result<()> {
    let mut all = heroics();
    let flat = home().join(".var/app").join(HEROIC).join("config/heroic");
    if !all.contains(&flat) {
        all.push(flat);
    }
    all.iter().try_for_each(|dir| point(dir, proton))
}

fn link(dir: &Path, proton: &Installed) -> io::Result<PathBuf> {
    let tools = dir.join("tools/proton");
    fs::create_dir_all(&tools)?;
    let at = tools.join(LINK);
    if at.exists() && !at.is_symlink() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    // O caminho pela pasta .steam é o que a caixa do Heroic enxerga.
    let seen = home().join(".steam/steam").join(TOOLS).join(proton.path.file_name().unwrap_or_default());
    let to = if fs::canonicalize(&seen).ok() == fs::canonicalize(&proton.path).ok() { seen } else { proton.path.clone() };
    let new = tools.join(format!(".{LINK}"));
    let _ = fs::remove_file(&new);
    symlink(to, &new)?;
    fs::rename(new, &at)?;
    Ok(at)
}

fn point(dir: &Path, proton: &Installed) -> io::Result<()> {
    let at = link(dir, proton)?;
    let file = dir.join("config.json");
    let mut config: Value = match fs::read(&file) {
        Ok(d) => serde_json::from_slice(&d)?,
        // Os três caminhos são os de sempre dele: ele espera encontrá-los quando o arquivo existe.
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let prefixes = home().join("Games/Heroic/Prefixes");
            json!({ "version": "v0", "defaultSettings": {
                "defaultWinePrefix": prefixes, "defaultWinePrefixDir": prefixes, "winePrefix": prefixes.join("shared"),
            }})
        }
        Err(e) => return Err(e),
    };
    let Some(settings) = config.get_mut("defaultSettings").and_then(Value::as_object_mut) else { return Ok(()) };
    let chosen = settings.get("wineVersion").and_then(|w| w.get("bin")).and_then(Value::as_str).unwrap_or_default();
    if !chosen.is_empty() && Path::new(chosen).exists() {
        return Ok(());
    }
    settings.insert("wineVersion".into(), json!({ "bin": at.join("proton"), "name": LINK, "type": "proton" }));
    let new = file.with_extension("novo");
    fs::write(&new, serde_json::to_vec_pretty(&config)?)?;
    fs::rename(new, file)
}

/// Quem mais usa esta versão, para não a apagar por baixo dele.
pub fn users(proton: &Installed) -> Vec<&'static str> {
    let Some(name) = proton.path.file_name().and_then(|n| n.to_str()) else { return Vec::new() };
    let says = |f: &Path| fs::read_to_string(f).is_ok_and(|t| t.contains(name));
    let inside = |d: &Path| fs::read_dir(d).into_iter().flatten().flatten().any(|f| f.path().is_file() && says(&f.path()));
    let mut out = Vec::new();
    if heroics().iter().any(|h| {
        let link = fs::read_link(h.join("tools/proton").join(LINK));
        link.is_ok_and(|l| l.file_name() == proton.path.file_name()) || says(&h.join("config.json")) || inside(&h.join("GamesConfig"))
    }) {
        out.push("Heroic");
    }
    if steam().is_some_and(|s| says(&s.join("config/config.vdf"))) {
        out.push("Steam");
    }
    let lutris = [glib::user_data_dir().join("lutris"), home().join(".var/app/net.lutris.Lutris/data/lutris")];
    if lutris.iter().any(|l| says(&l.join("runners/wine.yml")) || inside(&l.join("games"))) {
        out.push("Lutris");
    }
    out
}

/// O comando que as boas-vindas e o instalador chamam depois de instalar uma loja de jogos.
pub fn prepare(names: &[&str]) -> Result<(), String> {
    ready().map_err(|e| e.to_string())?;
    let settings = Settings::load();
    let proton = proton::current(settings.proton, &settings);
    if names.contains(&"heroic")
        && let Some(p) = &proton
    {
        heroic(p).map_err(|e| e.to_string())?;
    }
    Ok(())
}
