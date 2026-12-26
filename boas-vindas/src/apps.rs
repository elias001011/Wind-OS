//! Os aplicativos de jogos do catálogo do sistema, com a origem de cada um.
//! Quem instala é o `windos-aplicativos`; aqui só se escolhe.

use serde_json::Value;
use std::process::Command;
use wind_ui::i18n::portuguese;

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// "debian", "flathub" ou "site".
    pub id: String,
    pub bytes: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub about: String,
    /// A primeira é a que o sistema prefere.
    pub sources: Vec<Source>,
    pub installed: bool,
}

/// Os que cabem nas boas-vindas. Os outros continuam na loja e no instalador.
const SHOWN: [&str; 6] = ["steam", "heroic", "lutris", "mangohud", "discord", "linuxtoys"];

/// O catálogo, com o que cada repositório oferece. Não precisa de internet.
fn catalogue() -> Value {
    let out = Command::new("windos-aplicativos").args(["listar", "--json"]).stderr(std::process::Stdio::null()).output();
    out.ok().filter(|o| o.status.success()).and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or(Value::Null)
}

/// Dá para instalar isto pelo catálogo?
pub fn has(id: &str) -> bool {
    catalogue()[id]["origens"].as_array().is_some_and(|all| all.iter().any(|o| o["disponivel"] == true))
}

pub fn offered() -> Vec<App> {
    let mut all = read(&catalogue());
    for a in &mut all {
        a.installed = installed(a);
    }
    all
}

pub fn read(list: &Value) -> Vec<App> {
    let word = |v: &Value| v.as_str().or(v[if portuguese() { "pt" } else { "en" }].as_str()).unwrap_or_default().to_string();
    let one = |id: &&str| {
        let a = &list[*id];
        let sources: Vec<Source> = a["origens"]
            .as_array()?
            .iter()
            .filter(|o| o["disponivel"] == true)
            .filter_map(|o| Some(Source { id: o["tipo"].as_str()?.into(), bytes: o["baixa"].as_u64() }))
            .collect();
        (!sources.is_empty()).then(|| App {
            id: id.to_string(),
            name: word(&a["nome"]),
            about: word(&a["funcao"]),
            sources,
            installed: false,
        })
    };
    SHOWN.iter().filter_map(one).collect()
}

/// Já está no computador, de qualquer origem?
fn installed(a: &App) -> bool {
    let quiet = |c: &mut Command| c.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let package = match a.id.as_str() {
        "steam" => "steam-installer",
        id => id,
    };
    if quiet(Command::new("dpkg-query").args(["-W", "-f=${db:Status-Status}", package])) == "installed" {
        return true;
    }
    let flatpak = match a.id.as_str() {
        "steam" => "com.valvesoftware.Steam",
        "heroic" => "com.heroicgameslauncher.hgl",
        "lutris" => "net.lutris.Lutris",
        "discord" => "com.discordapp.Discord",
        _ => return false,
    };
    std::path::Path::new("/var/lib/flatpak/app").join(flatpak).exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_catalogue() {
        let list = json!({
            "steam": {"nome": "Steam", "funcao": {"pt": "Loja", "en": "Store"}, "origens": [
                {"tipo": "debian", "disponivel": true, "baixa": 10}, {"tipo": "flathub", "disponivel": false}]},
            "heroic": {"nome": "Heroic", "funcao": {"pt": "x", "en": "y"}, "origens": [{"tipo": "flathub", "disponivel": false}]},
        });
        let all = read(&list);
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].about.as_str(), all[0].sources.len(), all[0].sources[0].bytes), ("Loja", 1, Some(10)));
        assert!(read(&Value::Null).is_empty());
    }
}
