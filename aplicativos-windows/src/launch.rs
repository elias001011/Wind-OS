//! Abre um programa de Linux e fica de olho no começo: se ele não abrir, a pessoa fica sabendo por quê.

use wind_ui::tf;
use crate::elf::{self, Info, Kind};
use crate::menu;
use crate::pe::plain;
use wind_ui::i18n::tr;
use gtk::glib;
use std::ffi::{CString, OsStr};
use std::fs;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Como o começo terminou.
#[derive(Debug, PartialEq)]
pub enum End {
    /// Está aberto, ou fechou sem reclamar.
    Fine,
    /// Só escreveu e fechou: é um programa de terminal.
    Text,
    Failed(String),
}

/// A resposta da pessoa fica no próprio arquivo, e vai junto quando ele muda de pasta.
const MARK: &str = "user.wind.abrir";

fn c(text: &OsStr) -> CString {
    CString::new(text.as_bytes()).unwrap_or_default()
}

/// Como abrir um arquivo que a pessoa já liberou: "janela", "terminal" ou "aberto", quando ele já ficou aberto uma vez.
pub fn allowed(file: &Path) -> Option<String> {
    let mut d = [0u8; 128];
    let n = unsafe { libc::getxattr(c(file.as_os_str()).as_ptr(), c(MARK.as_ref()).as_ptr(), d.as_mut_ptr().cast(), d.len()) };
    if n <= 0 { return None; }
    let text = String::from_utf8_lossy(&d[..n as usize]);
    let (mode, digest) = text.split_once(':').unwrap_or((&text, ""));
    if !matches!(mode, "janela" | "terminal" | "aberto") { return None; }
    if elf::read(file).is_some_and(|i| i.kind == Kind::Script)
        && menu::mark(file).ok().as_deref() != Some(digest) { return None; }
    Some(mode.into())
}

fn remember(file: &Path, v: &str) {
    // Scripts alterados pedem autorização novamente. Um disco que não guarda isto só faz a pergunta voltar.
    let value = if elf::read(file).is_some_and(|i| i.kind == Kind::Script) {
        let Ok(mark) = menu::mark(file) else { return };
        // Não aproveita a execução de uma versão antiga para autorizar uma nova.
        if v == "aberto" && allowed(file).is_none() { return; }
        format!("{v}:{mark}")
    } else { v.into() };
    unsafe { libc::setxattr(c(file.as_os_str()).as_ptr(), c(MARK.as_ref()).as_ptr(), value.as_ptr().cast(), value.len(), 0) };
}


pub fn executable(file: &Path) -> bool {
    unsafe { libc::access(c(file.as_os_str()).as_ptr(), libc::X_OK) == 0 }
}

/// Dá a permissão de execução, o mesmo que `chmod +x`.
pub fn allow(file: &Path, terminal: bool) -> Result<(), String> {
    let mut v: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c(file.as_os_str()).as_ptr(), &mut v) } == 0 && v.f_flag & libc::ST_NOEXEC != 0 {
        return Err(tr("Este disco não deixa abrir programas. Copie o arquivo para a sua pasta pessoal e abra de lá.").into());
    }
    if !executable(file) {
        let mode = fs::metadata(file).map_err(|e| e.to_string())?.permissions().mode();
        // Executa quem já podia ler.
        let done = fs::set_permissions(file, fs::Permissions::from_mode(mode | 0o100 | (mode & 0o444) >> 2));
        match done {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Err(tr("O arquivo é de outro usuário. Copie para a sua pasta pessoal e abra de lá.").into()),
            Err(e) if e.kind() == io::ErrorKind::ReadOnlyFilesystem => return Err(tr("Este disco é só para leitura. Copie o arquivo para a sua pasta pessoal e abra de lá.").into()),
            _ => {}
        }
        if !executable(file) {
            return Err(tr("Este disco não guarda a permissão. Copie o arquivo para a sua pasta pessoal e abra de lá.").into());
        }
    }
    remember(file, if terminal { "terminal" } else { "janela" });
    Ok(())
}

/// O download terminou? Vê se o arquivo tem todo o tamanho que ele mesmo diz ter.
pub fn complete(file: &Path, info: &Info) -> bool {
    use std::io::{Seek, SeekFrom};
    let Ok(size) = fs::metadata(file).map(|m| m.len()) else { return false };
    if info.kind == Kind::Script {
        return true;
    }
    if size < info.offset {
        return false;
    }
    let mut head = [0u8; 48];
    let read = fs::File::open(file).and_then(|mut f| f.seek(SeekFrom::Start(info.offset)).and_then(|_| f.read(&mut head)));
    match read {
        // O tamanho escrito no sistema de arquivos de dentro do AppImage.
        Ok(48) if info.kind == Kind::AppImage && head.starts_with(b"hsqs") => {
            let used = u64::from_le_bytes(head[40..48].try_into().unwrap_or_default());
            size >= info.offset.saturating_add(used)
        }
        Ok(0) if info.kind == Kind::AppImage => false,
        _ => true,
    }
}

/// Executa e espera alguns segundos. Se o programa continuar aberto, este processo vira um `cat`, que só recebe o que
/// ele escreve: não sobra nada nosso na memória.
pub fn start(file: &Path) -> End {
    let Some(info) = elf::read(file) else { return End::Failed(tr("Este arquivo não é um programa de Linux.").into()) };
    let first = follow(Command::new(file), file, &info);
    match first {
        // O sistema não tem a peça que monta os AppImages antigos: abre uma vez no cache e usa dali.
        End::Failed(why) if info.kind == Kind::AppImage && why == FUSE => match unpacked(file, &info) {
            Ok(dir) => {
                let mut c = Command::new(dir.join("AppRun"));
                c.env("APPDIR", &dir).env("APPIMAGE", file).env("ARGV0", file);
                follow(c, file, &info)
            }
            Err(e) => End::Failed(e),
        },
        other => other,
    }
}

const FUSE: &str = "fuse";

fn follow(mut c: Command, file: &Path, info: &Info) -> End {
    let Ok((mut out, input)) = io::pipe() else { return End::Failed(tr("O computador está sem memória livre.").into()) };
    let Ok(other) = input.try_clone() else { return End::Failed(tr("O computador está sem memória livre.").into()) };
    c.current_dir(file.parent().filter(|_| !crate::run::is_common(file.parent().unwrap_or(file))).unwrap_or(&glib::home_dir()));
    c.stdin(Stdio::null()).stdout(input).stderr(other);
    // Fechar esta janela, ou o terminal de onde veio, não fecha o programa.
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        })
    };
    let mut child = match c.spawn() {
        Ok(c) => c,
        Err(e) => return End::Failed(refused(&e, file)),
    };
    drop(c);
    unsafe { libc::fcntl(out.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
    let (begin, mut said, mut d) = (Instant::now(), Vec::new(), [0u8; 4096]);
    let mut status = None;
    while begin.elapsed() < Duration::from_secs(4) {
        while let Ok(n @ 1..) = out.read(&mut d) {
            if said.len() < 1 << 16 {
                said.extend_from_slice(&d[..n]);
            }
        }
        if status.is_some() {
            break;
        }
        status = child.try_wait().ok().flatten();
        if status.is_none() {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    let said = String::from_utf8_lossy(&said).into_owned();
    let Some(status) = status else {
        // Daqui em diante, fechar rápido é normal, como quando ele já está aberto e só mostra a janela que existe.
        remember(file, "aberto");
        unsafe { libc::fcntl(out.as_raw_fd(), libc::F_SETFL, 0) };
        let e = Command::new("cat").stdin(out).stdout(Stdio::null()).stderr(Stdio::null()).exec();
        eprintln!("windos-windows: {e}");
        return End::Fine;
    };
    if status.success() {
        let quiet = said.trim().is_empty() || info.kind != Kind::Program || allowed(file).as_deref() == Some("aberto");
        return if quiet { End::Fine } else { End::Text };
    }
    End::Failed(explain(&said, status.signal(), info))
}

fn refused(e: &io::Error, file: &Path) -> String {
    match e.raw_os_error() {
        Some(libc::EACCES) => tr("Este disco não deixa abrir programas. Copie o arquivo para a sua pasta pessoal e abra de lá.").into(),
        Some(libc::ENOEXEC) => tr("O arquivo está incompleto ou não é para este computador. Baixe de novo.").into(),
        // O arquivo existe: o que falta é quem o abre.
        Some(libc::ENOENT) if file.exists() => {
            let first = fs::read(file).ok().and_then(|d| d.split(|b| *b == b'\n').next().map(|l| String::from_utf8_lossy(l).into_owned()));
            match first.as_deref().and_then(|l| l.strip_prefix("#!")) {
                Some(l) if l.ends_with('\r') => tr("Ele foi salvo no formato do Windows e o Linux não o entende assim. Baixe a versão para Linux.").into(),
                Some(l) => tf!("Ele precisa do {}, que não está instalado.", plain(l.trim().rsplit('/').next().unwrap_or(l))),
                None => tr("Ele foi feito para outro tipo de Linux, talvez de 32 bits, e faltam as peças para abrir aqui.").into(),
            }
        }
        Some(libc::ENOENT) => tr("O arquivo não está mais lá.").into(),
        _ => e.to_string(),
    }
}

/// O motivo mais provável, em palavras simples, pelo que o programa escreveu antes de fechar.
fn explain(said: &str, signal: Option<i32>, info: &Info) -> String {
    let low = said.to_lowercase();
    if info.kind == Kind::AppImage && ["libfuse.so.2", "fusermount", "cannot mount appimage", "require fuse"].iter().any(|w| low.contains(w)) {
        return FUSE.into();
    }
    if let Some(rest) = said.split("error while loading shared libraries: ").nth(1) {
        let name = rest.split([':', ' ', '\n']).next().unwrap_or_default();
        return tf!("Falta no sistema uma peça que ele usa, a {}. Veja se há uma versão dele na loja.", plain(name));
    }
    if low.contains("glibc_") && low.contains("not found") {
        return tr("Ele foi feito para um Linux mais novo que este. Procure uma versão mais antiga dele.").into();
    }
    if low.contains("cannot open display") || low.contains("could not connect to display") {
        return tr("Ele não encontrou a tela. Saia da sessão, entre de novo e tente outra vez.").into();
    }
    if signal.is_some() {
        return tr("Ele parou com um defeito logo ao abrir. Baixe de novo ou procure uma versão mais nova.").into();
    }
    // A última linha costuma ser o erro.
    match said.lines().map(plain).rfind(|l| !l.trim().is_empty()) {
        Some(l) => tf!("Ele fechou logo depois de abrir, com este recado: {}", l.chars().take(160).collect::<String>()),
        None => tr("Ele fechou logo depois de abrir, sem dizer o motivo.").into(),
    }
}

fn unpacked(file: &Path, info: &Info) -> Result<PathBuf, String> {
    let to = menu::opened(&menu::mark(file).map_err(|e| e.to_string())?);
    if to.join("AppRun").exists() {
        return Ok(to);
    }
    let new = to.with_extension("novo");
    let _ = crate::library::remove_tree(&new);
    fs::create_dir_all(to.parent().unwrap_or(&to)).map_err(|e| e.to_string())?;
    let done = Command::new("unsquashfs")
        .args(["-quiet", "-no-progress", "-no-xattrs", "-offset", &info.offset.to_string(), "-dest"])
        .args([&new, file])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status();
    if !done.is_ok_and(|s| s.success()) || !new.join("AppRun").exists() {
        let _ = crate::library::remove_tree(&new);
        return Err(tr("Este AppImage é antigo e não consegui abri-lo. Veja se há uma versão mais nova, ou na loja.").into());
    }
    fs::rename(&new, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

/// Abre no terminal, que fica aberto no fim para dar tempo de ler.
pub fn terminal(file: &Path) -> Result<(), String> {
    let known: [(&str, &[&str]); 6] = [
        ("xdg-terminal-exec", &[]),
        ("ptyxis", &["--new-window", "--"]),
        ("gnome-terminal", &["--"]),
        ("konsole", &["-e"]),
        ("foot", &[]),
        ("x-terminal-emulator", &["-e"]),
    ];
    let Some((name, args)) = known.into_iter().find(|(n, _)| glib::find_program_in_path(n).is_some()) else {
        return Err(tr("Não há um terminal instalado. Instale um pela loja.").into());
    };
    // Os textos entram como argumentos, nunca dentro do comando.
    let script = "cd \"$2\"; \"$1\"; echo; read -r -p \"$3\" _";
    let end = tr("Terminou. Aperte Enter para fechar.");
    Command::new(name)
        .args(args)
        .args(["bash", "-c", script, "bash"])
        .args([file, file.parent().unwrap_or(Path::new("/"))])
        .arg(end)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: Info = Info { kind: Kind::AppImage, foreign: None, offset: 0 };
    const ELF: Info = Info { kind: Kind::Program, foreign: None, offset: 0 };

    #[test]
    fn explica_em_palavras_simples() {
        assert_eq!(explain("dlopen(): error loading libfuse.so.2\n\nAppImages require FUSE to run.", None, &APP), FUSE);
        let t = explain("./x: error while loading shared libraries: libssl.so.1.1: cannot open shared object file", None, &ELF);
        assert!(t.contains("libssl.so.1.1") && !t.contains("cannot open"));
        assert!(explain("um\ndois\n\n", None, &ELF).ends_with("dois"));
    }
}
