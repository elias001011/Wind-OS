//! Os discos de onde dá para trazer, pelo UDisks. Nada é montado: o UDisks entrega cada partição aberta só para leitura,
//! depois da senha de administrador, e ela se fecha sozinha com o app.

use gio_unix::prelude::*;
use gtk::{gio, glib};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::path::Path;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    Linux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    None,
    /// BitLocker, ou a "criptografia do dispositivo", que é a mesma coisa. Só o Windows abre.
    BitLocker,
    /// LUKS, com a senha que o outro Linux pede ao ligar.
    Password,
}

/// Um Windows, ou as partições de Linux de um mesmo disco.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub system: System,
    /// Não muda de uma vez para outra.
    pub id: String,
    pub size: u64,
    /// Marca e modelo do disco. Vazio quando ele não diz.
    pub model: String,
    pub lock: Lock,
    parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq)]
struct Part {
    /// Caminho do objeto no UDisks.
    path: String,
    locked: bool,
}

#[cfg(debug_assertions)]
impl Source {
    pub fn example(system: System, size: u64, model: &str, lock: Lock) -> Source {
        Source { system, id: format!("{system:?}{size}"), size, model: model.into(), lock, parts: Vec::new() }
    }
}

const SERVICE: &str = "org.freedesktop.UDisks2";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const ENCRYPTED: &str = "org.freedesktop.UDisks2.Encrypted";
/// Menor que isto não é o disco do Windows: são as partições de recuperação e de início.
const LEAST_WINDOWS: u64 = 16_000_000_000;
/// Menor que isto, em um Linux, é a partição de ligar ou a de troca.
const LEAST_LINUX: u64 = 4_000_000_000;

type Properties = HashMap<String, glib::Variant>;
type Objects = HashMap<glib::variant::ObjectPath, HashMap<String, Properties>>;

/// O que há neste computador além do sistema em uso. Vazio também quando não há UDisks.
pub async fn sources() -> Vec<Source> {
    let Ok(bus) = gio::bus_get_future(gio::BusType::System).await else { return Vec::new() };
    let ask = bus.call_future(
        Some(SERVICE),
        "/org/freedesktop/UDisks2",
        "org.freedesktop.DBus.ObjectManager",
        "GetManagedObjects",
        None,
        None,
        gio::DBusCallFlags::NONE,
        5000,
    );
    let all = ask.await.ok().and_then(|v| v.child_value(0).get::<Objects>()).unwrap_or_default();
    let read = |f: &str| std::fs::read_to_string(f).unwrap_or_default();
    let ours = ours(&read("/proc/self/mountinfo"), &read("/proc/swaps"));
    pick(&all, &|device| in_use(device, &ours, Path::new("/sys/class/block")))
}

/// O nome curto de um dispositivo: "/dev/mapper/raiz" é um atalho para "dm-0".
fn short(device: &str) -> String {
    let real = std::fs::canonicalize(device).unwrap_or_else(|_| device.into());
    real.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Os dispositivos do sistema em uso. O que a pessoa abriu pelo aplicativo Arquivos não conta.
fn ours(mounts: &str, swaps: &str) -> HashSet<String> {
    let mounted = mounts.lines().filter_map(|l| {
        let (left, right) = l.split_once(" - ")?;
        let at = left.split(' ').nth(4)?;
        let by_hand = ["/run/media/", "/media/", "/mnt/"].iter().any(|p| at.starts_with(p)) || at == "/mnt";
        right.split(' ').nth(1).filter(|d| !by_hand && d.starts_with("/dev/"))
    });
    mounted.chain(swaps.lines().filter_map(|l| l.split_whitespace().next()).filter(|d| d.starts_with("/dev/"))).map(short).collect()
}

/// Este dispositivo, ou algum que está dentro dele, é do sistema em uso?
fn in_use(device: &str, ours: &HashSet<String>, blocks: &Path) -> bool {
    let mut next = vec![short(device)];
    let mut seen = HashSet::new();
    while let Some(name) = next.pop() {
        if ours.contains(&name) {
            return true;
        }
        let inside = std::fs::read_dir(blocks.join(&name).join("holders")).into_iter().flatten().flatten();
        next.extend(inside.map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| seen.insert(n.clone())));
    }
    false
}

fn pick(all: &Objects, in_use: &dyn Fn(&str) -> bool) -> Vec<Source> {
    let text = |p: &Properties, k: &str| p.get(k).and_then(|v| v.get::<String>()).unwrap_or_default();
    let flag = |p: &Properties, k: &str| p.get(k).and_then(|v| v.get::<bool>()).unwrap_or(false);
    let number = |p: &Properties, k: &str| p.get(k).and_then(|v| v.get::<u64>()).unwrap_or(0);
    let object = |p: &Properties, k: &str| p.get(k).and_then(|v| v.get::<glib::variant::ObjectPath>());
    let mut out = Vec::new();
    let mut linux: BTreeMap<String, Source> = BTreeMap::new();
    let mut paths: Vec<_> = all.keys().collect();
    paths.sort_by_key(|p| p.as_str());
    for path in paths {
        let Some(block) = all[path].get(BLOCK) else { continue };
        let device = block.get("Device").and_then(|v| v.get::<Vec<u8>>()).unwrap_or_default();
        let device = String::from_utf8_lossy(&device).trim_end_matches('\0').to_string();
        // O que vive dentro de outra partição entra por ela.
        if device.starts_with("/dev/dm-") || device.starts_with("/dev/mapper/") {
            continue;
        }
        // Pendrive e disco externo ficam de fora: neles não há um sistema instalado.
        let drive_path = object(block, "Drive");
        let drive = drive_path.as_ref().and_then(|d| all.get(d)?.get("org.freedesktop.UDisks2.Drive"));
        if drive.is_some_and(|d| flag(d, "Removable") || text(d, "ConnectionBus") == "usb") {
            continue;
        }
        let model = drive.map(|d| format!("{} {}", text(d, "Vendor"), text(d, "Model")).trim().to_string()).unwrap_or_default();
        let (ty, size, id) = (text(block, "IdType"), number(block, "Size"), text(block, "IdUUID"));
        let part = |path: &str, locked| Part { path: path.into(), locked };
        match ty.as_str() {
            "ntfs" | "BitLocker" if size >= LEAST_WINDOWS => {
                let lock = if ty == "ntfs" { Lock::None } else { Lock::BitLocker };
                out.push(Source { system: System::Windows, id, size, model, lock, parts: vec![part(path.as_str(), false)] });
            }
            "ext4" | "ext3" | "ext2" | "btrfs" | "LVM2_member" | "crypto_LUKS" if size >= LEAST_LINUX && !in_use(&device) => {
                // Já aberta pela pessoa: não precisa da senha de novo.
                let open = all[path].get(ENCRYPTED).and_then(|e| object(e, "CleartextDevice")).filter(|p| p.as_str() != "/");
                let locked = ty == "crypto_LUKS" && open.is_none();
                let key = drive_path.as_ref().map_or(path.as_str(), |d| d.as_str()).to_string();
                let s = linux.entry(key).or_insert_with(|| Source {
                    system: System::Linux,
                    id: id.clone(),
                    size: 0,
                    model,
                    lock: Lock::None,
                    parts: Vec::new(),
                });
                s.size += size;
                if locked {
                    s.lock = Lock::Password;
                }
                s.parts.push(part(open.as_ref().map_or(path.as_str(), |o| o.as_str()), locked));
            }
            _ => {}
        }
    }
    out.extend(linux.into_values());
    // Primeiro o que abre direto, e o maior.
    out.sort_by_key(|s| (s.lock != Lock::None, s.system == System::Linux, std::cmp::Reverse(s.size)));
    out
}

#[derive(Debug, PartialEq)]
pub enum Refused {
    /// A pessoa fechou o pedido de senha de administrador.
    Password,
    /// A senha do disco não é essa.
    Wrong,
    Other,
}

/// Os discos que este app abriu com senha, para fechar no fim.
static UNLOCKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Abre as partições só para leitura. A senha de administrador é pedida pelo sistema. `password` é a do disco protegido.
pub async fn open(s: &Source, password: Option<&str>) -> Result<Vec<File>, Refused> {
    let bus = gio::bus_get_future(gio::BusType::System).await.map_err(|_| Refused::Other)?;
    let mut out = Vec::new();
    let mut refused = Refused::Other;
    // Primeiro as protegidas: se a senha do disco não for essa, nada mais é aberto.
    let (closed, clear): (Vec<_>, Vec<_>) = s.parts.iter().partition(|p| p.locked);
    for p in closed.into_iter().chain(clear) {
        let mut path = p.path.clone();
        if p.locked {
            let Some(password) = password else { continue };
            match unlock(&bus, &path, password).await {
                Ok(p) => path = p,
                Err(Refused::Other) => continue,
                Err(e) => return Err(e),
            }
        }
        match open_one(&bus, &path).await {
            Ok(f) => out.push(f),
            Err(Refused::Password) => return Err(Refused::Password),
            Err(e) => refused = e,
        }
    }
    if out.is_empty() { Err(refused) } else { Ok(out) }
}

/// A pessoa pode demorar para digitar a senha.
const PATIENCE: i32 = 600_000;

fn why(e: glib::Error) -> Refused {
    let name = gio::DBusError::remote_error(&e).unwrap_or_default().to_string();
    if name.contains("NotAuthorized") { Refused::Password } else { Refused::Other }
}

/// Abre um disco protegido, também só para leitura, e diz onde ele apareceu.
async fn unlock(bus: &gio::DBusConnection, path: &str, password: &str) -> Result<String, Refused> {
    // Uma tentativa anterior pode ter aberto o disco e parado na senha de administrador.
    let args = (ENCRYPTED, "CleartextDevice").to_variant();
    let ask =
        bus.call_future(Some(SERVICE), path, "org.freedesktop.DBus.Properties", "Get", Some(&args), None, gio::DBusCallFlags::NONE, 5000);
    let open = ask.await.ok().and_then(|v| v.child_value(0).as_variant()?.get::<glib::variant::ObjectPath>());
    if let Some(p) = open.filter(|p| p.as_str() != "/") {
        return Ok(p.as_str().into());
    }
    let options = glib::VariantDict::new(None);
    options.insert("read-only", true);
    let args = glib::Variant::tuple_from_iter([password.to_variant(), options.end()]);
    let flags = gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION;
    let ask = bus.call_future(Some(SERVICE), path, ENCRYPTED, "Unlock", Some(&args), None, flags, PATIENCE);
    let got = ask.await.map_err(|e| match why(e) {
        // O UDisks não separa a senha errada de outros defeitos, e ela é de longe o mais comum.
        Refused::Other => Refused::Wrong,
        e => e,
    })?;
    let clear = got.child_value(0).get::<glib::variant::ObjectPath>().ok_or(Refused::Other)?;
    UNLOCKED.lock().unwrap().push(path.into());
    Ok(clear.as_str().into())
}

async fn open_one(bus: &gio::DBusConnection, path: &str) -> Result<File, Refused> {
    let options = glib::VariantDict::new(None);
    let args = glib::Variant::tuple_from_iter(["r".to_variant(), options.end()]);
    let flags = gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION;
    let ask = bus.call_with_unix_fd_list_future(
        Some(SERVICE),
        path,
        BLOCK,
        "OpenDevice",
        Some(&args),
        None,
        flags,
        PATIENCE,
        None::<&gio::UnixFDList>,
    );
    let (_, list) = ask.await.map_err(why)?;
    let fd = list.and_then(|l| l.get(0).ok()).ok_or(Refused::Other)?;
    let file = File::from(fd);
    read_only(&file).then_some(file).ok_or(Refused::Other)
}

/// Fecha os discos protegidos que o app abriu. É a última coisa antes de sair.
pub fn close() {
    let all = std::mem::take(&mut *UNLOCKED.lock().unwrap());
    if all.is_empty() {
        return;
    }
    let Ok(bus) = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE) else { return };
    for path in all {
        let args = glib::Variant::tuple_from_iter([glib::VariantDict::new(None).end()]);
        let ask = bus.call_sync(
            Some(SERVICE),
            &path,
            ENCRYPTED,
            "Lock",
            Some(&args),
            None,
            gio::DBusCallFlags::NONE,
            5000,
            gio::Cancellable::NONE,
        );
        if let Err(e) = ask {
            eprintln!("boas-vindas: não consegui fechar um disco protegido: {e}");
        }
    }
}

/// Última garantia: se o disco tivesse vindo com permissão de escrita, nem seria usado.
fn read_only(f: &File) -> bool {
    use std::os::fd::AsRawFd;
    // Seguro: só pergunta como o arquivo foi aberto.
    let flags = unsafe { libc::fcntl(f.as_raw_fd(), libc::F_GETFL) };
    flags >= 0 && flags & libc::O_ACCMODE == libc::O_RDONLY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_writable_disk_is_refused() {
        let path = std::env::temp_dir().join("boas-vindas-leitura");
        assert!(!read_only(&File::create(&path).unwrap()));
        assert!(read_only(&File::open(&path).unwrap()));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn knows_the_disks_of_this_system() {
        let mounts = "29 1 259:2 / / rw,relatime shared:1 - ext4 /dev/zz-raiz rw\n30 29 0:31 / /mnt/x rw - btrfs /dev/zz-outro rw\n31 29 0:5 / /proc rw - proc proc rw\n";
        let ours = ours(mounts, "Filename Type\n/dev/zz-troca partition 1 0 -2\n");
        assert_eq!(ours, HashSet::from(["zz-raiz".to_string(), "zz-troca".to_string()]));
        // A raiz pode estar dois níveis para dentro: senha e, nela, um LVM.
        let blocks = std::env::temp_dir().join("boas-vindas-blocos");
        for d in ["zz-luks/holders/zz-lvm", "zz-lvm/holders/zz-raiz", "zz-livre/holders"] {
            std::fs::create_dir_all(blocks.join(d)).unwrap();
        }
        assert!(in_use("/dev/zz-luks", &ours, &blocks) && !in_use("/dev/zz-livre", &ours, &blocks));
        let _ = std::fs::remove_dir_all(blocks);
    }

    #[test]
    fn finds_the_inside_disks_only() {
        let path = |s: &str| glib::variant::ObjectPath::try_from(s.to_string()).unwrap();
        let block = |ty: &str, gb: u64, drive: &str, device: &str| {
            let p: Properties = HashMap::from([
                ("IdType".into(), ty.to_variant()),
                ("Size".into(), (gb * 1_000_000_000).to_variant()),
                ("Drive".into(), path(drive).to_variant()),
                ("Device".into(), format!("/dev/{device}\0").into_bytes().to_variant()),
                ("IdUUID".into(), device.to_variant()),
            ]);
            HashMap::from([(BLOCK.to_string(), p)])
        };
        let drive = |bus: &str| {
            let p: Properties = HashMap::from([
                ("ConnectionBus".into(), bus.to_variant()),
                ("Removable".into(), false.to_variant()),
                ("Model".into(), "Disco X".to_variant()),
            ]);
            HashMap::from([("org.freedesktop.UDisks2.Drive".to_string(), p)])
        };
        let mut opened = block("crypto_LUKS", 90, "/d/sdb", "sdb1");
        opened.insert(ENCRYPTED.into(), HashMap::from([("CleartextDevice".into(), path("/b/dm").to_variant())]));
        let all: Objects = HashMap::from([
            (path("/d/nvme"), drive("")),
            (path("/d/sda"), drive("sata")),
            (path("/d/sdb"), drive("sata")),
            (path("/d/usb"), drive("usb")),
            (path("/b/1"), block("ntfs", 200, "/d/nvme", "n1")),
            (path("/b/2"), block("ntfs", 1, "/d/nvme", "n2")),
            (path("/b/3"), block("ntfs", 900, "/d/usb", "u1")),
            (path("/b/4"), block("BitLocker", 300, "/d/nvme", "n3")),
            (path("/b/5"), block("ext4", 100, "/d/nvme", "raiz")),
            (path("/b/6"), block("ext4", 60, "/d/sda", "a1")),
            (path("/b/7"), block("crypto_LUKS", 200, "/d/sda", "a2")),
            (path("/b/8"), opened),
            (path("/b/dm"), block("btrfs", 90, "/", "dm-0")),
        ]);
        let found = pick(&all, &|d| d == "/dev/raiz");
        let brief: Vec<_> = found.iter().map(|s| (&s.id[..], s.system, s.lock, s.size / 1_000_000_000, s.parts.len())).collect();
        assert_eq!(
            brief,
            [
                ("n1", System::Windows, Lock::None, 200, 1),
                ("sdb1", System::Linux, Lock::None, 90, 1),
                ("n3", System::Windows, Lock::BitLocker, 300, 1),
                ("a1", System::Linux, Lock::Password, 260, 2),
            ]
        );
        assert_eq!((found[1].parts[0].path.as_str(), found[0].model.as_str()), ("/b/dm", "Disco X"));
    }
}
