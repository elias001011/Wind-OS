//! Discos com jeito de Windows, pelo UDisks. O disco não é montado: o UDisks o entrega aberto só para leitura,
//! depois da senha de administrador, e ele se fecha sozinho com o app.

use gio_unix::prelude::*;
use gtk::{gio, glib};
use std::collections::HashMap;
use std::fs::File;

#[derive(Clone, Debug, PartialEq)]
pub struct Partition {
    /// Caminho do objeto no UDisks.
    path: String,
    pub id: String,
    pub size: u64,
    /// Protegida pelo BitLocker, ou pela "criptografia do dispositivo", que é a mesma coisa.
    pub locked: bool,
}

#[cfg(debug_assertions)]
impl Partition {
    pub fn example(size: u64, locked: bool) -> Partition {
        Partition { path: "/".into(), id: "x".into(), size, locked }
    }
}

const SERVICE: &str = "org.freedesktop.UDisks2";
/// Menor que isto não é o disco do Windows: são as partições de recuperação e de início.
const LEAST: u64 = 16_000_000_000;

type Properties = HashMap<String, glib::Variant>;
type Objects = HashMap<glib::variant::ObjectPath, HashMap<String, Properties>>;

/// As partições que podem ter um Windows, da maior para a menor. Vazio também quando não há UDisks.
pub async fn partitions() -> Vec<Partition> {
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
    pick(&all)
}

fn pick(all: &Objects) -> Vec<Partition> {
    let text = |p: &Properties, k: &str| p.get(k).and_then(|v| v.get::<String>()).unwrap_or_default();
    let flag = |p: &Properties, k: &str| p.get(k).and_then(|v| v.get::<bool>()).unwrap_or(false);
    let mut out: Vec<Partition> = all
        .iter()
        .filter_map(|(path, faces)| {
            let block = faces.get("org.freedesktop.UDisks2.Block")?;
            let locked = text(block, "IdType") == "BitLocker";
            if !locked && text(block, "IdType") != "ntfs" {
                return None;
            }
            // Pendrive e disco externo ficam de fora: neles não há um Windows instalado.
            let drive = block.get("Drive").and_then(|v| v.get::<glib::variant::ObjectPath>());
            let drive = drive.and_then(|d| all.get(&d)?.get("org.freedesktop.UDisks2.Drive"));
            if drive.is_some_and(|d| flag(d, "Removable") || text(d, "ConnectionBus") == "usb") {
                return None;
            }
            let size = block.get("Size").and_then(|v| v.get::<u64>()).unwrap_or(0);
            let id = text(block, "IdUUID");
            (size >= LEAST).then(|| Partition { path: path.as_str().into(), id, size, locked })
        })
        .collect();
    out.sort_by(|a, b| (a.locked, std::cmp::Reverse(a.size), &a.path).cmp(&(b.locked, std::cmp::Reverse(b.size), &b.path)));
    out
}

#[derive(Debug, PartialEq)]
pub enum Refused {
    /// A pessoa fechou o pedido de senha.
    Password,
    Other,
}

/// Abre a partição só para leitura. A senha de administrador é pedida pelo sistema.
pub async fn open(p: &Partition) -> Result<File, Refused> {
    let bus = gio::bus_get_future(gio::BusType::System).await.map_err(|_| Refused::Other)?;
    let options = glib::VariantDict::new(None);
    let args = glib::Variant::tuple_from_iter(["r".to_variant(), options.end()]);
    let ask = bus.call_with_unix_fd_list_future(
        Some(SERVICE),
        &p.path,
        "org.freedesktop.UDisks2.Block",
        "OpenDevice",
        Some(&args),
        None,
        gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
        // A pessoa pode demorar para digitar.
        600_000,
        None::<&gio::UnixFDList>,
    );
    let (_, list) = ask.await.map_err(|e| {
        let name = gio::DBusError::remote_error(&e).unwrap_or_default().to_string();
        if name.contains("NotAuthorized") { Refused::Password } else { Refused::Other }
    })?;
    let fd = list.and_then(|l| l.get(0).ok()).ok_or(Refused::Other)?;
    let file = File::from(fd);
    read_only(&file).then_some(file).ok_or(Refused::Other)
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
    fn finds_the_inside_disk_only() {
        let path = |s: &str| glib::variant::ObjectPath::try_from(s.to_string()).unwrap();
        let block = |ty: &str, size: u64, drive: &str| {
            let p: Properties = HashMap::from([
                ("IdType".into(), ty.to_variant()),
                ("Size".into(), size.to_variant()),
                ("Drive".into(), path(drive).to_variant()),
            ]);
            HashMap::from([("org.freedesktop.UDisks2.Block".to_string(), p)])
        };
        let drive = |bus: &str| {
            let p: Properties = HashMap::from([("ConnectionBus".into(), bus.to_variant()), ("Removable".into(), false.to_variant())]);
            HashMap::from([("org.freedesktop.UDisks2.Drive".to_string(), p)])
        };
        let all: Objects = HashMap::from([
            (path("/d/nvme"), drive("")),
            (path("/d/usb"), drive("usb")),
            (path("/b/1"), block("ntfs", 200_000_000_000, "/d/nvme")),
            (path("/b/2"), block("ntfs", 600_000_000, "/d/nvme")),
            (path("/b/3"), block("ntfs", 900_000_000_000, "/d/usb")),
            (path("/b/4"), block("BitLocker", 300_000_000_000, "/d/nvme")),
            (path("/b/5"), block("ext4", 300_000_000_000, "/d/nvme")),
        ]);
        let found: Vec<_> = pick(&all).into_iter().map(|p| (p.path, p.locked)).collect();
        assert_eq!(found, [("/b/1".to_string(), false), ("/b/4".to_string(), true)]);
    }
}
