//! A cópia. Nunca passa por cima do que já existe, e pode parar e continuar depois.

use super::volume::{Content, Entry, Id, Trouble, Volume};
use super::{Account, Choice, Fate, Folder, Found, Kind, fate, favorites, target};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Seek, SeekFrom, Write};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// Por que um arquivo ficou para trás.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Away,
    Encrypted,
    Unsupported,
    /// Atalho para outro lugar do disco: o que ele aponta não é seguido.
    Link,
    /// Pasta de chaves ou senhas.
    Secret,
    /// O disco de origem não conseguiu ler.
    Read,
    /// Não deu para gravar aqui.
    Write,
}

impl From<Trouble> for Why {
    fn from(t: Trouble) -> Self {
        match t {
            Trouble::Encrypted => Why::Encrypted,
            Trouble::Unsupported => Why::Unsupported,
            Trouble::Away => Why::Away,
            Trouble::Disk | Trouble::Damaged => Why::Read,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Missed {
    pub path: String,
    pub why: Why,
}

#[derive(Debug, Default)]
pub struct Report {
    pub files: u64,
    pub bytes: u64,
    /// Já estavam aqui, iguais, de uma cópia anterior.
    pub same: u64,
    pub missed: Vec<Missed>,
    pub stopped: bool,
    /// Acabou o espaço.
    pub full: bool,
    pub wallpaper: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Progress {
    pub bytes: u64,
    pub name: String,
}

/// Folga que a cópia nunca usa: um disco cheio até o fim atrapalha o sistema.
const SPARE: u64 = 2_000_000_000;

/// Quanto cabe em `dir`, já com a folga.
pub fn room(dir: &Path) -> u64 {
    #[cfg(debug_assertions)]
    if crate::example::on() {
        return 180_000_000_000;
    }
    let mut at = dir;
    while !at.exists() {
        let Some(up) = at.parent() else { return 0 };
        at = up;
    }
    crate::system::space(at).map_or(0, |(free, _)| free.saturating_sub(SPARE))
}

struct Work<'a> {
    volume: &'a dyn Volume,
    /// De que sistema vem, para o nome do que já existir aqui.
    system: &'a str,
    stop: &'a AtomicBool,
    tell: &'a dyn Fn(Progress),
    told: Instant,
    buffer: Vec<u8>,
    /// Pastas já copiadas: um disco com defeito pode ter uma dentro dela mesma.
    seen: HashSet<Id>,
    report: Report,
}

/// Nunca abre uma sobra ou um arquivo que já existia no destino.
pub(super) fn temporary(dir: &Path) -> std::io::Result<(PathBuf, File)> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(".trazendo-{}-{n}.parcial", std::process::id()));
        match fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Não desce por links simbólicos que já estão no destino.
pub(super) fn directory(dir: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(dir) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {
            if let Some(parent) = dir.parent().filter(|p| !p.as_os_str().is_empty()) { directory(parent)?; }
            Ok(())
        }
        Ok(_) => Err(std::io::Error::other("destino não é uma pasta")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Some(parent) = dir.parent().filter(|p| !p.as_os_str().is_empty()) { directory(parent)?; }
            fs::create_dir(dir)
        }
        Err(e) => Err(e),
    }
}

/// A troca atômica não pode passar por cima de outro arquivo. O Linux também
/// oferece esta operação em filesystems que não aceitam hard links, como FAT.
pub(super) fn publish(part: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let from = std::ffi::CString::new(part.as_os_str().as_bytes())?;
    let dest = std::ffi::CString::new(to.as_os_str().as_bytes())?;
    let result = unsafe { libc::renameat2(libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, dest.as_ptr(), libc::RENAME_NOREPLACE) };
    if result == 0 { return Ok(()); }
    let error = std::io::Error::last_os_error();
    if matches!(error.raw_os_error(), Some(libc::ENOSYS | libc::EINVAL | libc::EOPNOTSUPP)) { fs::hard_link(part, to) } else { Err(error) }
}

pub fn run(found: &Found, choices: &[Choice], to: &dyn Fn(Kind) -> PathBuf, stop: &AtomicBool, tell: &dyn Fn(Progress)) -> Report {
    let mut report = Report::default();
    let mut buffer = vec![0; 4 << 20];
    let several = choices.len() > 1;
    for c in choices {
        let Some(account) = found.account(&c.account) else { continue };
        let volume = &*account.volume;
        let mut w = Work { volume, system: &account.system, stop, tell, told: Instant::now(), buffer, seen: HashSet::new(), report };
        for f in account.folders.iter().filter(|f| c.kinds.contains(&f.kind)) {
            let Some(id) = &f.id else { continue };
            let mut dir = to(f.kind);
            if several {
                dir.push(safe_name(&account.name));
            }
            w.folder(id, &dir, &label(account, f, several), &f.skip, 0);
        }
        if c.wallpaper && !w.over() && w.report.wallpaper.is_none() {
            w.report.wallpaper = account.wallpaper.as_ref().and_then(|i| wallpaper(volume, i, &to(Kind::Pictures)));
        }
        let over = w.over();
        (buffer, report) = (w.buffer, w.report);
        if over {
            break;
        }
    }
    if let Ok(d) = File::open(to(Kind::Documents)) {
        use std::os::fd::AsRawFd;
        // Seguro: só pede ao sistema que termine de gravar o que está na memória.
        unsafe { libc::syncfs(d.as_raw_fd()) };
    }
    report.stopped = stop.load(Ordering::Relaxed);
    report
}

fn label(a: &Account, f: &Folder, several: bool) -> String {
    let name = crate::steps::bring::kind_name(f.kind);
    if several { format!("{}/{name}", a.name) } else { name.to_string() }
}

/// O fundo de tela do Windows não tem extensão: o começo do arquivo diz o que ele é.
fn wallpaper(v: &dyn Volume, file: &Id, pictures: &Path) -> Option<PathBuf> {
    let b = v.small_file(file, 100 << 20).ok()?;
    let end = match b.get(..4)? {
        [0xff, 0xd8, 0xff, _] => "jpg",
        [0x89, b'P', b'N', b'G'] => "png",
        _ => return None,
    };
    directory(pictures).ok()?;
    if room(pictures) < b.len() as u64 { return None; }
    let name = pictures.join(format!("{}.{end}", wind_ui::i18n::tr("Papel de parede do Windows")));
    let (part, mut out) = temporary(pictures).ok()?;
    let result = (|| {
        out.write_all(&b).ok()?;
        let mut file = name.clone();
        for i in 1.. {
            if fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() && m.len() == b.len() as u64)
                && fs::read(&file).is_ok_and(|old| old == b) { return Some(file); }
            match publish(&part, &file) {
                Ok(()) => return Some(file),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => file = other_name(&name, "Windows", i),
                Err(_) => return None,
            }
        }
        None
    })();
    let _ = fs::remove_file(part);
    result
}

impl Work<'_> {
    fn over(&self) -> bool {
        self.report.full || self.stop.load(Ordering::Relaxed)
    }

    fn miss(&mut self, path: String, why: Why) {
        self.report.missed.push(Missed { path, why });
    }

    fn folder(&mut self, dir: &Id, to: &Path, label: &str, skip: &[Id], depth: u16) {
        if depth > 128 { return self.miss(format!("{label}/"), Why::Read); }
        if !self.seen.insert(dir.clone()) {
            return;
        }
        let mut all = match self.volume.list(dir) {
            Ok(a) => a,
            Err(t) => return self.miss(format!("{label}/"), t.into()),
        };
        all.sort_by_key(|e| (e.is_dir(), e.name.to_lowercase()));
        // A pasta só nasce quando há o que pôr nela, ou se já era vazia lá.
        if (all.is_empty() || all.iter().any(|e| !e.is_dir() && !e.away && fate(self.volume, e) == Fate::Bring && !skip.contains(&e.id)))
            && directory(to).is_err()
        {
            return self.miss(format!("{label}/"), Why::Write);
        }
        for e in all {
            if self.over() {
                return;
            }
            if skip.contains(&e.id) {
                continue;
            }
            let path = format!("{label}/{}", e.name);
            match fate(self.volume, &e) {
                Fate::Bring => {}
                Fate::Ignore => continue,
                Fate::Tell(why) => {
                    self.miss(path, why);
                    continue;
                }
            }
            if e.is_dir() {
                self.folder(&e.id, &to.join(safe_name(&e.name)), &path, skip, depth + 1);
            } else if let Err(why) = self.file(&e, to) {
                // Parar no meio não é defeito do arquivo.
                if !self.over() {
                    self.miss(path, why);
                }
            }
        }
    }

    fn file(&mut self, e: &Entry, dir: &Path) -> Result<(), Why> {
        let mut content = self.volume.open(&e.id)?;
        let (size, time) = (content.size(), system_time(content.modified()));
        // Nenhum arquivo de uma pessoa chega perto disto: é defeito do disco.
        if size > 1 << 42 {
            return Err(Why::Read);
        }
        directory(dir).map_err(|_| Why::Write)?;
        let name = dir.join(safe_name(&e.name));
        let mut to = name.clone();
        for i in 1.. {
            let Ok(old) = fs::symlink_metadata(&to) else { break };
            if old.is_file() && old.len() == size && old.modified().is_ok_and(|t| near(t, time)) && self.equal(&mut *content, &to, size)? {
                self.report.same += 1;
                self.advance(size, &e.name);
                return Ok(());
            }
            to = other_name(&name, self.system, i);
        }
        let (part, out) = temporary(dir).map_err(|_| Why::Write)?;
        let done = self.write(&mut *content, out, dir, time, &e.name).and_then(|_| publish(&part, &to).map_err(|_| Why::Write));
        let _ = fs::remove_file(&part);
        done.map(|_| self.report.files += 1)
    }

    /// Tamanho e data iguais não provam conteúdo igual. Confere o arquivo inteiro, permitindo cancelar.
    fn equal(&mut self, content: &mut dyn Content, here: &Path, size: u64) -> Result<bool, Why> {
        let Ok(old) = File::open(here) else { return Ok(false) };
        let spans = [(0, size)];
        for (mut at, end) in spans {
            while at < end {
                if self.over() { return Err(Why::Read); }
                let most = self.buffer.len().min((end - at) as usize);
                let n = content.read(at, &mut self.buffer[..most])?;
                let mut mine = vec![0; n];
                if n == 0 || old.read_exact_at(&mut mine, at).is_err() || mine != self.buffer[..n] {
                    return Ok(false);
                }
                at += n as u64;
            }
        }
        Ok(true)
    }

    fn write(&mut self, content: &mut dyn Content, mut out: File, dir: &Path, time: SystemTime, name: &str) -> Result<(), Why> {
        let before = self.report.bytes;
        let (mut at, size) = (0, content.size());
        while at < size {
            if self.over() {
                self.report.bytes = before;
                return Err(Why::Read);
            }
            let read = content.read(at, &mut self.buffer).and_then(|n| if n == 0 { Err(Trouble::Damaged) } else { Ok(n) });
            let n = read.inspect_err(|_| self.report.bytes = before)?;
            if self.buffer[..n].iter().any(|b| *b != 0) && room(dir) < n as u64 {
                self.report.full = true;
                self.report.bytes = before;
                return Err(Why::Write);
            }
            if let Err(e) = write_sparse(&mut out, &self.buffer[..n]) {
                self.report.full = e.kind() == std::io::ErrorKind::StorageFull || e.raw_os_error() == Some(libc::EDQUOT);
                self.report.bytes = before;
                return Err(Why::Write);
            }
            at += n as u64;
            self.advance(n as u64, name);
        }
        // Se o fim é de zeros, o tamanho ainda não chegou nele.
        out.set_len(size).map_err(|_| Why::Write)?;
        out.set_modified(time).map_err(|_| Why::Write)
    }

    /// Conta e avisa, sem encher a tela de avisos.
    fn advance(&mut self, bytes: u64, name: &str) {
        self.report.bytes += bytes;
        if self.told.elapsed() > Duration::from_millis(120) {
            self.told = Instant::now();
            (self.tell)(Progress { bytes: self.report.bytes, name: name.into() });
        }
    }
}

/// Grava pulando os trechos só de zeros, para um arquivo quase vazio, como o disco de uma máquina virtual, não ocupar aqui o
/// tamanho inteiro.
fn write_sparse(out: &mut File, b: &[u8]) -> std::io::Result<()> {
    for piece in b.chunks(64 * 1024) {
        if piece.iter().all(|b| *b == 0) {
            out.seek(SeekFrom::Current(piece.len() as i64))?;
        } else {
            out.write_all(piece)?;
        }
    }
    Ok(())
}

fn system_time((s, n): (i64, u32)) -> SystemTime {
    let d = Duration::new(s.unsigned_abs(), 0);
    let t = if s < 0 { SystemTime::UNIX_EPOCH.checked_sub(d) } else { SystemTime::UNIX_EPOCH.checked_add(d) };
    t.and_then(|t| t.checked_add(Duration::new(0, n))).unwrap_or(SystemTime::UNIX_EPOCH)
}

fn near(a: SystemTime, b: SystemTime) -> bool {
    a.duration_since(b).or(b.duration_since(a)).is_ok_and(|d| d < Duration::from_secs(1))
}

/// Um nome que o Linux aceita: sem barra, e com no máximo 255 bytes, cortado sem perder a extensão.
fn safe_name(name: &str) -> String {
    let name = name.replace(['/', '\0'], "_");
    if name.is_empty() || name == "." || name == ".." {
        return "_".into();
    }
    if name.len() <= 255 {
        return name;
    }
    let (stem, end) = match name.rfind('.') {
        Some(i) if name.len() - i <= 20 => name.split_at(i),
        _ => (&name[..], ""),
    };
    let mut cut = 255 - end.len();
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}{end}", &stem[..cut])
}

/// "foto.jpg" vira "foto (do Windows).jpg", e depois "foto (do Windows 2).jpg".
pub(super) fn other_name(path: &Path, system: &str, i: u32) -> PathBuf {
    let mark = tf!("do {}", safe_name(&system.chars().take(30).collect::<String>()));
    let mark = if i == 1 { format!(" ({mark})") } else { format!(" ({mark} {i})") };
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let end = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut end = &end[..];
    while mark.len() + end.len() >= 255 {
        end = &end[..end.char_indices().last().map_or(0, |(i, _)| i)];
    }
    let mut stem = &stem[..];
    while stem.len() + mark.len() + end.len() > 255 {
        stem = &stem[..stem.char_indices().last().map_or(0, |(i, _)| i)];
    }
    path.with_file_name(OsString::from(format!("{stem}{mark}{end}")))
}

// O que ficou pela metade, para continuar em outra hora.

fn state_file() -> PathBuf {
    let usual = || gtk::glib::home_dir().join(".local/state");
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(usual);
    base.join("windos/trazer.json")
}

pub fn remember(partition: &str, choices: &[Choice]) {
    let one = |c: &Choice| {
        let kinds: Vec<usize> = c.kinds.iter().filter_map(|k| Kind::ALL.iter().position(|a| a == k)).collect();
        json!({"conta": c.account, "pastas": kinds, "fundo": c.wallpaper, "navegadores": c.browsers})
    };
    let all = json!({"disco": partition, "escolhas": choices.iter().map(one).collect::<Vec<_>>()});
    let file = state_file();
    if let Some(parent) = file.parent()
        && directory(parent).is_ok()
        && let Ok((part, mut out)) = temporary(parent)
    {
        if out.write_all(all.to_string().as_bytes()).and_then(|_| out.sync_all()).is_ok() {
            let _ = fs::rename(&part, &file);
        }
        let _ = fs::remove_file(part);
    }
}

pub fn forget() {
    let _ = fs::remove_file(state_file());
}

/// O disco e as escolhas da cópia que parou.
pub fn unfinished() -> Option<(String, Vec<Choice>)> {
    let all: Value = serde_json::from_slice(&fs::read(state_file()).ok()?).ok()?;
    let one = |c: &Value| {
        Some(Choice {
            account: c["conta"].as_str()?.into(),
            kinds: c["pastas"].as_array()?.iter().filter_map(|n| Kind::ALL.get(n.as_u64()? as usize).copied()).collect(),
            wallpaper: c["fundo"].as_bool()?,
            browsers: c["navegadores"].as_array()?.iter().filter_map(|n| favorites::named(n.as_str()?)).collect(),
        })
    };
    let choices: Vec<Choice> = all["escolhas"].as_array()?.iter().filter_map(one).collect();
    (!choices.is_empty()).then(|| (all["disco"].as_str().unwrap_or_default().into(), choices))
}

/// Todas as pastas de destino, para conferir o espaço.
pub fn home_room() -> u64 {
    room(&target(Kind::Documents))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fit_on_linux() {
        assert_eq!(safe_name("ação.txt"), "ação.txt");
        assert_eq!((safe_name(".."), safe_name("a/b")), ("_".into(), "a_b".into()));
        let long = safe_name(&format!("{}.docx", "ç".repeat(250)));
        assert!(long.len() <= 255 && long.ends_with("ç.docx"));
        let other = other_name(Path::new(&format!("/x/{long}")), "Windows", 1);
        let other = other.file_name().unwrap().to_string_lossy();
        assert!(other.len() <= 255 && other.ends_with(" (do Windows).docx"), "{other}");
        assert_eq!(other_name(Path::new("/x/foto.jpg"), "Windows", 2), Path::new("/x/foto (do Windows 2).jpg"));
    }

    #[test]
    fn copy_never_clobbers_existing_destination() {
        let dir = std::env::temp_dir().join(format!("wind-copy-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join(".trazendo.parcial");
        fs::write(&old, "existing").unwrap();
        let (part, mut f) = temporary(&dir).unwrap();
        f.write_all(b"new").unwrap();
        assert!(publish(&part, &old).is_err());
        assert_eq!(fs::read(&old).unwrap(), b"existing");
        std::os::unix::fs::symlink(&dir, dir.join("link")).unwrap();
        assert!(directory(&dir.join("link/subdir")).is_err());
        assert!(other_name(Path::new(&format!("a.{}", "x".repeat(250))), "Windows", 1).file_name().unwrap().len() <= 255);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn times_match_within_a_second() {
        let t = system_time((1_700_000_000, 5));
        assert!(near(t, t + Duration::from_millis(900)) && !near(t, t + Duration::from_secs(2)));
        assert!(system_time((-5, 0)) < SystemTime::UNIX_EPOCH);
    }
}
