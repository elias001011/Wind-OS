//! Dados de mentira para fotografar as telas: `EXEMPLO=1 PASSO=2 CENA=escolher`. Não entra no programa final.

use crate::apps::{App, Source};
use crate::source::copy::{Missed, Report, Why};
use crate::source::disk::{self, Lock, System};
use serde_json::{Value, json};

pub const CITY: &str = "Porto Alegre";

pub fn on() -> bool {
    std::env::var_os("EXEMPLO").is_some()
}

/// Um Windows só, ou vários sistemas nas cenas que falam deles.
pub fn sources() -> Vec<disk::Source> {
    let scene = std::env::var("CENA").unwrap_or_default();
    let windows = disk::Source::example(System::Windows, 476_000_000_000, "Samsung SSD 980", Lock::None);
    if scene == "nada" {
        return Vec::new();
    }
    if !["varios", "linux", "senha", "escolher-linux"].contains(&&scene[..]) {
        return vec![windows];
    }
    let linux = |size, model, lock| disk::Source::example(System::Linux, size, model, lock);
    vec![windows, linux(240_000_000_000, "Kingston SA400S37", Lock::None), linux(1_000_000_000_000, "WD Blue SN580", Lock::Password)]
}

pub fn cities() -> Value {
    json!({"results": [
        {"name": "Porto Alegre", "admin1": "Rio Grande do Sul", "country": "Brasil", "latitude": -30.03, "longitude": -51.23},
        {"name": "Porto Alegre", "admin1": "Bahia", "country": "Brasil", "latitude": -13.1, "longitude": -40.1},
        {"name": "Porto Alegre do Norte", "admin1": "Mato Grosso", "country": "Brasil", "latitude": -10.87, "longitude": -51.63},
    ]})
}

pub fn apps() -> Vec<App> {
    let app = |id: &str, name: &str, about: &str, source: &str, mb: u64, installed| App {
        id: id.into(),
        name: name.into(),
        about: about.into(),
        sources: vec![Source { id: source.into(), bytes: Some(mb * 1_000_000) }],
        installed,
    };
    vec![
        app("steam", "Steam", "Loja e biblioteca de jogos", "debian", 210, false),
        app("heroic", "Heroic", "Jogos da Epic, GOG e Amazon", "flathub", 390, false),
        app("lutris", "Lutris", "Junta jogos de várias lojas", "debian", 95, false),
        app("mangohud", "MangoHud", "FPS e temperatura na tela", "debian", 4, true),
        app("discord", "Discord", "Conversa por voz e texto", "flathub", 280, false),
        app("linuxtoys", "LinuxToys", "Mais aplicativos e ajustes, em um só lugar", "site", 12, false),
    ]
}

pub fn report() -> Report {
    let miss = |path: &str, why| Missed { path: path.into(), why };
    Report {
        files: 48_112,
        bytes: 42_300_000_000,
        missed: vec![
            miss("Documentos/contrato assinado.pdf", Why::Read),
            miss("Documentos/Faculdade/slides aula 3.pptx", Why::Away),
            miss("Imagens/2019/viagem/IMG_2044.HEIC", Why::Away),
        ],
        ..Default::default()
    }
}

/// `--imagem PASTA ARQUIVO...`: olha as imagens de disco de um sistema, traz tudo para PASTA e conta o que fez. Para os
/// testes.
pub fn image(to: &str, files: &[String]) {
    use crate::source::{Choice, Kind, copy, favorites, linux, volume::Disk, windows};
    use std::fs::File;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let stop = AtomicBool::new(false);
    let mut disks: Vec<File> = files.iter().map(|f| File::open(f).expect("não abriu a imagem")).collect();
    let mut start = [0; 8];
    let _ = disks[0].read_at(3, &mut start);
    let found = match if &start == b"NTFS    " {
        windows::look(disks.remove(0), &stop)
    } else {
        linux::look(disks.into_iter().map(|d| Arc::new(d) as Arc<dyn Disk>).collect(), &stop)
    } {
        Ok(f) => f,
        Err(e) => return println!("problema {e:?}"),
    };
    println!("dormindo {}", found.sleeping);
    let mut choices = Vec::new();
    for a in &found.accounts {
        for f in &a.folders {
            println!("pasta {} {:?} {:?} {:?} {:?}", a.key(), f.kind, f.total, f.elsewhere, f.names);
        }
        for b in &a.browsers {
            println!("favoritos {} {} {:?}", a.key(), b.name, b.marks);
        }
        choices.push(Choice { account: a.key(), kinds: a.folders.iter().map(|f| f.kind).collect(), wallpaper: true, browsers: Vec::new() });
    }
    let to = PathBuf::from(to);
    // Para depois de tantos bytes, para testar a continuação.
    let limit: Option<u64> = std::env::var("PARAR").ok().and_then(|n| n.parse().ok());
    let place = |k: Kind| to.join(format!("{k:?}"));
    let r = copy::run(&found, &choices, &place, &stop, &|p| {
        if limit.is_some_and(|l| p.bytes > l) {
            stop.store(true, Ordering::Relaxed);
        }
    });
    println!("vieram {} iguais {} bytes {} parou {} cheio {}", r.files, r.same, r.bytes, r.stopped, r.full);
    for m in &r.missed {
        println!("faltou {:?} {}", m.why, m.path);
    }
    println!("fundo {:?}", r.wallpaper);
    let all: Vec<_> = found.accounts.iter().flat_map(|a| a.browsers.clone()).collect();
    println!("salvou {:?}", favorites::save(favorites::together(all), &to.join("config"), &to));
}
