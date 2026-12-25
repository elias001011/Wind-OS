//! Boas-vindas do primeiro início e cópia dos arquivos do Windows.
//!
//!   windos-boas-vindas                    os passos todos
//!   windos-boas-vindas windows            só trazer do Windows
//!   windos-boas-vindas --primeiro-inicio  na primeira sessão de uma conta nova; depois disso não abre mais sozinho
//!
//! Nada fica rodando depois que a janela fecha.

#[macro_use]
mod wind;
mod app;
mod apps;
mod drivers;
#[cfg(debug_assertions)]
mod example;
mod prefs;
mod steps;
mod system;
mod windows;

use wind::{clamp, colors, i18n, icon, ui};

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
    // Interface leve, como a da Wind: sem usar a placa de vídeo.
    if std::env::var_os("GSK_RENDERER").is_none() {
        // Seguro: ainda não existe nenhuma outra thread.
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    }
    glib::set_prgname(Some(ID));
    let only_windows = args.iter().any(|a| a == "windows");
    let gtk_app = gtk::Application::builder().application_id(ID).flags(gio::ApplicationFlags::NON_UNIQUE).build();
    gtk_app.connect_activate(move |a| match a.active_window() {
        Some(w) => w.present(),
        None => app::open(a, only_windows),
    });
    gtk_app.run_with_args::<&str>(&[])
}
