//! Favoritos dos navegadores do outro sistema para o Brave.
//!
//! Só favoritos. Senhas, cookies, histórico e sessões não são lidos. No Firefox os favoritos moram no mesmo
//! banco do histórico: ele é aberto na memória, só essa parte é consultada, e nada dele vai para o disco.

use super::volume::{Entry, Id, Volume};
use rusqlite::Connection;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// Um favorito, ou uma pasta deles.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Page { name: String, url: String },
    Folder { name: String, inside: Vec<Mark> },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    /// A barra embaixo do endereço.
    pub bar: Vec<Mark>,
    pub other: Vec<Mark>,
}

impl Marks {
    pub fn count(&self) -> usize {
        fn pages(all: &[Mark]) -> usize {
            all.iter().map(|m| if let Mark::Folder { inside, .. } = m { pages(inside) } else { 1 }).sum()
        }
        pages(&self.bar) + pages(&self.other)
    }
}

#[derive(Clone, Debug)]
pub struct Browser {
    pub name: &'static str,
    pub marks: Marks,
}

/// Onde cada navegador guarda os perfis, a partir da pasta pessoal. Os que usam a base do Chromium guardam do mesmo jeito.
pub struct Homes {
    chromium: &'static [(&'static str, &'static [&'static str])],
    firefox: &'static [&'static str],
}

pub const WINDOWS: Homes = Homes {
    chromium: &[
        ("Chrome", &["AppData/Local/Google/Chrome/User Data"]),
        ("Edge", &["AppData/Local/Microsoft/Edge/User Data"]),
        ("Brave", &["AppData/Local/BraveSoftware/Brave-Browser/User Data"]),
        ("Brave Origin", &["AppData/Local/BraveSoftware/Brave-Origin/User Data"]),
    ],
    firefox: &["AppData/Roaming/Mozilla/Firefox/Profiles"],
};

/// Instalado pelo sistema, por Flatpak ou por Snap.
pub const LINUX: Homes = Homes {
    chromium: &[
        ("Chrome", &[".config/google-chrome", ".var/app/com.google.Chrome/config/google-chrome"]),
        ("Chromium", &[".config/chromium", ".var/app/org.chromium.Chromium/config/chromium", "snap/chromium/common/chromium"]),
        ("Edge", &[".config/microsoft-edge", ".var/app/com.microsoft.Edge/config/microsoft-edge"]),
        ("Brave", &[".config/BraveSoftware/Brave-Browser", ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser"]),
        ("Brave Origin", &[".config/BraveSoftware/Brave-Origin"]),
        ("Vivaldi", &[".config/vivaldi"]),
    ],
    firefox: &[
        ".mozilla/firefox",
        ".config/mozilla/firefox",
        ".var/app/org.mozilla.firefox/.mozilla/firefox",
        "snap/firefox/common/.mozilla/firefox",
    ],
};

/// O nome de navegador que corresponde a este texto.
pub fn named(name: &str) -> Option<&'static str> {
    let all = [&WINDOWS, &LINUX].into_iter().flat_map(|h| h.chromium).map(|(n, _)| *n);
    all.chain(["Firefox"]).find(|n| *n == name)
}

/// Mais que isto não são favoritos de uma pessoa.
const MOST: u64 = 64 * 1024 * 1024;

/// Os navegadores da conta que têm algum favorito. Um arquivo com defeito só faz aquele navegador não aparecer.
pub fn find(v: &dyn Volume, home: &Id, homes: &Homes) -> Vec<Browser> {
    let mut out = Vec::new();
    for (name, paths) in homes.chromium {
        let mut marks = Marks::default();
        for (_, file) in inside(v, home, paths, |n| n == "Default" || n.starts_with("Profile "), "Bookmarks") {
            if let Some(m) = v.small_file(&file, MOST).ok().and_then(|b| from_chromium(&b)) {
                merge(&mut marks.bar, m.bar);
                merge(&mut marks.other, m.other);
            }
        }
        out.push(Browser { name, marks });
    }
    let mut marks = Marks::default();
    for (dir, file) in inside(v, home, homes.firefox, |_| true, "places.sqlite") {
        let Ok(base) = v.small_file(&file, 8 * MOST) else { continue };
        // O que mudou por último pode estar ainda no arquivo ao lado.
        let wal = v.find(&dir, "places.sqlite-wal").ok().flatten().and_then(|e| v.small_file(&e.id, 8 * MOST).ok());
        if let Some(m) = from_firefox(base, wal.as_deref()) {
            merge(&mut marks.bar, m.bar);
            merge(&mut marks.other, m.other);
        }
    }
    out.push(Browser { name: "Firefox", marks });
    out.retain(|b| b.marks.count() > 0);
    out
}

/// O arquivo `file` de cada perfil do navegador: a pasta do perfil e o arquivo.
fn inside(v: &dyn Volume, home: &Id, paths: &[&str], profile: impl Fn(&str) -> bool, file: &str) -> Vec<(Id, Id)> {
    let mut out = Vec::new();
    for path in paths {
        let Ok(Some(root)) = v.walk(home, path) else { continue };
        let mut profiles: Vec<Entry> = v.list(&root.id).unwrap_or_default();
        profiles.retain(|e| e.is_dir() && profile(&e.name));
        profiles.sort_by(|a, b| a.name.cmp(&b.name));
        out.extend(profiles.into_iter().filter_map(|p| Some((v.find(&p.id, file).ok()??.id, p.id))).map(|(f, p)| (p, f)));
    }
    out
}

fn from_chromium(b: &[u8]) -> Option<Marks> {
    let all: Value = serde_json::from_slice(b).ok()?;
    let read = |root: &str| marks_in(&all["roots"][root], 0);
    let mut other = read("other");
    other.extend(read("synced"));
    Some(Marks { bar: read("bookmark_bar"), other })
}

fn marks_in(folder: &Value, depth: u32) -> Vec<Mark> {
    let all = folder["children"].as_array().map_or(&[][..], |c| c);
    let one = |m: &Value| {
        let name = m["name"].as_str().unwrap_or_default().to_string();
        match m["type"].as_str()? {
            "url" => m["url"].as_str().filter(|u| fine(u)).map(|u| Mark::Page { name, url: u.into() }),
            "folder" if depth < 40 => Some(Mark::Folder { name, inside: marks_in(m, depth + 1) }),
            _ => None,
        }
    };
    all.iter().filter_map(one).collect()
}

/// Endereços de páginas. Os internos do navegador ("edge://settings") não abrem no Brave.
fn fine(url: &str) -> bool {
    ["http://", "https://", "ftp://", "mailto:"].iter().any(|s| url.starts_with(s))
}

fn from_firefox(base: Vec<u8>, wal: Option<&[u8]>) -> Option<Marks> {
    let base = apply_wal(base, wal);
    let mut db = Connection::open_in_memory().ok()?;
    let len = base.len();
    db.deserialize_read_exact("main", &base[..], len, true).ok()?;
    let mut ask = db
        .prepare("SELECT b.id, b.parent, b.type, coalesce(b.title, ''), p.url, b.guid FROM moz_bookmarks b LEFT JOIN moz_places p ON p.id = b.fk ORDER BY b.parent, b.position")
        .ok()?;
    struct Line {
        id: i64,
        parent: i64,
        ty: i64,
        title: String,
        url: Option<String>,
        guid: String,
    }
    let read =
        |r: &rusqlite::Row| Ok(Line { id: r.get(0)?, parent: r.get(1)?, ty: r.get(2)?, title: r.get(3)?, url: r.get(4)?, guid: r.get(5)? });
    let all: Vec<Line> = ask.query_map([], read).ok()?.flatten().collect();
    fn tree(all: &[Line], parent: i64, depth: u32) -> Vec<Mark> {
        let one = |l: &Line| match l.ty {
            1 => l.url.as_ref().filter(|u| fine(u)).map(|u| Mark::Page { name: l.title.clone(), url: u.clone() }),
            2 if depth < 40 => Some(Mark::Folder { name: l.title.clone(), inside: tree(all, l.id, depth + 1) }),
            _ => None,
        };
        all.iter().filter(|l| l.parent == parent && l.id != parent).filter_map(one).collect()
    }
    // Estes nomes são fixos em qualquer idioma. As etiquetas ficam em "tags________", que não é lida.
    let root = |guid: &str| all.iter().find(|l| l.guid == guid).map_or(Vec::new(), |l| tree(&all, l.id, 0));
    let mut other = root("menu________");
    other.extend(root("unfiled_____"));
    other.extend(root("mobile______"));
    Some(Marks { bar: root("toolbar_____"), other })
}

/// Põe no banco as páginas que ainda estavam no arquivo "-wal", até a última gravação completa.
fn apply_wal(mut base: Vec<u8>, wal: Option<&[u8]>) -> Vec<u8> {
    let number = |b: &[u8], at: usize| b.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()));
    let Some(wal) = wal.filter(|w| number(w, 0).is_some_and(|m| m & !1 == 0x377f_0682)) else { return as_plain(base) };
    let (Some(page), Some(salt)) = (number(wal, 8), wal.get(16..24)) else { return as_plain(base) };
    let page = page as usize;
    if !page.is_power_of_two() || !(512..=65536).contains(&page) {
        return as_plain(base);
    }
    // Cada gravação traz a soma da anterior: ao primeiro engano, o resto é sobra antiga.
    let big = wal[3] & 1 == 1;
    let sum = |(mut a, mut b): (u32, u32), data: &[u8]| {
        for c in data.as_chunks::<8>().0 {
            let w = |i: usize| {
                let b: [u8; 4] = c[i..i + 4].try_into().unwrap();
                if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) }
            };
            a = a.wrapping_add(w(0)).wrapping_add(b);
            b = b.wrapping_add(w(4)).wrapping_add(a);
        }
        (a, b)
    };
    let mut check = sum((0, 0), &wal[..24]);
    let mut waiting: Vec<(usize, &[u8])> = Vec::new();
    for f in wal[32.min(wal.len())..].chunks_exact(24 + page) {
        let (head, data) = f.split_at(24);
        check = sum(sum(check, &head[..8]), data);
        if &head[8..16] != salt || Some(check.0) != number(head, 16) || Some(check.1) != number(head, 20) {
            break;
        }
        waiting.push((number(head, 0).unwrap_or(0) as usize, data));
        // Diferente de zero: fim de uma gravação, com o tamanho que o banco passou a ter.
        let pages = number(head, 4).unwrap_or(0) as usize;
        if pages > 0 && pages.saturating_mul(page) as u64 <= 8 * MOST {
            base.resize(pages * page, 0);
            for (n, data) in waiting.drain(..) {
                if let Some(at) = n.checked_sub(1).and_then(|n| base.get_mut(n * page..(n + 1) * page)) {
                    at.copy_from_slice(data);
                }
            }
        }
    }
    as_plain(base)
}

/// Um banco na memória não aceita o modo "wal": o cabeçalho volta ao modo comum.
fn as_plain(mut base: Vec<u8>) -> Vec<u8> {
    if let Some(m) = base.get_mut(18..20) {
        m.fill(1);
    }
    base
}

/// Soma sem repetir: pastas com o mesmo nome viram uma, e um endereço que já está ali não entra de novo.
fn merge(into: &mut Vec<Mark>, more: Vec<Mark>) {
    for m in more {
        match m {
            Mark::Page { ref url, .. } => {
                if !into.iter().any(|o| matches!(o, Mark::Page { url: u, .. } if u == url)) {
                    into.push(m);
                }
            }
            Mark::Folder { name, inside } => {
                let own = into.iter_mut().find_map(|o| match o {
                    Mark::Folder { name: n, inside } if *n == name => Some(inside),
                    _ => None,
                });
                match own {
                    Some(own) => merge(own, inside),
                    None => into.push(Mark::Folder { name, inside }),
                }
            }
        }
    }
}

/// Junta os navegadores escolhidos. O primeiro fica como era; os outros entram em uma pasta com o nome deles.
pub fn together(all: Vec<Browser>) -> Marks {
    let mut out = Marks::default();
    for (i, b) in all.into_iter().enumerate() {
        if i == 0 {
            out = b.marks;
        } else {
            let Marks { mut bar, other } = b.marks;
            merge(&mut bar, other);
            merge(&mut out.bar, vec![Mark::Folder { name: b.name.into(), inside: bar }]);
        }
    }
    out
}

/// Pastas dos navegadores que podem receber os favoritos, o do sistema primeiro.
const HERE: [(&str, &str); 2] = [("brave-origin", "BraveSoftware/Brave-Origin"), ("brave-browser", "BraveSoftware/Brave-Browser")];

#[derive(Debug, PartialEq)]
pub enum Done {
    Brave,
    /// Não há Brave: ficou um arquivo que qualquer navegador importa.
    File(PathBuf),
}

#[derive(Debug, PartialEq)]
pub enum Refused {
    /// O Brave está aberto e gravaria por cima ao fechar.
    Open,
    Write,
}

/// Guarda no Brave, somando ao que já houver.
pub fn save(marks: Marks, config: &Path, documents: &Path) -> Result<Done, Refused> {
    let Some((_, dir)) = HERE.iter().find(|(program, dir)| crate::system::has(program) || config.join(dir).is_dir()) else {
        super::copy::directory(documents).map_err(|_| Refused::Write)?;
        let name = documents.join(tr_file_name());
        let file = keep_new(&name, html(&marks).as_bytes()).map_err(|_| Refused::Write)?;
        return Ok(Done::File(file));
    };
    let root = config.join(dir);
    // O Brave deixa esta marca, que é um atalho sem destino, enquanto está aberto.
    if std::fs::symlink_metadata(root.join("SingletonLock")).is_ok() && running(&root) {
        return Err(Refused::Open);
    }
    let file = root.join("Default/Bookmarks");
    if file.is_symlink() { return Err(Refused::Write); }
    let old = std::fs::read(&file).ok();
    let mut now = match &old {
        Some(b) => serde_json::from_slice(b).map_err(|_| Refused::Write)?,
        None => empty(),
    };
    add(&mut now, marks);
    let write = || -> std::io::Result<()> {
        super::copy::directory(file.parent().unwrap())?;
        if let Some(old) = &old {
            keep_new(&file.with_extension("antes-de-trazer"), old)?;
        }
        let (new, mut f) = super::copy::temporary(file.parent().unwrap())?;
        let done = (|| {
            std::io::Write::write_all(&mut f, serde_json::to_string_pretty(&now)?.as_bytes())?;
            f.sync_all()?;
            if (std::fs::symlink_metadata(root.join("SingletonLock")).is_ok() && running(&root))
                || file.is_symlink() || std::fs::read(&file).ok() != old {
                return Err(std::io::Error::other("os favoritos mudaram"));
            }
            std::fs::rename(&new, &file)
        })();
        let _ = std::fs::remove_file(new);
        done
    };
    write().map(|_| Done::Brave).map_err(|_| Refused::Write)
}

/// Uma cópia/exportação não substitui outra que já estava guardada.
fn keep_new(name: &Path, contents: &[u8]) -> std::io::Result<PathBuf> {
    let (part, mut f) = super::copy::temporary(name.parent().ok_or_else(|| std::io::Error::other("pasta inválida"))?)?;
    let done = (|| {
        std::io::Write::write_all(&mut f, contents)?;
        f.sync_all()?;
        let mut to = name.to_path_buf();
        for n in 1.. {
            match super::copy::publish(&part, &to) {
                Ok(()) => return Ok(to),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => to = super::copy::other_name(name, "favoritos", n),
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    })();
    let _ = std::fs::remove_file(part);
    done
}

fn tr_file_name() -> &'static str {
    wind_ui::i18n::tr("Favoritos que vieram.html")
}

/// A marca aponta para "computador-número": confere se o programa desse número ainda existe.
fn running(root: &Path) -> bool {
    let target = std::fs::read_link(root.join("SingletonLock")).unwrap_or_default();
    let pid = target.to_string_lossy().rsplit('-').next().and_then(|p| p.parse::<u32>().ok());
    pid.is_none_or(|p| Path::new("/proc").join(p.to_string()).exists())
}

fn empty() -> Value {
    let folder = |id: &str, name: &str| json!({"children": [], "date_added": "0", "date_last_used": "0", "date_modified": "0", "id": id, "name": name, "type": "folder"});
    json!({"roots": {
        "bookmark_bar": folder("1", "Bookmarks bar"),
        "other": folder("2", "Other bookmarks"),
        "synced": folder("3", "Mobile bookmarks"),
    }, "version": 1})
}

fn add(all: &mut Value, marks: Marks) {
    // Sem a soma de conferência, o navegador lê e calcula outra.
    if let Some(o) = all.as_object_mut() {
        o.remove("checksum");
    }
    let mut last = 3;
    fn highest(v: &Value, most: &mut u64) {
        *most = (*most).max(v["id"].as_str().and_then(|i| i.parse().ok()).unwrap_or(0));
        v["children"].as_array().into_iter().flatten().for_each(|c| highest(c, most));
    }
    for root in ["bookmark_bar", "other", "synced"] {
        highest(&all["roots"][root], &mut last);
    }
    for (root, more) in [("bookmark_bar", marks.bar), ("other", marks.other)] {
        add_in(&mut all["roots"][root], more, &mut last);
    }
}

fn add_in(folder: &mut Value, more: Vec<Mark>, last: &mut u64) {
    if !folder["children"].is_array() {
        folder["children"] = json!([]);
    }
    let Some(children) = folder["children"].as_array_mut() else { return };
    for m in more {
        match m {
            Mark::Page { name, url } => {
                if !children.iter().any(|c| c["url"] == url.as_str()) {
                    children.push(entry(last, &name, "url", ("url", url.into())));
                }
            }
            Mark::Folder { name, inside } => {
                let at = children.iter().position(|c| c["type"] == "folder" && c["name"] == name.as_str());
                let at = at.unwrap_or_else(|| {
                    children.push(entry(last, &name, "folder", ("children", json!([]))));
                    children.len() - 1
                });
                add_in(&mut children[at], inside, last);
            }
        }
    }
}

fn entry(last: &mut u64, name: &str, ty: &str, (key, value): (&str, Value)) -> Value {
    *last += 1;
    let mut m = Map::new();
    m.insert("date_added".into(), "0".into());
    m.insert("id".into(), last.to_string().into());
    m.insert("name".into(), name.into());
    m.insert("type".into(), ty.into());
    m.insert(key.into(), value);
    Value::Object(m)
}

/// O formato de troca que todo navegador importa.
fn html(marks: &Marks) -> String {
    let safe = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    fn list(all: &[Mark], out: &mut String, safe: &dyn Fn(&str) -> String) {
        *out += "<DL><p>\n";
        for m in all {
            match m {
                Mark::Page { name, url } => *out += &format!("<DT><A HREF=\"{}\">{}</A>\n", safe(url), safe(name)),
                Mark::Folder { name, inside } => {
                    *out += &format!("<DT><H3>{}</H3>\n", safe(name));
                    list(inside, out, safe);
                }
            }
        }
        *out += "</DL><p>\n";
    }
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n",
    );
    let mut all = marks.bar.clone();
    merge(&mut all, marks.other.clone());
    list(&all, &mut out, &safe);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str, url: &str) -> Mark {
        Mark::Page { name: name.into(), url: url.into() }
    }

    fn folder(name: &str, inside: Vec<Mark>) -> Mark {
        Mark::Folder { name: name.into(), inside }
    }

    #[test]
    fn imported_bookmarks_cannot_overwrite_or_run_local_code() {
        assert!(!fine("javascript:alert(1)") && !fine("file:///etc/passwd"));
        assert!(fine("https://example.org"));
        let dir = std::env::temp_dir().join(format!("wind-bookmarks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("bookmarks.html");
        std::fs::write(&file, "existing").unwrap();
        let saved = keep_new(&file, b"new").unwrap();
        assert_ne!(saved, file);
        assert_eq!(std::fs::read(&file).unwrap(), b"existing");
        assert_eq!(std::fs::read(saved).unwrap(), b"new");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_chromium() {
        let text = br#"{"checksum":"x","roots":{"bookmark_bar":{"children":[{"name":"A","type":"url","url":"https://a.example/"},
            {"name":"P","type":"folder","children":[{"name":"B","type":"url","url":"https://b.example/"}]},
            {"name":"interno","type":"url","url":"edge://settings/"}],"type":"folder"},"other":{"children":[]},"synced":{"children":[]}}}"#;
        let m = from_chromium(text).unwrap();
        assert_eq!(m.bar, [page("A", "https://a.example/"), folder("P", vec![page("B", "https://b.example/")])]);
        assert_eq!(m.count(), 2);
        assert!(from_chromium(b"nada").is_none());
    }

    #[test]
    fn saving_twice_adds_nothing() {
        let marks =
            Marks { bar: vec![page("A", "https://a/"), folder("P", vec![page("B", "https://b/")])], other: vec![page("C", "https://c/")] };
        let mut all = empty();
        add(&mut all, marks.clone());
        let first = all.clone();
        add(&mut all, marks);
        assert_eq!(all, first);
        assert_eq!(all["roots"]["bookmark_bar"]["children"][1]["children"][0]["url"], "https://b/");
        let ids: Vec<&str> =
            all["roots"]["bookmark_bar"]["children"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["4", "5"]);
    }

    #[test]
    fn the_second_browser_gets_a_folder() {
        let b = |name, url| Browser { name, marks: Marks { bar: vec![page("x", url)], other: vec![] } };
        let m = together(vec![b("Chrome", "https://a/"), b("Edge", "https://b/")]);
        assert_eq!(m.bar, [page("x", "https://a/"), folder("Edge", vec![page("x", "https://b/")])]);
    }

    #[test]
    fn html_is_safe() {
        let t = html(&Marks { bar: vec![page("<b>\"", "https://a/?x=1&y=2")], other: vec![] });
        assert!(t.contains("<A HREF=\"https://a/?x=1&amp;y=2\">&lt;b&gt;&quot;</A>"));
    }
}
