//! Abre um programa de Windows pelo umu e pelo Proton, fechado na pasta dele.
//!
//! São duas caixas, uma dentro da outra. A de fora (bubblewrap) é nossa e decide o que existe para o programa: uma lista
//! do que entra, e não do que sai. A de dentro (pressure-vessel, da Valve) dá as bibliotecas que o Proton espera.
//! Fora da pasta dele, o que entra é só para leitura.

use crate::library::{Program, Settings};
use crate::share;
use crate::proton::{self, Installed};
use gtk::gio::prelude::*;
use gtk::{gio, glib};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

/// Nossa cópia do umu, com dois remendos: empacotar.sh diz quais.
fn umu() -> PathBuf {
    std::env::var_os("WINDOS_UMU").map_or("/usr/share/windos-windows".into(), PathBuf::from)
}

/// O que passa do ambiente da pessoa. O resto fica de fora: ali podem estar senhas e endereços de outros serviços.
const KEEP: [&str; 8] =
    ["USER", "LANG", "LANGUAGE", "DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE", "XDG_RUNTIME_DIR", "WAYLAND_DISPLAY"];
const KEEP_START: [&str; 7] = ["LC_", "PROTON_", "DXVK_", "VKD3D_", "WINE", "MANGOHUD", "RADV_"];

struct Args(Vec<OsString>);

impl Args {
    fn add(&mut self, all: &[&dyn AsRef<OsStr>]) {
        self.0.extend(all.iter().map(|a| a.as_ref().to_os_string()));
    }

    fn read(&mut self, path: impl AsRef<Path>) {
        self.add(&[&"--ro-bind-try", &path.as_ref(), &path.as_ref()]);
    }

    fn write(&mut self, path: impl AsRef<Path>) {
        self.add(&[&"--bind-try", &path.as_ref(), &path.as_ref()]);
    }

    fn device(&mut self, path: impl AsRef<Path>) {
        self.add(&[&"--dev-bind-try", &path.as_ref(), &path.as_ref()]);
    }

    fn set(&mut self, key: &str, value: impl AsRef<OsStr>) {
        self.add(&[&"--setenv", &key, &value]);
    }
}

/// O nome que as janelas dele têm, para a dock juntar com o atalho certo.
pub fn window_class(id: &str) -> String {
    format!("steam_app_{}", id.replace('-', "_"))
}

/// `target` é um caminho do Windows, um arquivo do computador ou um comando do próprio Wine, como `msiexec`.
fn command(p: &Program, proton: &Installed, target: &str, args: &[OsString]) -> Command {
    let home = glib::home_dir();
    let shared = share::umu();
    let run = glib::user_runtime_dir();
    let mut b = Args(Vec::new());
    b.add(&[&"--unshare-user", &"--unshare-pid", &"--unshare-ipc", &"--unshare-uts", &"--unshare-cgroup-try"]);
    b.add(&[&"--die-with-parent", &"--new-session", &"--clearenv"]);

    // O sistema, sem escrita.
    b.read("/usr");
    for dir in ["bin", "sbin", "lib", "lib32", "lib64"] {
        let path = Path::new("/").join(dir);
        match fs::read_link(&path) {
            Ok(to) => b.add(&[&"--symlink", &to, &path]),
            Err(_) => b.read(&path),
        }
    }
    for path in ["/etc", "/sys", "/run/udev", "/run/systemd/resolve", "/var/cache/fontconfig"] {
        b.read(path);
    }
    b.add(&[&"--proc", &"/proc", &"--dev", &"/dev", &"--tmpfs", &"/tmp", &"--tmpfs", &"/var/tmp"]);

    // Vídeo, controles e a sincronização do kernel para jogos.
    b.device("/dev/dri");
    b.device("/dev/input");
    b.device("/dev/ntsync");
    for d in fs::read_dir("/dev").into_iter().flatten().flatten() {
        let name = d.file_name();
        if ["hidraw", "nvidia"].iter().any(|s| name.to_string_lossy().starts_with(s)) {
            b.device(d.path());
        }
    }

    // Janelas e som. O barramento da sessão fica de fora: por ele daria para mandar o sistema abrir qualquer coisa.
    b.add(&[&"--perms", &"0700", &"--tmpfs", &run]);
    if let Some(w) = std::env::var_os("WAYLAND_DISPLAY") {
        b.read(run.join(w));
    }
    b.read(run.join("pulse/native"));
    if let Some(n) = std::env::var("DISPLAY").ok().and_then(|d| d.strip_prefix(':')?.split('.').next()?.parse::<u32>().ok()) {
        b.read(format!("/tmp/.X11-unix/X{n}"));
    }
    if let Some(x) = std::env::var_os("XAUTHORITY") {
        b.read(&x);
        b.set("XAUTHORITY", x);
    }

    // A pasta pessoal começa vazia.
    b.add(&[&"--tmpfs", &home]);
    if p.files {
        // Sem o que é oculto: ali ficam senhas do navegador e chaves, que não são "meus arquivos".
        for d in fs::read_dir(&home).into_iter().flatten().flatten() {
            if !d.file_name().to_string_lossy().starts_with('.') && d.file_type().is_ok_and(|t| !t.is_symlink()) {
                b.write(d.path());
            }
        }
        for dir in ["/media", "/run/media", "/mnt"] {
            b.write(dir);
        }
    }
    let prefix = p.prefix();
    b.write(&prefix);
    p.folders.iter().for_each(|f| b.write(f));
    // O pressure-vessel monta cada execução com ligações para o Runtime, e elas só existem dentro da mesma montagem.
    // Para o programa, tudo isto é só leitura: ver PRESSURE_VESSEL_FILESYSTEMS_RO.
    b.write(&shared);
    b.read(&proton.path);
    b.add(&[&"--ro-bind", &umu(), &"/opt/umu"]);
    // O msiexec recebe o arquivo como "Z:\...".
    if let Some(file) = msi_source(target, args) { b.read(file); }
    let host = Path::new(target);
    if host.is_absolute() && !p.folders.iter().any(|f| host.starts_with(f)) {
        beside(host).iter().for_each(|f| b.read(f));
    }

    for (key, value) in std::env::vars_os() {
        let name = key.to_string_lossy().into_owned();
        if KEEP.contains(&name.as_str()) || KEEP_START.iter().any(|s| name.starts_with(s)) {
            b.set(&name, value);
        }
    }
    b.set("HOME", &home);
    b.set("PATH", "/usr/bin:/bin");
    b.set("PYTHONPATH", "/opt/umu");
    b.set("PYTHONDONTWRITEBYTECODE", "1");
    b.set("GAMEID", format!("umu-{}", p.id.replace('-', "_")));
    b.set("WINEPREFIX", &prefix);
    b.set("PROTONPATH", &proton.path);
    b.set("UMU_FOLDERS_PATH", glib::user_data_dir());
    // Quem procura versão nova é o atualizador, quando a pessoa manda.
    b.set("UMU_RUNTIME_UPDATE", "0");
    b.set("PROTONFIXES_DISABLE_UPSCALERS", "1");
    b.set("PRESSURE_VESSEL_VARIABLE_DIR", shared.join("var"));
    let mut fixed = shared.into_os_string();
    fixed.push(":");
    fixed.push(&proton.path);
    b.set("PRESSURE_VESSEL_FILESYSTEMS_RO", fixed);
    // Programas de 32 bits sem precisar das bibliotecas de 32 bits do sistema.
    if !Path::new("/usr/lib/i386-linux-gnu/libvulkan.so.1").exists() {
        b.set("PROTON_USE_WOW64", "1");
    }
    b.add(&[&"--chdir", &if host.is_absolute() { host.parent().unwrap_or(&prefix) } else { prefix.as_path() }]);
    b.add(&[&"--", &"/usr/bin/python3", &"-m", &"umu", &target]);
    b.0.extend(args.iter().cloned());
    let mut c = Command::new("bwrap");
    c.args(b.0);
    c
}

/// Só o instalador MSI que a pessoa abriu pode apontar para Z:. Um atalho criado
/// dentro do Windows não pode usar argumentos para pedir a montagem de arquivos do host.
fn msi_source(target: &str, args: &[OsString]) -> Option<PathBuf> {
    if target != "msiexec" || args.len() != 2 || args[0] != "/i" { return None; }
    let file = PathBuf::from(args[1].to_str()?.strip_prefix("Z:")?.replace('\\', "/"));
    (file.is_absolute() && file.extension().is_some_and(|e| e.eq_ignore_ascii_case("msi"))).then_some(file)
}

/// O arquivo e os que fazem parte dele: um instalador pode vir em pedaços, "setup.exe" e "setup-1.bin".
fn beside(file: &Path) -> Vec<PathBuf> {
    let mut out = vec![file.to_path_buf()];
    let (Some(dir), Some(stem)) = (file.parent(), file.file_stem().and_then(|s| s.to_str())) else { return out };
    if stem.len() < 4 {
        return out;
    }
    let near = fs::read_dir(dir).into_iter().flatten().flatten().map(|d| d.path());
    out.extend(near.filter(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        p != file && p.is_file() && name.strip_prefix(stem).is_some_and(|r| r.starts_with(['-', '.', '_'])) && name.ends_with(".bin")
    }));
    out
}

/// Pastas onde se guarda de tudo. Um programa que está solto em uma delas não ganha a pasta inteira.
pub fn is_common(dir: &Path) -> bool {
    use glib::UserDirectory as U;
    let home = glib::home_dir();
    let known = [U::Downloads, U::Desktop, U::Documents, U::Pictures, U::Videos, U::Music, U::PublicShare, U::Templates];
    let shared = ["/", "/tmp", "/home", "/mnt", "/media", "/run", "/opt", "/usr", "/var", "/etc"];
    home.starts_with(dir)
        || known.into_iter().filter_map(glib::user_special_dir).any(|d| d == dir)
        || shared.iter().any(|s| dir == Path::new(s))
        // A raiz de um pendrive.
        || (dir.starts_with("/media") || dir.starts_with("/run/media") || dir.starts_with("/mnt")) && dir.components().count() <= 5 && is_mount(dir)
}

fn is_mount(dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let device = |p: &Path| fs::metadata(p).map(|m| m.dev()).ok();
    dir.parent().is_none_or(|up| device(up) != device(dir))
}

/// Marca uma versão do Proton como em uso, para o atualizador não a apagar. Solta quando o programa fecha.
fn hold(proton: &Installed) -> io::Result<File> {
    let f = File::open(proton.path.join("toolmanifest.vdf"))?;
    // Seguro: o descritor é válido enquanto `f` existir.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } != 0 { return Err(io::Error::last_os_error()); }
    Ok(f)
}

/// Tenta a posse exclusiva: falha se algum programa estiver usando esta versão.
pub fn is_free(proton: &Installed) -> bool {
    File::open(proton.path.join("toolmanifest.vdf")).is_ok_and(|f| unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0)
}

/// Pede ao GameMode o desempenho máximo enquanto este processo existir. Sem o GameMode, nada acontece.
fn gamemode(on: bool) {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else { return };
    let name = "com.feralinteractive.GameMode";
    let done = bus.call_sync(
        Some(name),
        "/com/feralinteractive/GameMode",
        name,
        if on { "RegisterGame" } else { "UnregisterGame" },
        Some(&(std::process::id() as i32,).to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        5000,
        gio::Cancellable::NONE,
    );
    if let Err(e) = done {
        eprintln!("windos-windows: GameMode: {e}");
    }
}

#[derive(Debug)]
pub enum Trouble {
    NoProton,
    Start(io::Error),
}

/// Executa e espera fechar. Chame fora da thread da interface.
pub fn wait(p: &Program, target: &str, args: &[OsString]) -> Result<ExitStatus, Trouble> {
    let settings = Settings::load();
    let family = p.proton.unwrap_or(settings.proton);
    let proton = proton::current(family, &settings).or_else(|| proton::current(settings.proton, &settings)).ok_or(Trouble::NoProton)?;
    if !p.folder().exists() {
        fs::create_dir_all(p.folder().parent().ok_or_else(|| Trouble::Start(io::Error::other("pasta inesperada")))?).map_err(Trouble::Start)?;
        fs::create_dir(p.folder()).map_err(Trouble::Start)?;
        File::create(p.folder().join(".windos-installing")).map_err(Trouble::Start)?;
    }
    fs::create_dir_all(p.prefix()).map_err(Trouble::Start)?;
    fs::create_dir_all(share::umu().join("var")).map_err(Trouble::Start)?;
    let _using = hold(&proton).map_err(Trouble::Start)?;
    let log = File::create(p.folder().join("ultima-vez.log")).map_err(Trouble::Start)?;
    let mut c = command(p, &proton, target, args);
    c.stdin(std::process::Stdio::null());
    c.stdout(log.try_clone().map_err(Trouble::Start)?).stderr(log);
    let mut child = c.spawn().map_err(Trouble::Start)?;
    if settings.gamemode {
        gamemode(true);
    }
    let end = child.wait().map_err(Trouble::Start);
    if settings.gamemode {
        gamemode(false);
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_leva_os_pedacos_do_instalador() {
        let dir = std::env::temp_dir().join(format!("windos-run-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for n in ["setup_jogo.exe", "setup_jogo-1.bin", "setup_jogo.txt", "banco.bin", "setup_jogos-1.bin"] {
            fs::write(dir.join(n), "").unwrap();
        }
        let got: Vec<PathBuf> = beside(&dir.join("setup_jogo.exe"));
        assert_eq!(got, [dir.join("setup_jogo.exe"), dir.join("setup_jogo-1.bin")]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_explicit_msi_can_bind_host_argument() {
        let args = [OsString::from("/i"), OsString::from("Z:\\home\\ana\\file.msi")];
        assert!(msi_source("msiexec", &args).is_some());
        assert!(msi_source("C:\\app.exe", &args).is_none());
        assert!(msi_source("msiexec", &[OsString::from("/i"), OsString::from("Z:\\etc\\passwd")]).is_none());
    }

    #[test]
    fn pastas_de_uso_geral() {
        assert!(is_common(&glib::home_dir()) && is_common(Path::new("/")) && is_common(Path::new("/tmp")));
        assert!(!is_common(&glib::home_dir().join("Jogos/Meu Jogo")));
    }
}
