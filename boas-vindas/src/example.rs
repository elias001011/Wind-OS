//! Dados de mentira para fotografar as telas: `EXEMPLO=1 PASSO=2 CENA=escolher`. Não entra no programa final.

use crate::apps::{App, Source};
use crate::windows::copy::{Missed, Report, Why};
use crate::windows::{Found, disk::Partition};
use serde_json::{Value, json};

pub const CITY: &str = "Porto Alegre";

pub fn on() -> bool {
    std::env::var_os("EXEMPLO").is_some()
}

pub fn partitions() -> Vec<Partition> {
    vec![Partition::example(476_000_000_000, std::env::var("CENA").is_ok_and(|c| c == "bitlocker"))]
}

pub fn found() -> Found {
    Found::example()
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
