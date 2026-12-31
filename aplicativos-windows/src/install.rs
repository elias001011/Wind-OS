//! Depois de executar: acha o que um instalador deixou, guarda na lista e cria os atalhos do menu.

use crate::library::{self, Entry, Program};
use wind_ui::i18n::tr;
use crate::{lnk, pe, pictures, run};
use gtk::glib;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Todos os arquivos com uma terminação, sem seguir atalhos do Linux nem descer demais.
fn files(dir: &Path, end: &str, depth: u8, out: &mut Vec<PathBuf>) {
    for d in fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = d.file_type() else { continue };
        if kind.is_dir() && depth > 0 {
            files(&d.path(), end, depth - 1, out);
        } else if kind.is_file() && d.file_name().to_string_lossy().to_lowercase().ends_with(end) {
            out.push(d.path());
        }
        if out.len() > 2000 {
            return;
        }
    }
}

/// O arquivo de um caminho do Windows dentro do prefixo. O Windows não diferencia maiúsculas, e o Linux sim.
pub fn inside(prefix: &Path, target: &str) -> Option<PathBuf> {
    let rest = target.get(3..).filter(|_| target.get(..3).is_some_and(|d| d.eq_ignore_ascii_case("c:\\")))?;
    let prefix = prefix.canonicalize().ok()?;
    let root = prefix.join("drive_c").canonicalize().ok()?;
    if !root.starts_with(&prefix) { return None; }
    let mut at = root.clone();
    for part in rest.split('\\').filter(|p| !p.is_empty()) {
        if part == ".." || part.contains('/') {
            return None;
        }
        let direct = at.join(part);
        at = if direct.exists() {
            direct
        } else {
            fs::read_dir(&at).ok()?.flatten().find(|d| d.file_name().to_string_lossy().to_lowercase() == part.to_lowercase())?.path()
        };
        at = at.canonicalize().ok()?;
        if !at.starts_with(&root) { return None; }
    }
    at.is_file().then_some(at)
}

/// Atalho que não é o programa: desinstalar, ajuda, página na internet.
fn is_extra(name: &str, target: &str) -> bool {
    const WORDS: [&str; 16] = [
        "uninst", "desinst", "remove ", "remover", "readme", "leia-me", "help", "ajuda", "manual", "license", "licen", "website", "changelog",
        "release notes", "crash", "report",
    ];
    let (name, target) = (name.to_lowercase(), target.to_lowercase());
    let file = target.rsplit('\\').next().unwrap_or_default();
    WORDS.iter().any(|w| name.contains(w)) || ["unins", "uninstall", "setup", "vcredist", "dxsetup"].iter().any(|w| file.starts_with(w))
}

/// Os programas instalados em um prefixo, pelos atalhos que o instalador criou.
pub fn shortcuts(prefix: &Path) -> Vec<Entry> {
    let c = prefix.join("drive_c");
    let mut links = Vec::new();
    files(&c.join("ProgramData/Microsoft/Windows/Start Menu"), ".lnk", 5, &mut links);
    for user in fs::read_dir(c.join("users")).into_iter().flatten().flatten().filter(|u| u.file_type().is_ok_and(|t| t.is_dir())) {
        files(&user.path().join("AppData/Roaming/Microsoft/Windows/Start Menu"), ".lnk", 5, &mut links);
        files(&user.path().join("Desktop"), ".lnk", 1, &mut links);
    }
    links.sort();
    let mut out: Vec<Entry> = Vec::new();
    for l in links {
        let Some(link) = fs::read(&l).ok().filter(|d| d.len() < 1 << 20).and_then(|d| lnk::read(&d)) else { continue };
        let name = pe::plain(&l.file_stem().unwrap_or_default().to_string_lossy());
        let program = link.target.to_lowercase().ends_with(".exe") && inside(prefix, &link.target).is_some();
        let known = out.iter().any(|e| e.target.eq_ignore_ascii_case(&link.target) && e.args == link.args);
        if program && !known && !is_extra(&name, &link.target) {
            out.push(Entry { name, target: link.target, args: link.args, dir: link.dir, icon: String::new() });
        }
    }
    out
}

/// Sem atalho nenhum, o maior programa de janela que o instalador pôs em Arquivos de Programas.
pub fn guess(prefix: &Path) -> Vec<Entry> {
    let c = prefix.join("drive_c");
    let own = ["common files", "internet explorer", "windows media player", "windows nt"];
    let mut all = Vec::new();
    for base in ["Program Files", "Program Files (x86)", "Games", "GOG Games"] {
        for d in fs::read_dir(c.join(base)).into_iter().flatten().flatten() {
            if d.file_type().is_ok_and(|t| t.is_dir()) && !own.contains(&d.file_name().to_string_lossy().to_lowercase().as_str()) {
                files(&d.path(), ".exe", 3, &mut all);
            }
        }
    }
    let good = all.into_iter().filter_map(|f| {
        let target = format!("C:\\{}", f.strip_prefix(&c).ok()?.to_str()?.replace('/', "\\"));
        let info = pe::read(&f).filter(|i| i.graphical && !is_extra("", &target))?;
        let name = if info.name.is_empty() { crate::sheet::name_from(&f.file_name()?.to_string_lossy()) } else { info.name };
        Some((fs::metadata(&f).ok()?.len(), Entry { name, target, ..Default::default() }))
    });
    good.max_by_key(|g| g.0).map(|g| g.1).into_iter().collect()
}

fn applications() -> PathBuf {
    glib::user_data_dir().join("applications")
}

fn desktop_name(id: &str, n: usize) -> String {
    if n == 0 { format!("windos-windows-{id}.desktop") } else { format!("windos-windows-{id}-{}.desktop", n + 1) }
}

/// Valor de uma linha de um arquivo .desktop.
fn value(t: &str) -> String {
    t.replace('\\', "\\\\").replace(['\n', '\r'], " ")
}

/// Grava o programa, os ícones e um atalho no menu para cada jeito de abrir.
pub fn keep(p: &mut Program) -> io::Result<()> {
    fs::create_dir_all(p.folder())?;
    let folder = p.folder();
    for (i, e) in p.entries.iter_mut().enumerate().filter(|(_, e)| e.icon.is_empty()) {
        let from = inside(&folder.join("prefixo"), &e.target).unwrap_or_else(|| PathBuf::from(&e.target));
        let name = format!("icone-{}.png", i + 1);
        if pictures::save(&from, &folder.join(&name)) {
            e.icon = name;
        }
    }
    p.save()?;
    fs::create_dir_all(applications())?;
    for (n, e) in p.entries.iter().enumerate() {
        let icon = if e.icon.is_empty() { "application-x-executable".into() } else { folder.join(&e.icon).to_string_lossy().into_owned() };
        let text = format!(
            "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec=windos-windows executar {} {n}\nTryExec=windos-windows\nIcon={}\n\
             Categories=X-Windows;\nKeywords=windows;exe;proton;\nStartupWMClass={}\nX-Windos-Programa={}\nActions=remover;\n\n\
             [Desktop Action remover]\nName={}\nExec=windos-windows remover {}\n",
            value(&e.name),
            value(&p.maker),
            p.id,
            value(&icon),
            run::window_class(&p.id),
            p.id,
            tr("Remover"),
            p.id,
        );
        fs::write(applications().join(desktop_name(&p.id, n)), text)?;
    }
    // Uma versão nova pode ter menos atalhos que a de antes.
    let mut n = p.entries.len();
    while fs::remove_file(applications().join(desktop_name(&p.id, n))).is_ok() {
        n += 1;
    }
    Ok(())
}

/// Tira do menu e apaga a pasta do programa, com tudo o que ele guardou.
pub fn remove(p: &Program) -> io::Result<()> {
    for n in 0..p.entries.len().max(1) {
        match fs::remove_file(applications().join(desktop_name(&p.id, n))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    // Uma pasta sem o código seria a de todos os programas.
    if p.id.is_empty() || p.folder().parent() != Some(&library::root().join("programas")) {
        return Err(io::Error::other("pasta inesperada"));
    }
    library::remove_tree(&p.folder())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separa_programa_de_desinstalador() {
        assert!(is_extra("Uninstall Notepad++", "C:\\x\\uninstall.exe") && is_extra("7-Zip Help", "C:\\x\\7-zip.chm"));
        assert!(!is_extra("7-Zip File Manager", "C:\\Program Files\\7-Zip\\7zFM.exe") && !is_extra("SuperTuxKart", "C:\\a\\supertuxkart.exe"));
    }

    #[test]
    fn caminho_do_windows_nao_sai_do_prefixo() {
        let dir = std::env::temp_dir().join(format!("windos-dentro-{}", std::process::id()));
        fs::create_dir_all(dir.join("drive_c/Program Files/App")).unwrap();
        fs::write(dir.join("drive_c/Program Files/App/App.exe"), "").unwrap();
        assert!(inside(&dir, "C:\\program files\\app\\APP.EXE").is_some());
        assert_eq!(inside(&dir, "C:\\..\\..\\etc\\passwd"), None);
        assert_eq!(inside(&dir, "D:\\x.exe"), None);
        std::os::unix::fs::symlink("/etc", dir.join("drive_c/outside")).unwrap();
        assert_eq!(inside(&dir, "C:\\outside\\passwd"), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
