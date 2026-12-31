//! Programas de Linux baixados que a pessoa pôs no menu.
//!
//! O próprio atalho guarda tudo: onde está o arquivo e uma marca dele, para reconhecê-lo se mudar de lugar.
//! Com o `TryExec` apontando para o arquivo, o atalho some do menu, da dock e da busca assim que ele é apagado.

use crate::elf::{self, Kind};
use crate::pe::plain;
use wind_ui::i18n::tr;
use crate::sheet;
use crate::{library, run};
use gtk::{gdk, glib};
use gtk::prelude::*;
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const START: &str = "wind-programa-";
const GROUP: &str = "Desktop Entry";

/// O que um programa diz de si mesmo.
#[derive(Clone, Debug, Default)]
pub struct Face {
    pub name: String,
    pub comment: String,
    pub categories: String,
    pub class: String,
    pub icon: Option<PathBuf>,
}

/// Um atalho que saiu daqui.
#[derive(Clone, Debug)]
pub struct Shortcut {
    pub id: String,
    pub name: String,
    pub file: PathBuf,
    mark: String,
}

fn applications() -> PathBuf {
    glib::user_data_dir().join("applications")
}

fn icons() -> PathBuf {
    library::root().join("linux")
}

impl Shortcut {
    pub fn path(&self) -> PathBuf {
        applications().join(format!("{START}{}.desktop", self.id))
    }

    pub fn icon(&self) -> Option<PathBuf> {
        ["png", "svg"].iter().map(|e| icons().join(format!("{}.{e}", self.id))).find(|p| p.exists())
    }

    fn drop(&self) -> io::Result<()> {
        if let Some(i) = self.icon() {
            let _ = fs::remove_file(i);
        }
        if valid_mark(&self.mark) { let _ = library::remove_tree(&opened(&self.mark)); }
        fs::remove_file(self.path())
    }
}

/// Onde fica aberto um AppImage que este sistema não consegue montar.
pub fn opened(mark: &str) -> PathBuf {
    glib::user_cache_dir().join("windos-windows/abertos").join(mark)
}

/// Tamanho e SHA-256 do arquivo inteiro: uma parte igual não prova que o programa é o mesmo.
pub fn mark(file: &Path) -> io::Result<String> {
    let mut f = fs::File::open(file)?;
    let size = f.metadata()?.len();
    let mut sum = glib::Checksum::new(glib::ChecksumType::Sha256).ok_or_else(|| io::Error::other("SHA-256 indisponível"))?;
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buffer)?;
        if n == 0 { break; }
        sum.update(&buffer[..n]);
    }
    Ok(format!("{size}-{}", sum.string().ok_or_else(|| io::Error::other("SHA-256 indisponível"))?))

}

fn valid_mark(mark: &str) -> bool {
    mark.split_once('-').is_some_and(|(size, hash)| !size.is_empty() && size.bytes().all(|b| b.is_ascii_digit())
        && matches!(hash.len(), 32 | 64) && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn all() -> Vec<Shortcut> {
    let one = |d: fs::DirEntry| {
        let id = d.file_name().to_str()?.strip_prefix(START)?.strip_suffix(".desktop")?.to_string();
        let k = glib::KeyFile::new();
        k.load_from_file(d.path(), glib::KeyFileFlags::NONE).ok()?;
        let text = |key| k.string(GROUP, key).ok().map(|v| v.to_string());
        let mark = text("X-Wind-Marca")?;
        if !valid_mark(&mark) || id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { return None; }
        Some(Shortcut { id, name: text("Name")?, file: text("X-Wind-Arquivo")?.into(), mark })
    };
    fs::read_dir(applications()).into_iter().flatten().flatten().filter_map(one).collect()
}

/// O disco onde o arquivo estava não está ligado agora: não é a mesma coisa que ter sido apagado.
fn unplugged(file: &Path) -> bool {
    let deep = [("/run/media", 5), ("/media", 4), ("/mnt", 3)].into_iter().find(|(base, _)| file.starts_with(base));
    deep.is_some_and(|(_, n)| {
        let disk: PathBuf = file.components().take(n).collect();
        // Uma pasta de montagem vazia é a de um disco desligado.
        fs::read_dir(disk).map_or(true, |mut d| d.next().is_none())
    })
}

/// Esquece os atalhos de arquivos que a pessoa apagou, e limpa o que uma janela fechada à força deixou.
pub fn tidy() {
    for d in fs::read_dir(glib::user_cache_dir().join("windos-windows")).into_iter().flatten().flatten() {
        if d.file_name().to_str().and_then(|n| n.strip_prefix("ver-")).is_some_and(|pid| !Path::new("/proc").join(pid).exists()) {
            let _ = library::remove_tree(&d.path());
        }
    }
    // O TryExec já o esconde na hora. O atalho espera um mês antes de ser apagado, para voltar se o arquivo só mudou de lugar.
    const MONTH: i64 = 30 * 24 * 3600;
    let now = glib::DateTime::now_utc().map_or(0, |d| d.to_unix());
    for s in all().into_iter().filter(|s| !s.file.exists() && !unplugged(&s.file)) {
        let k = glib::KeyFile::new();
        if k.load_from_file(s.path(), glib::KeyFileFlags::KEEP_TRANSLATIONS).is_err() {
            continue;
        }
        let done = match k.int64(GROUP, GONE) {
            Ok(since) if now - since > MONTH => s.drop(),
            Ok(_) => Ok(()),
            Err(_) => {
                k.set_int64(GROUP, GONE, now);
                save(&k, &s.path())
            }
        };
        if let Err(e) = done {
            eprintln!("windos-windows: {}: {e}", s.id);
        }
    }
}

const GONE: &str = "X-Wind-Sumiu";

/// O atalho deste arquivo. Se ele mudou de pasta, o atalho muda junto.
pub fn find(file: &Path) -> Option<Shortcut> {
    let all = all();
    if let Some(s) = all.iter().find(|s| s.file == file) {
        return Some(s.clone());
    }
    let lost: Vec<Shortcut> = all.into_iter().filter(|s| !s.file.exists()).collect();
    if lost.is_empty() {
        return None;
    }
    let mark = mark(file).ok()?;
    let old = lost.into_iter().find(|s| s.mark == mark)?;
    let k = glib::KeyFile::new();
    k.load_from_file(old.path(), glib::KeyFileFlags::KEEP_TRANSLATIONS).ok()?;
    point(&k, file);
    save(&k, &old.path()).ok()?;
    Some(Shortcut { file: file.into(), ..old })
}

fn save(k: &glib::KeyFile, to: &Path) -> io::Result<()> {
    let new = to.with_extension("novo");
    fs::write(&new, k.to_data().as_str())?;
    fs::rename(new, to)
}

/// Um argumento de `Exec`, entre aspas e com os escapes que a especificação pede.
fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '`' | '$' | '\\' => out.extend(['\\', c]),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out + "\""
}

fn point(k: &glib::KeyFile, file: &Path) {
    let path = file.to_string_lossy();
    k.set_string(GROUP, "Exec", &format!("windos-windows abrir {}", quoted(&path)));
    k.set_string(GROUP, "X-Wind-Arquivo", &path);
    let _ = k.remove_key(GROUP, GONE);
    // Sem a permissão de execução o TryExec esconderia o atalho para sempre; aí vale só a faxina.
    if fs::metadata(file).is_ok_and(|m| m.permissions().mode() & 0o100 != 0) {
        k.set_string(GROUP, "TryExec", &path);
    }
}

/// Põe no menu. Abrir de novo o mesmo arquivo não cria outro atalho.
pub fn add(file: &Path, face: &Face) -> io::Result<Shortcut> {
    if let Some(s) = find(file) {
        return Ok(s);
    }
    fs::create_dir_all(applications())?;
    fs::create_dir_all(icons())?;
    let base: String = face.name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let base = Some(base.trim_matches('-')).filter(|b| !b.is_empty()).unwrap_or("programa").chars().take(40).collect::<String>();
    let id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|id| !applications().join(format!("{START}{id}.desktop")).exists());
    let s = Shortcut { id: id.unwrap_or(base), name: face.name.clone(), file: file.into(), mark: mark(file)? };
    let k = glib::KeyFile::new();
    k.set_string(GROUP, "Type", "Application");
    k.set_string(GROUP, "Name", &face.name);
    if !face.comment.is_empty() {
        k.set_string(GROUP, "Comment", &face.comment);
    }
    point(&k, file);
    let icon = face.icon.as_ref().and_then(|i| {
        let end = i.extension().and_then(|e| e.to_str()).filter(|e| *e == "svg").unwrap_or("png");
        let to = icons().join(format!("{}.{end}", s.id));
        fs::copy(i, &to).ok().map(|_| to.to_string_lossy().into_owned())
    });
    k.set_string(GROUP, "Icon", &icon.unwrap_or("application-x-executable".into()));
    k.set_string(GROUP, "Categories", if face.categories.is_empty() { "Utility;" } else { &face.categories });
    if !face.class.is_empty() {
        k.set_string(GROUP, "StartupWMClass", &face.class);
    }
    k.set_string(GROUP, "X-Wind-Marca", &s.mark);
    k.set_string(GROUP, "Actions", "remover;");
    let action = "Desktop Action remover";
    k.set_string(action, "Name", tr("Remover"));
    k.set_string(action, "Exec", &format!("windos-windows remover {}", s.id));
    save(&k, &s.path())?;
    Ok(s)
}

/// Só o atalho, ou também o arquivo ou a pasta dele, que vão para a lixeira.
pub fn remove(s: &Shortcut, what: Option<&Path>) -> Result<(), String> {
    if let Some(p) = what.filter(|p| p.exists()) {
        gtk::gio::File::for_path(p).trash(gtk::gio::Cancellable::NONE).map_err(|e| e.to_string())?;
    }
    s.drop().map_err(|e| e.to_string())
}

/// A pasta de um programa que veio em um .tar.gz: só quando ela é dele, e não um lugar de guardar de tudo.
pub fn own_folder(file: &Path) -> Option<PathBuf> {
    let dir = file.parent().filter(|d| !run::is_common(d))?;
    // Com um arquivo só não há o que oferecer além dele.
    (fs::read_dir(dir).ok()?.flatten().count() > 1).then(|| dir.to_path_buf())
}

/// Pasta temporária que some junto com a variável.
pub struct Temp(pub PathBuf);

impl Temp {
    pub fn new() -> io::Result<Self> {
        let p = glib::user_cache_dir().join(format!("windos-windows/ver-{}", std::process::id()));
        fs::create_dir_all(&p)?;
        Ok(Temp(p))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// O nome e o ícone que o programa traz. Nada dele é executado: a leitura de um AppImage acontece numa caixa sem rede.
pub fn face(file: &Path, temp: &Temp) -> Face {
    let plain_name = sheet::name_from(&file.file_name().unwrap_or_default().to_string_lossy());
    let mut face = match elf::read(file) {
        Some(i) if i.kind == Kind::AppImage => inside(file, i.offset, &temp.0),
        Some(i) if i.kind == Kind::Program => Face { icon: near(file), ..Default::default() },
        _ => Face::default(),
    };
    if face.name.is_empty() {
        // "antigravity" fica "Antigravity"; "OpenRGB" continua como está.
        let mut c = plain_name.chars();
        face.name = match c.next() {
            Some(f) if !plain_name.chars().any(char::is_uppercase) => f.to_uppercase().chain(c).collect(),
            _ => plain_name,
        };
    }
    // Um arquivo que não é imagem não vira ícone.
    face.icon = face.icon.filter(|i| gdk::Texture::from_filename(i).is_ok());
    face
}

/// Lê um arquivo de fora numa caixa sem rede, que só enxerga o próprio arquivo (`/programa`) e uma pasta vazia (`/sai`).
pub fn boxed(file: &Path, to: &Path, command: &[&str]) -> bool {
    let mut c = Command::new("bwrap");
    c.args(["--unshare-all", "--die-with-parent", "--clearenv", "--setenv", "PATH", "/usr/bin", "--ro-bind", "/usr", "/usr"]);
    c.args(["--symlink", "usr/bin", "/bin", "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64", "--dev", "/dev", "--proc", "/proc"]);
    c.args(["--tmpfs", "/tmp", "--ro-bind"]).arg(file).arg("/programa").arg("--bind").arg(to).arg("/sai");
    c.args(["--chdir", "/sai", "--", "/usr/bin/prlimit", "--fsize=20000000", "--cpu=20"]).args(command);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Um arquivo que saiu da caixa. Um atalho de lá de dentro poderia apontar para um arquivo da pessoa.
pub fn real(p: &Path, inside: &Path) -> Option<PathBuf> {
    fs::canonicalize(p).ok().filter(|r| r.starts_with(inside) && r.is_file())
}

/// Nome, descrição e o resto, de um atalho que veio com o programa.
pub fn described(desktop: &Path) -> Option<Face> {
    let k = glib::KeyFile::new();
    k.load_from_file(desktop, glib::KeyFileFlags::NONE).ok()?;
    let text = |key| k.locale_string(GROUP, key, None).map(|v| plain(&v)).unwrap_or_default();
    Some(Face { name: text("Name"), comment: text("Comment"), categories: text("Categories"), class: text("StartupWMClass"), icon: None })
}

fn inside(file: &Path, offset: u64, to: &Path) -> Face {
    let offset = offset.to_string();
    let take = ["unsquashfs", "-quiet", "-no-progress", "-no-xattrs", "-force", "-follow-symlinks", "-offset", &offset];
    boxed(file, to, &[&take[..], &["-dest", "/sai", "/programa", ".DirIcon", "*.desktop"]].concat());
    let desktop = fs::read_dir(to).into_iter().flatten().flatten().map(|d| d.path()).find(|p| p.extension().is_some_and(|e| e == "desktop"));
    let mut out = desktop.and_then(|d| real(&d, to)).and_then(|d| described(&d)).unwrap_or_default();
    if let Some(i) = real(&to.join(".DirIcon"), to) {
        // Vem sem terminação: a do tipo de verdade é o que o menu espera.
        let svg = fs::read(&i).is_ok_and(|d| d.windows(4).take(1000).any(|w| w == b"<svg"));
        let named = to.join(if svg { "icone.svg" } else { "icone.png" });
        out.icon = fs::copy(i, &named).ok().map(|_| named);
    }
    out
}

/// Ícone perto de um programa que veio numa pasta: com o nome dele, ou um dos nomes de costume.
fn near(file: &Path) -> Option<PathBuf> {
    let dir = own_folder(file)?;
    let stem = file.file_stem()?.to_str()?.to_lowercase();
    let names = [stem.as_str(), "icon", "logo", "code", "app", "default128"];
    let (mut todo, mut seen, mut best) = (vec![(dir, 0)], 0, None::<(usize, u64, PathBuf)>);
    while let Some((d, depth)) = todo.pop() {
        for f in fs::read_dir(d).into_iter().flatten().flatten() {
            seen += 1;
            if seen > 5000 {
                return best.map(|b| b.2);
            }
            let (Ok(kind), path) = (f.file_type(), f.path()) else { continue };
            if kind.is_dir() && depth < 5 && f.file_name() != "node_modules" {
                todo.push((path, depth + 1));
                continue;
            }
            let good = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e == "png" || e == "svg");
            let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_lowercase();
            let Some(rank) = names.iter().position(|n| *n == name).filter(|_| good && kind.is_file()) else { continue };
            let size = f.metadata().map(|m| m.len()).unwrap_or(0);
            if size < 4_000_000 && best.as_ref().is_none_or(|b| (rank, std::cmp::Reverse(size)) < (b.0, std::cmp::Reverse(b.1))) {
                best = Some((rank, size, path));
            }
        }
    }
    best.map(|b| b.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_matching_prefix_is_not_the_same_program() {
        let dir = std::env::temp_dir().join(format!("windos-mark-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a");
        let b = dir.join("b");
        let mut one = vec![0; (1 << 20) + 2];
        fs::write(&a, &one).unwrap();
        one[1 << 20] = 1;
        fs::write(&b, &one).unwrap();
        assert_ne!(mark(&a).unwrap(), mark(&b).unwrap());
        assert!(!valid_mark("../../source"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn escapa_o_caminho() {
        assert_eq!(quoted("/a b/50% $x\"`\\.AppImage"), "\"/a b/50%% \\$x\\\"\\`\\\\.AppImage\"");
    }

    #[test]
    fn disco_desligado_nao_e_arquivo_apagado() {
        assert!(unplugged(Path::new("/run/media/alguem/DISCO-QUE-NAO-EXISTE/a.AppImage")));
        assert!(!unplugged(&std::env::temp_dir().join("apagado.AppImage")));
    }
}
