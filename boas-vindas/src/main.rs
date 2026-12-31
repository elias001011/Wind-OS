//! Boas-vindas do primeiro início e cópia dos arquivos de outro sistema do mesmo computador.
//!
//!   windos-boas-vindas                    os passos todos
//!   windos-boas-vindas trazer             só trazer arquivos de um Windows ou de outro Linux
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
mod keys;
mod prefs;
mod routines;
mod source;
mod steps;
mod system;
mod ui;

use gtk::prelude::*;
use gtk::{gio, glib};

const ID: &str = "io.github.elias001011.WindOS.BoasVindas";
const ID_BRING: &str = "io.github.elias001011.WindOS.Trazer";
const FIRST: &str = "--primeiro-inicio";

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(debug_assertions)]
    if let [first, to, files @ ..] = &args[..]
        && first == "--imagem"
        && !files.is_empty()
    {
        example::image(to, files);
        return glib::ExitCode::SUCCESS;
    }
    let first = args.iter().any(|a| a == FIRST);
    if first && system::live() {
        // No pendrive não há convite para a sessão instalada.
        dismiss_invite();
        return glib::ExitCode::SUCCESS;
    }
    wind_ui::start(include_str!("../idiomas/en.po"));
    let only_bring = args.iter().any(|a| a == "trazer");
    let id = if only_bring { ID_BRING } else { ID };
    glib::set_prgname(Some(id));
    let gtk_app = gtk::Application::builder().application_id(id).flags(gio::ApplicationFlags::NON_UNIQUE).build();
    wind_ui::follow(&gtk_app);
    gtk_app.connect_activate(move |a| match a.active_window() {
        Some(w) => w.present(),
        None => app::open(a, only_bring, first),
    });
    let end = gtk_app.run_with_args::<&str>(&[]);
    source::disk::close();
    end
}

/// O convite só foi entregue quando a janela apareceu, mesmo se a pessoa a fechar imediatamente.
pub fn dismiss_invite() {
    let file = glib::user_config_dir().join("autostart/windos-boas-vindas.desktop");
    if let Err(e) = std::fs::remove_file(file)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("windos-boas-vindas: não consegui retirar o convite: {e}");
    }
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
        // Os textos dos drivers e dos lugares da dock ficam em constantes.
        let table = wind_ui::i18n::read(own);
        crate::steps::dock::SIDES.iter().for_each(|(_, name)| assert!(table.contains_key(*name), "{name}"));
        for m in [crate::drivers::NVIDIA, crate::drivers::BROADCOM, crate::drivers::CODECS] {
            assert!(table.contains_key(m.title) && table.contains_key(m.detail), "{}", m.id);
        }
    }
}
