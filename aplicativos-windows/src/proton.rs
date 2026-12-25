//! As versões do Proton: quais existem, quais estão no computador e qual cada programa usa.

use crate::i18n::tr;
use crate::library::{self, Settings};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Family {
    #[default]
    #[serde(rename = "cachyos")]
    Cachy,
    #[serde(rename = "ge")]
    Ge,
}

impl Family {
    pub const ALL: [Family; 2] = [Family::Cachy, Family::Ge];

    pub fn key(self) -> &'static str {
        match self {
            Family::Cachy => "cachyos",
            Family::Ge => "ge",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Family::Cachy => tr("Proton do CachyOS"),
            Family::Ge => "Proton GE",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Family::Cachy => "CachyOS",
            Family::Ge => "GE",
        }
    }
}

/// Uma versão instalada.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub family: Family,
    pub version: String,
    pub path: PathBuf,
}

pub fn folder() -> PathBuf {
    library::root().join("proton")
}

/// Números de um nome de versão, para comparar: "11.0-20261204" depois de "11.0-20261015".
pub fn order(version: &str) -> Vec<u64> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

/// As versões que estão no computador, da mais nova para a mais antiga.
pub fn installed(family: Family) -> Vec<Installed> {
    let start = format!("{}-", family.key());
    let mut out: Vec<Installed> = std::fs::read_dir(folder())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|d| {
            let version = d.file_name().to_str()?.strip_prefix(&start)?.to_string();
            let path = d.path();
            path.join("toolmanifest.vdf").exists().then_some(Installed { family, version, path })
        })
        .collect();
    out.sort_by_key(|i| std::cmp::Reverse(order(&i.version)));
    out
}

/// A versão que vale para um Proton: a presa, se ainda existir, ou a mais nova.
pub fn current(family: Family, settings: &Settings) -> Option<Installed> {
    let all = installed(family);
    let pinned = settings.pinned.get(&family).and_then(|v| all.iter().find(|i| i.version == *v));
    pinned.or(all.first()).cloned()
}

/// O que a última procura achou no GitHub. Quem procura é a pessoa ou o atualizador da Wind, nunca este aplicativo sozinho.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Release {
    pub version: String,
    pub bytes: u64,
}

pub type News = std::collections::BTreeMap<Family, Release>;

pub fn news() -> News {
    std::fs::read(library::root().join("novidades.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

/// As versões novas dos Protons que estão instalados e não estão presos.
pub fn updates(settings: &Settings) -> Vec<(Family, Release)> {
    let mut out: Vec<(Family, Release)> = news().into_iter().collect();
    out.retain(|(f, r)| {
        !settings.pinned.contains_key(f) && installed(*f).first().is_some_and(|i| order(&i.version) < order(&r.version))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versoes() {
        assert!(order("11.0-20261204") > order("11.0-20261015"));
        assert!(order("11-19") > order("11-9"));
        assert!(order("11-1") > order("10-34"));
    }
}
