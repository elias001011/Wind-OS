//! As preferências da Wind que as boas-vindas mudam: tema, cor de destaque e clima.
//! O arquivo é o `wind.conf`, o mesmo das Configurações. Só as chaves escolhidas aqui são tocadas.

use crate::colors::{Accent, Theme};
use gtk::glib;
use std::path::PathBuf;

#[derive(Clone, PartialEq)]
pub struct Look {
    pub theme: Theme,
    pub accent: Accent,
    pub font: String,
    pub scale: f64,
    pub wallpaper: PathBuf,
}

fn file() -> PathBuf {
    glib::user_config_dir().join("wind/wind.conf")
}

fn read() -> glib::KeyFile {
    let kf = glib::KeyFile::new();
    let _ = kf.load_from_file(file(), glib::KeyFileFlags::KEEP_COMMENTS | glib::KeyFileFlags::KEEP_TRANSLATIONS);
    kf
}

pub fn look() -> Look {
    let kf = read();
    let text = |g, k| kf.string(g, k).map(|s| s.to_string()).unwrap_or_default();
    let black = kf.boolean("aparencia", "preto_absoluto").unwrap_or(true);
    let own = PathBuf::from(text("fundo", "imagem"));
    Look {
        theme: if text("aparencia", "tema") == "claro" { Theme::Light } else { Theme::Dark { black } },
        accent: Accent::find(&text("aparencia", "destaque")),
        font: text("aparencia", "fonte"),
        scale: kf.double("aparencia", "escala").unwrap_or(1.0),
        wallpaper: if own.is_file() { own } else { "/usr/share/wind/wallpapers/montanhas.png".into() },
    }
}

/// Há clima ligado, e em que cidade.
pub fn weather() -> (bool, String) {
    let kf = read();
    let style = kf.string("clima", "estilo").unwrap_or_default();
    let city = kf.string("clima", "cidade").unwrap_or_default();
    (!style.is_empty() && style != "nao", city.into())
}

/// Grava de uma vez e pede à Wind que leia de novo.
pub fn save(all: &[(&str, &str, &str)]) {
    let (path, kf) = (file(), read());
    for (group, key, value) in all {
        kf.set_string(group, key, value);
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = kf.save_to_file(&path) {
        eprintln!("boas-vindas: não consegui salvar {}: {e}", path.display());
        return;
    }
    // Sem esperar: se a Wind não estiver aberta, ela lê o arquivo quando abrir.
    if crate::system::has("wind-shell")
        && let Ok(mut c) = std::process::Command::new("wind-shell").arg("recarregar").stderr(std::process::Stdio::null()).spawn()
    {
        std::thread::spawn(move || c.wait());
    }
}
