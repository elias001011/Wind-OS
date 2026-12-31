//! As versões do Proton: quais existem, quais estão no computador e qual cada programa usa.

use wind_ui::tf;
use wind_ui::i18n::tr;
use crate::library::{self, Settings};
use crate::share;
use crate::ui;
use serde::{Deserialize, Serialize};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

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

/// Números de um nome de versão, para comparar: "11.0-20261204" depois de "11.0-20261015".
pub fn order(version: &str) -> Vec<u64> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

/// As versões que estão no computador, da mais nova para a mais antiga, também as que outro programa baixou.
pub fn installed(family: Family) -> Vec<Installed> {
    let mut out: Vec<Installed> = Vec::new();
    for d in share::places().iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten() {
        // O nome da pasta varia com quem baixou; este arquivo é do próprio Proton: "1797453517 cachyos-11.0-20261204-slr".
        let Ok(text) = std::fs::read_to_string(d.path().join("version")) else { continue };
        let Some(version) = text.split_whitespace().nth(1).and_then(|tag| family.version(tag)) else { continue };
        let Ok(path) = std::fs::canonicalize(d.path()) else { continue };
        if path.join("toolmanifest.vdf").exists() && path.join("proton").exists() && !out.iter().any(|i| i.version == version) {
            out.push(Installed { family, version, path });
        }
    }
    out.sort_by_key(|i| std::cmp::Reverse(order(&i.version)));
    out
}

/// A versão que vale para um Proton: a presa, se ainda existir, ou a mais nova.
pub fn current(family: Family, settings: &Settings) -> Option<Installed> {
    let all = installed(family);
    let pinned = settings.pinned.get(&family).and_then(|v| all.iter().find(|i| i.version == *v));
    pinned.or(all.first()).cloned()
}

/// Uma versão que existe no GitHub.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Release {
    pub version: String,
    pub bytes: u64,
    pub url: String,
    pub sha256: String,
}

/// O que a última procura achou. Quem procura é a pessoa ou o atualizador da Wind, nunca este aplicativo sozinho.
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

// Baixar e instalar. Usa o curl e o tar do sistema: sabem de proxy, de retomar e de recusar caminhos para fora.

impl Family {
    fn repository(self) -> &'static str {
        match self {
            Family::Cachy => "CachyOS/proton-cachyos",
            Family::Ge => "GloriousEggroll/proton-ge-custom",
        }
    }

    /// A versão de uma etiqueta do GitHub: "cachyos-11.0-20261204-slr" e "GE-Proton11-19". Outras não servem.
    fn version(self, tag: &str) -> Option<String> {
        let v = match self {
            Family::Cachy => tag.strip_prefix("cachyos-")?.strip_suffix("-slr")?,
            Family::Ge => tag.strip_prefix("GE-Proton")?,
        };
        let good = !v.is_empty() && v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
        good.then(|| v.to_string())
    }
}

/// O Proton do CachyOS tem uma compilação para processadores com AVX2, de 2013 em diante.
fn modern() -> bool {
    #[cfg(target_arch = "x86_64")]
    return std::is_x86_feature_detected!("avx2")
        && std::is_x86_feature_detected!("bmi1")
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("fma")
        && std::is_x86_feature_detected!("f16c")
        && std::is_x86_feature_detected!("lzcnt")
        && std::is_x86_feature_detected!("movbe");
    #[cfg(not(target_arch = "x86_64"))]
    false
}

pub type Failure = String;

/// Endereços trocados só nos testes.
fn place(key: &str, normal: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| normal.into())
}

fn curl(url: &str) -> Command {
    let mut c = Command::new("curl");
    // "http" só nos testes, para um servidor deste computador.
    let only = if url.starts_with("http://127.0.0.1") { "=http" } else { "=https" };
    c.args(["--fail", "--silent", "--show-error", "--location", "--proto", only, "--proto-redir", only, "--connect-timeout", "15"]);
    // Rede que parou: menos de 1 KB/s por 30 segundos.
    c.args(["--speed-limit", "1024", "--speed-time", "30", "--retry", "3", "--retry-delay", "2"]);
    c.arg("--url").arg(url).stdin(Stdio::null());
    c
}

fn text(url: &str) -> Result<Vec<u8>, Failure> {
    let out = curl(url).args(["--max-filesize", "20000000"]).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(out.stdout) } else { Err(explain(out.status.code())) }
}

/// O motivo de o curl ter parado, em palavras simples.
fn explain(code: Option<i32>) -> Failure {
    match code {
        Some(5 | 6 | 7) => tr("Sem internet. Confira a conexão e tente de novo."),
        Some(18 | 28 | 35 | 52 | 55 | 56 | 92) => tr("A internet caiu no meio. Tente de novo: o que já baixou fica guardado."),
        Some(22) => tr("O site respondeu com um erro. Tente de novo mais tarde."),
        Some(23) => tr("Não há espaço livre no disco."),
        _ => tr("Não consegui baixar. Tente de novo mais tarde."),
    }
    .into()
}

/// As versões de um Proton, da mais nova para a mais antiga.
pub fn releases(family: Family, most: u8) -> Result<Vec<Release>, Failure> {
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        size: u64,
        browser_download_url: String,
        digest: Option<String>,
    }
    #[derive(Deserialize)]
    struct Found {
        tag_name: String,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
        assets: Vec<Asset>,
    }
    let base = place("WINDOS_GITHUB", "https://api.github.com");
    let data = text(&format!("{base}/repos/{}/releases?per_page={most}", family.repository()))?;
    let all: Vec<Found> = serde_json::from_slice(&data).map_err(|_| explain(None))?;
    let ends: &[&str] = match family {
        Family::Cachy if modern() => &["-x86_64_v3.tar.xz", "-x86_64.tar.xz"],
        Family::Cachy => &["-x86_64.tar.xz"],
        Family::Ge => &["-x86_64.tar.gz", ".tar.gz"],
    };
    let mut out: Vec<Release> = all
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let version = family.version(&r.tag_name)?;
            let a = ends.iter().find_map(|e| r.assets.iter().find(|a| a.name.ends_with(e) && !a.name.contains("arm64")))?;
            // Sem a soma não há como conferir, então a versão não serve.
            let sha256 = a.digest.as_deref()?.strip_prefix("sha256:")?.to_string();
            Some(Release { version, bytes: a.size, url: a.browser_download_url.clone(), sha256 })
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(order(&r.version)));
    Ok(out)
}

/// Procura a versão mais nova de cada Proton pedido e guarda o resultado.
pub fn look(families: &[Family]) -> Result<News, Failure> {
    let mut all = news();
    for f in families {
        if let Some(r) = releases(*f, 10)?.into_iter().next() {
            all.insert(*f, r);
        }
    }
    let _ = std::fs::create_dir_all(library::root());
    if let Ok(d) = serde_json::to_vec_pretty(&all) {
        let _ = std::fs::write(library::root().join("novidades.json"), d);
    }
    Ok(all)
}

/// Como vai a instalação: de 0 a 1, e o que está acontecendo.
pub type Progress<'a> = &'a (dyn Fn(f64, &str) + Sync);

/// Baixa continuando de onde parou, avisa o andamento e confere a soma.
fn fetch(url: &str, bytes: u64, sha256: &str, to: &Path, tell: &dyn Fn(u64)) -> Result<(), Failure> {
    let mut part = to.as_os_str().to_os_string();
    part.push(".parte");
    let part = PathBuf::from(part);
    let size = || std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if bytes > 0 && size() > bytes {
        let _ = std::fs::remove_file(&part);
    }
    if bytes == 0 || size() < bytes {
        let mut child = curl(url).args(["--continue-at", "-", "--output"]).arg(&part).spawn().map_err(|e| e.to_string())?;
        let end = loop {
            match child.try_wait().map_err(|e| e.to_string())? {
                Some(s) => break s,
                None => std::thread::sleep(Duration::from_millis(200)),
            }
            tell(size());
        };
        if !end.success() {
            return Err(explain(end.code()));
        }
    }
    tell(size());
    let out = Command::new("sha256sum").arg(&part).output().map_err(|e| e.to_string())?;
    if String::from_utf8_lossy(&out.stdout).split(' ').next().map(|s| s.trim_start_matches('\\')) != Some(sha256) {
        let _ = std::fs::remove_file(&part);
        return Err(tr("O arquivo chegou com defeito e foi apagado. Tente de novo.").into());
    }
    std::fs::rename(part, to).map_err(|e| e.to_string())
}

/// Abre um pacote que traz uma pasta só, e a põe no lugar de uma vez.
fn unpack(file: &Path, to: &Path, finish: impl Fn(&Path) -> std::io::Result<()>) -> Result<(), Failure> {
    let failed = |e: std::io::Error| e.to_string();
    let parent = to.parent().ok_or("pasta")?;
    let new = parent.join(format!(".novo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(failed)?;
    let done = Command::new("tar")
        .args(["--extract", "--no-same-owner", "--no-same-permissions", "--file"])
        .arg(file)
        .arg("--directory")
        .arg(&new)
        .stdin(Stdio::null())
        .status()
        .map_err(failed)?;
    let inner: Vec<PathBuf> = std::fs::read_dir(&new).map_err(failed)?.flatten().map(|d| d.path()).collect();
    let result = if !done.success() {
        Err(tr("Não consegui abrir o que baixei. Confira se há espaço livre no disco.").into())
    } else if let [only] = &inner[..] && std::fs::symlink_metadata(only).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) {
        finish(only).and_then(|_| if to.exists() { std::fs::remove_dir_all(to) } else { Ok(()) }).and_then(|_| std::fs::rename(only, to)).map_err(failed)
    } else {
        Err(tr("O pacote não é o que eu esperava.").into())
    };
    let _ = std::fs::remove_dir_all(&new);
    result
}

/// O conjunto de bibliotecas da Valve que um Proton pede, pelo número escrito nele.
fn runtime_of(proton: &Path) -> Option<(&'static str, &'static str)> {
    let t = std::fs::read_to_string(proton.join("toolmanifest.vdf")).ok()?;
    let id = t.split_once("\"require_tool_appid\"")?.1.split('"').nth(1)?;
    match id {
        "4183110" => Some(("steamrt4", "4")),
        "1628350" => Some(("steamrt3", "sniper")),
        _ => None,
    }
}

struct Runtime {
    name: &'static str,
    version: String,
    url: String,
    sha256: String,
}

fn runtime(name: &'static str, short: &str) -> Result<Runtime, Failure> {
    let base = format!("{}/{name}/images", place("WINDOS_VALVE", "https://repo.steampowered.com"));
    let clean = |d: Vec<u8>| String::from_utf8_lossy(&d).trim().to_string();
    let version = clean(text(&format!("{base}/latest-public-beta.txt"))?);
    if !version.starts_with(|c: char| c.is_ascii_digit()) || !version.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(explain(None));
    }
    let file = format!("SteamLinuxRuntime_{short}.tar.xz");
    let sums = clean(text(&format!("{base}/{version}/SHA256SUMS"))?);
    let sha256 = sums.lines().find_map(|l| l.split_once([' ', '\t']).filter(|(_, f)| f.trim_start_matches([' ', '*']) == file)).ok_or(explain(None))?.0;
    Ok(Runtime { name, url: format!("{base}/{version}/{file}"), sha256: sha256.into(), version })
}

/// A versão instalada das bibliotecas da Valve.
fn runtime_installed(name: &str) -> Option<String> {
    let t = std::fs::read_to_string(share::umu().join(name).join("VERSIONS.txt")).ok()?;
    let line = t.lines().find(|l| !l.starts_with('#') && l.split('\t').next().is_some_and(|n| name.contains(n) || ["steamrt4", "sniper"].contains(&n)))?;
    Some(line.split('\t').nth(1)?.trim().into())
}

/// O programinha que o umu põe entre as bibliotecas da Valve e o Proton. Vai pronto porque a pasta é só leitura para ele.
const SHIM: &str = "#!/bin/sh\nexec \"$@\"\n";

/// Baixa e instala um Proton e o que ele pede. Retoma o que tiver ficado pela metade.
pub fn install(family: Family, release: &Release, tell: Progress) -> Result<(), Failure> {
    if !release.version.starts_with(|c: char| c.is_ascii_digit()) || !release.version.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
        || release.sha256.len() != 64 || !release.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(tr("O pacote não é o que eu esperava.").into());
    }
    let failed = |e: std::io::Error| e.to_string();
    let store = library::root().join("baixados");
    let umu = share::umu();
    std::fs::create_dir_all(&store).map_err(failed)?;
    share::ready().map_err(failed)?;
    std::fs::create_dir_all(umu.join("var")).map_err(failed)?;
    // Um de cada vez: o atualizador e a janela não baixam o mesmo arquivo juntos.
    let lock = std::fs::File::create(store.join("trava")).map_err(failed)?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(tr("O Proton já está sendo baixado em outra janela.").into());
    }
    // O nome da pasta é o do pacote, o mesmo que a pessoa teria baixando por conta própria.
    let name = release.url.rsplit('/').next().unwrap_or_default().split(".tar").next().unwrap_or_default();
    if name.is_empty() || name.starts_with('.') || !name.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) {
        return Err(tr("O pacote não é o que eu esperava.").into());
    }
    let to = installed(family).into_iter().find(|i| i.version == release.version).map_or(share::folder().join(name), |i| i.path);
    let share = |bytes: u64, from: f64, to: f64, done: u64| from + (to - from) * (done as f64 / bytes.max(1) as f64).min(1.0);
    if !to.join("toolmanifest.vdf").exists() {
        let file = store.join(format!("{}-{}", family.key(), release.version));
        let name = family.name();
        fetch(&release.url, release.bytes, &release.sha256, &file, &|n| {
            tell(share(release.bytes, 0.0, 0.6, n), &tf!("{}: {} de {}", name, ui::size(n), ui::size(release.bytes)))
        })?;
        tell(0.62, tr("Abrindo o pacote"));
        // A marca de que veio daqui: só estas o atualizador pode apagar depois.
        unpack(&file, &to, |new| std::fs::write(new.join(OURS), ""))?;
        let _ = std::fs::remove_file(&file);
    }
    if let Some((name, short)) = runtime_of(&to) {
        tell(0.7, tr("Vendo as bibliotecas da Valve"));
        let r = runtime(name, short);
        let have = runtime_installed(name);
        match r {
            // Sem a internet da Valve, a versão que já existe continua servindo.
            Err(_) if have.is_some() => {}
            Err(e) => return Err(e),
            Ok(r) if have.as_deref() == Some(&r.version) && umu.join(name).join(".installed.ok").exists() => {}
            Ok(r) => {
                let file = store.join(format!("{name}-{}", r.version));
                // A Valve não publica o tamanho: vem do próprio servidor.
                let bytes = length(&r.url);
                fetch(&r.url, bytes, &r.sha256, &file, &|n| {
                    tell(share(bytes, 0.7, 0.94, n), &tf!("Bibliotecas da Valve: {} de {}", ui::size(n), ui::size(bytes)))
                })?;
                tell(0.95, tr("Abrindo o pacote"));
                unpack(&file, &umu.join(r.name), |new| {
                    let _ = std::os::unix::fs::symlink("_v2-entry-point", new.join("umu"));
                    std::fs::write(new.join(".installed.ok"), "ok\n")
                })?;
                let _ = std::fs::remove_file(&file);
            }
        }
    }
    let shim = umu.join("umu-shim");
    std::fs::write(&shim, SHIM).map_err(failed)?;
    std::fs::set_permissions(&shim, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(failed)?;
    settled(&Settings::load());
    tell(1.0, tr("Pronto"));
    Ok(())
}

fn length(url: &str) -> u64 {
    let out = curl(url).args(["--head", "--output", "/dev/null", "--write-out", "%header{content-length}"]).output();
    out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok()).unwrap_or(0)
}

const OURS: &str = ".wind-os";

/// Depois de baixar ou de escolher outra versão: quem usa a daqui passa para a nova.
pub fn settled(settings: &Settings) {
    if let Some(now) = current(settings.proton, settings)
        && let Err(e) = share::heroic(&now)
    {
        eprintln!("windos-windows: Heroic: {e}");
    }
}

/// Apaga uma versão porque a pessoa pediu.
pub fn discard(old: &Installed) -> Result<(), Failure> {
    if !crate::run::is_free(old) {
        return Err(tr("Um programa aberto está usando esta versão. Feche-o e tente de novo.").into());
    }
    std::fs::remove_dir_all(&old.path).map_err(|e| e.to_string())?;
    Settings::change(|s| {
        if s.pinned.get(&old.family) == Some(&old.version) {
            s.pinned.remove(&old.family);
        }
    });
    settled(&Settings::load());
    Ok(())
}

/// Apaga as versões antigas que ninguém usa: ficam a mais nova, a presa, as abertas e as de outros programas.
pub fn clean(settings: &Settings) {
    for f in Family::ALL {
        for old in installed(f).into_iter().skip(1) {
            let ours = old.path.join(OURS).exists() && settings.pinned.get(&f) != Some(&old.version);
            if ours && crate::run::is_free(&old) && share::users(&old).is_empty() {
                let _ = std::fs::remove_dir_all(&old.path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_a_versao_da_etiqueta() {
        assert_eq!(Family::Cachy.version("cachyos-11.0-20261204-slr").as_deref(), Some("11.0-20261204"));
        assert_eq!(Family::Ge.version("GE-Proton11-19").as_deref(), Some("11-19"));
        assert_eq!(Family::Cachy.version("experimental-bleeding-edge-11.0"), None);
        assert_eq!(Family::Ge.version("GE-Proton../../x"), None);
    }

    #[test]
    fn compara_versoes() {
        assert!(order("11.0-20261204") > order("11.0-20261015"));
        assert!(order("11-19") > order("11-9"));
        assert!(order("11-1") > order("10-34"));
    }
}
