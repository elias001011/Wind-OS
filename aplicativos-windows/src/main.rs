//! Aplicativos de Windows no Wind OS, pelo Proton.
//!
//!   windos-windows                 a lista de programas
//!   windos-windows abrir ARQUIVO   o que acontece ao clicar em um .exe
#[macro_use]
mod i18n;
mod clamp;
mod colors;
mod elf;
mod equal;
mod home;
mod icon;
mod library;
mod linux;
mod lnk;
mod open;
mod pe;
mod pictures;
mod proton;
mod sheet;
mod ui;
mod wind;

use gtk::prelude::*;
use gtk::{gio, glib};
use std::path::PathBuf;

const ID: &str = "io.github.elias001011.WindOS.Windows";

fn main() -> glib::ExitCode {
    // Desenhar pelo processador basta aqui e não acorda a placa de vídeo, como na Wind.
    if std::env::var_os("GSK_RENDERER").is_none() {
        // Seguro: ainda não existe nenhuma outra thread.
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    }
    glib::set_prgname(Some(ID));
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run(gio::ApplicationFlags::empty(), |app| home::show(app, home::Page::Home)),
        ["proton"] => run(gio::ApplicationFlags::empty(), |app| home::show(app, home::Page::Proton)),
        ["programa", id] => {
            let id = id.to_string();
            run(gio::ApplicationFlags::empty(), move |app| home::show(app, home::Page::Program(id.clone())))
        }
        ["abrir", file] => {
            let path = std::path::absolute(file).unwrap_or(PathBuf::from(file));
            // Uma janela por arquivo: não se junta com a que já estiver aberta.
            run(gio::ApplicationFlags::NON_UNIQUE, move |app| if windows(&path) { open::show(app, &path) } else { linux::show(app, &path) })
        }
        _ => {
            eprintln!("Uso: windos-windows [abrir ARQUIVO]");
            glib::ExitCode::from(2)
        }
    }
}

/// Pelo conteúdo, e só na dúvida pelo nome.
fn windows(path: &std::path::Path) -> bool {
    let name = path.to_string_lossy().to_lowercase();
    pe::read(path).is_some() || (elf::read(path).is_none() && (name.ends_with(".exe") || name.ends_with(".msi")))
}

fn run(flags: gio::ApplicationFlags, f: impl Fn(&gtk::Application) + 'static) -> glib::ExitCode {
    let app = gtk::Application::builder().application_id(ID).flags(flags).build();
    app.connect_activate(f);
    app.run_with_args::<&str>(&[])
}
