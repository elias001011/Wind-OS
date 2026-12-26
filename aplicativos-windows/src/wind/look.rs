//! Aparência escolhida na Wind (~/.config/wind/wind.conf). Em outro ambiente vale o tema preto.

use crate::wind::colors::{Accent, Theme};
use gtk::glib;

pub struct Look {
    pub theme: Theme,
    pub accent: Accent,
    pub scale: f64,
    pub font: String,
    pub text: f64,
    pub contrast: bool,
    pub still: bool,
    pub left_buttons: bool,
}

pub fn look() -> Look {
    let kf = glib::KeyFile::new();
    let _ = kf.load_from_file(glib::user_config_dir().join("wind/wind.conf"), glib::KeyFileFlags::NONE);
    let text = |g: &str, k: &str| kf.string(g, k).ok().map(|t| t.to_string()).unwrap_or_default();
    let flag = |g: &str, k: &str| kf.boolean(g, k).unwrap_or(false);
    let name = text("aparencia", "tema");
    let black = kf.boolean("aparencia", "preto_absoluto").unwrap_or(name != "escuro");
    Look {
        theme: if name == "claro" { Theme::Light } else { Theme::Dark { black } },
        accent: Accent::find(&text("aparencia", "destaque")),
        scale: kf.double("aparencia", "escala").ok().filter(|s| (0.5..=2.5).contains(s)).unwrap_or(1.0),
        font: Some(text("aparencia", "fonte")).filter(|f| !f.contains(['"', '\\', '<', '>', '&', '\n', '\''])).unwrap_or_default(),
        text: text("aparencia", "texto").parse::<f64>().ok().filter(|t| (50.0..=250.0).contains(t)).unwrap_or(100.0) / 100.0,
        contrast: flag("acessibilidade", "contraste"),
        still: flag("acessibilidade", "sem_animacoes"),
        left_buttons: flag("janelas", "botoes_a_esquerda"),
    }
}
