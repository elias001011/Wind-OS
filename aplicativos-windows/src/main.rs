//! Programas baixados no Wind OS: os de Windows, pelo Proton, e os de Linux.
//!
//!   windos-windows                 a lista de programas
//!   windos-windows abrir ARQUIVO   o que acontece ao clicar em um .exe, um .deb, um AppImage, um script ou outro programa
//!   windos-windows menu ARQUIVO    põe no menu um programa de Linux baixado
//!   windos-windows remover CÓDIGO  pergunta e remove um programa que está no menu
//!   windos-windows apagar ID       tira um programa de Linux do menu e manda o arquivo para a lixeira, sem perguntar
//!   windos-windows arrumar         tira do menu os programas de Linux que a pessoa apagou
//!   windos-windows executar CÓDIGO [N]   abre um programa da lista; é o que os atalhos do menu chamam
//!   windos-windows atualizacoes    versões novas do Proton, em JSON, para o atualizador da Wind; com --procurar, consulta o GitHub
//!   windos-windows baixar cachyos|ge   baixa a versão mais nova, para o instalador e as boas-vindas
//!   windos-windows preparar [heroic]   deixa o Proton onde a Steam, o Lutris e o Heroic o encontram, sem baixarem outro
//!   windos-windows atualizar       baixa e instala as versões novas, dizendo o andamento
mod deb;
mod elf;
mod equal;
mod home;
mod install;
mod launch;
mod library;
mod linux;
mod lnk;
mod menu;
mod open;
mod pe;
mod pictures;
mod proton;
mod run;
mod share;
mod sheet;
mod ui;

use gtk::prelude::*;
use gtk::{gio, glib};
use std::path::PathBuf;

const ID: &str = "io.github.elias001011.WindOS.Windows";
/// As janelas de pergunta são outro aplicativo para a dock: um AppImage não é "Aplicativos de Windows".
const ASK: &str = "io.github.elias001011.WindOS.Abrir";

fn main() -> glib::ExitCode {
    wind_ui::start(include_str!("../idiomas/en.po"));
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // O Linux chama este nome com o caminho de um .exe que alguém tentou executar.
    if std::env::args().next().is_some_and(|a| a.ends_with("windos-windows-abrir")) && !args.is_empty() {
        args = vec!["abrir".into(), args.swap_remove(0)];
    }
    let main = args.first().is_none_or(|a| a == "proton" || a == "programa");
    glib::set_prgname(Some(if main { ID } else { ASK }));
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run(gio::ApplicationFlags::empty(), |app| home::show(app, home::Page::Home)),
        ["proton"] => run(gio::ApplicationFlags::empty(), |app| home::show(app, home::Page::Proton)),
        ["programa", id] => {
            let id = id.to_string();
            run(gio::ApplicationFlags::empty(), move |app| home::show(app, home::Page::Program(id.clone())))
        }
        ["abrir", file] => {
            let path = std::path::absolute(file).unwrap_or(PathBuf::from(file));
            if windows(&path) {
                // Uma janela por arquivo: não se junta com a que já estiver aberta.
                return run(gio::ApplicationFlags::NON_UNIQUE, move |app| open::show(app, &path));
            }
            if deb::is(&path) {
                return run(gio::ApplicationFlags::NON_UNIQUE, move |app| deb::show(app, &path));
            }
            match linux::open(&path) {
                Some(ask) => run(gio::ApplicationFlags::NON_UNIQUE, move |app| linux::show(app, &path, &ask)),
                None => glib::ExitCode::SUCCESS,
            }
        }
        ["menu", file] => {
            let path = std::path::absolute(file).unwrap_or(PathBuf::from(file));
            run(gio::ApplicationFlags::NON_UNIQUE, move |app| linux::add(app, &path))
        }
        ["remover", id] => {
            if let Some(m) = menu::all().into_iter().find(|m| m.id == id) {
                return run(gio::ApplicationFlags::NON_UNIQUE, move |app| linux::remove(app, &m));
            }
            let Some(p) = library::Program::load(id) else { return glib::ExitCode::FAILURE };
            run(gio::ApplicationFlags::NON_UNIQUE, move |app| home::remove(app, None, &p, || {}))
        }
        // Quem chama é a janela de desinstalar da Wind, que já perguntou.
        ["apagar", id] => {
            let Some(m) = menu::all().into_iter().find(|m| m.id == id) else { return glib::ExitCode::FAILURE };
            match menu::remove(&m, Some(&m.file)) {
                Ok(()) => glib::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    glib::ExitCode::FAILURE
                }
            }
        }
        ["arrumar"] => {
            menu::tidy();
            library::tidy();
            glib::ExitCode::SUCCESS
        }
        ["executar", id] => execute(id, 0),
        ["executar", id, n] => execute(id, n.parse().unwrap_or(0)),
        ["atualizacoes"] => updates(false),
        ["atualizacoes", "--procurar"] => updates(true),
        ["atualizar"] => update(),
        ["baixar", family] => match proton::Family::ALL.into_iter().find(|f| f.key() == family) {
            Some(f) => fetch(f),
            None => glib::ExitCode::from(2),
        },
        ["preparar", ref names @ ..] => match share::prepare(names) {
            Ok(()) => glib::ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                glib::ExitCode::FAILURE
            }
        },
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
    let id = glib::prgname().map_or(ID.to_string(), |n| n.to_string());
    let app = gtk::Application::builder().application_id(id).flags(flags).build();
    wind_ui::follow(&app);
    app.connect_startup(|_| ui::style());
    app.connect_activate(f);
    app.run_with_args::<&str>(&[])
}

/// Abre um programa da lista e espera ele fechar.
fn execute(id: &str, n: usize) -> glib::ExitCode {
    let Some(p) = library::Program::load(id) else {
        eprintln!("windos-windows: não há programa com o código {id}");
        return glib::ExitCode::FAILURE;
    };
    let Some(e) = p.entries.get(n) else { return glib::ExitCode::FAILURE };
    let start = std::time::Instant::now();
    let args: Vec<std::ffi::OsString> = lnk::split(&e.args).into_iter().map(Into::into).collect();
    let why = match run::wait(&p, &e.target, &args) {
        // Muitos programas fecham com um número qualquer. Só parece defeito quando ele mal abriu.
        Ok(s) if s.success() || start.elapsed().as_secs() > 8 => return glib::ExitCode::SUCCESS,
        Ok(_) => open::Why::Quick,
        Err(run::Trouble::NoProton) => open::Why::NoProton,
        Err(run::Trouble::Start(e)) => open::Why::Other(e.to_string()),
    };
    run(gio::ApplicationFlags::NON_UNIQUE, move |app| open::trouble(app, &p, &why))
}

fn updates(look: bool) -> glib::ExitCode {
    let have: Vec<proton::Family> = proton::Family::ALL.into_iter().filter(|f| !proton::installed(*f).is_empty()).collect();
    if look
        && !have.is_empty()
        && let Err(e) = proton::look(&have)
    {
        eprintln!("{e}");
        return glib::ExitCode::FAILURE;
    }
    let list: Vec<_> = proton::updates(&library::Settings::load())
        .into_iter()
        .map(|(f, r)| {
            let from = proton::installed(f).first().map(|i| i.version.clone());
            serde_json::json!({ "codigo": f.key(), "nome": f.name(), "de": from, "para": r.version, "bytes": r.bytes })
        })
        .collect();
    println!("{}", serde_json::Value::from(list));
    glib::ExitCode::SUCCESS
}

/// Mostra o andamento na saída, uma linha por passo: de 0 a 100, um espaço e o que está acontecendo.
fn told(from: f64, to: f64, job: impl FnOnce(proton::Progress) -> Result<(), String>) -> bool {
    let last = std::sync::Mutex::new(String::new());
    let done = job(&|at, what| {
        let line = format!("{:.0} {what}", (from + (to - from) * at) * 100.0);
        let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
        if *last != line {
            println!("{line}");
            *last = line;
        }
    });
    done.inspect_err(|e| eprintln!("{e}")).is_ok()
}

fn fetch(family: proton::Family) -> glib::ExitCode {
    let done = told(0.0, 1.0, |tell| {
        let r = proton::look(&[family])?.remove(&family).ok_or("sem versões")?;
        proton::install(family, &r, tell)
    });
    if done { glib::ExitCode::SUCCESS } else { glib::ExitCode::FAILURE }
}

fn update() -> glib::ExitCode {
    let settings = library::Settings::load();
    let all = proton::updates(&settings);
    let share = |i: usize| i as f64 / all.len() as f64;
    let done = all.iter().enumerate().all(|(i, (f, r))| told(share(i), share(i + 1), |tell| proton::install(*f, r, tell)));
    if !done {
        return glib::ExitCode::FAILURE;
    }
    proton::clean(&settings);
    glib::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #[test]
    fn tudo_tem_traducao() {
        let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let lists = [wind_ui::i18n::ENGLISH, include_str!("../idiomas/en.po")];
        assert_eq!(wind_ui::i18n::untranslated(src.as_ref(), &lists), Vec::<String>::new());
    }
}
