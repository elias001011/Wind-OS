//! Boas-vindas do primeiro início e cópia dos arquivos do Windows.
//!
//!   windos-boas-vindas                    os passos todos
//!   windos-boas-vindas windows            só trazer do Windows
//!   windos-boas-vindas --primeiro-inicio  na primeira sessão de uma conta nova; depois disso não abre mais sozinho
//!
//! Nada fica rodando depois que a janela fecha.

#[macro_use]
extern crate wind_ui;

mod app;
mod apps;
mod drivers;
#[cfg(debug_assertions)]
mod example;
mod prefs;
mod steps;
mod system;
mod ui;
mod windows;

use gtk::prelude::*;
use gtk::{gio, glib};

pub const ID: &str = "io.github.elias001011.WindOS.BoasVindas";
const FIRST: &str = "--primeiro-inicio";

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(debug_assertions)]
    if let [first, file, to] = &args[..]
        && first == "--imagem"
    {
        example::image(file, to);
        return glib::ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == FIRST) {
        // Só uma vez, aconteça o que acontecer depois: o convite vem na pasta de cada conta nova e sai aqui.
        let _ = std::fs::remove_file(glib::user_config_dir().join("autostart/windos-boas-vindas.desktop"));
        if system::live() {
            return glib::ExitCode::SUCCESS;
        }
    }
    wind_ui::start(include_str!("../idiomas/en.po"));
    glib::set_prgname(Some(ID));
    let only_windows = args.iter().any(|a| a == "windows");
    let gtk_app = gtk::Application::builder().application_id(ID).flags(gio::ApplicationFlags::NON_UNIQUE).build();
    wind_ui::follow(&gtk_app);
    gtk_app.connect_activate(move |a| match a.active_window() {
        Some(w) => w.present(),
        None => app::open(a, only_windows),
    });
    gtk_app.run_with_args::<&str>(&[])
}

#[cfg(test)]
mod tests {
    /// Todo texto marcado no código precisa ter tradução, com os mesmos espaços para valores.
    #[test]
    fn everything_is_translated() {
        let src = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
        let own = include_str!("../idiomas/en.po");
        let missing = wind_ui::i18n::untranslated(src, &[own, wind_ui::i18n::ENGLISH]);
        assert!(missing.is_empty(), "sem tradução: {missing:#?}");
        // Os textos dos drivers ficam em constantes.
        let table = wind_ui::i18n::read(own);
        for m in [crate::drivers::NVIDIA, crate::drivers::BROADCOM, crate::drivers::CODECS] {
            assert!(table.contains_key(m.title) && table.contains_key(m.detail), "{}", m.id);
        }
    }
}
