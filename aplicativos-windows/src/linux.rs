//! Programas de Linux baixados (AppImage, executável, .run, .sh): pede a permissão de execução na primeira vez.

use wind_ui::tf;
use crate::elf::{self, Kind};
use crate::launch::{self, End};
use crate::menu::{self, Face, Shortcut, Temp};
use wind_ui::i18n::tr;
use crate::sheet::{Sheet, badge};
use crate::ui::{self, px};
use crate::pe::plain;
use crate::pictures;
use gtk::gio;
use gtk::prelude::*;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// O que mostrar. `None` quando o programa já abriu e não há nada a dizer.
pub enum Ask {
    Permission(Kind),
    /// Fechou depois de escrever: é um programa de terminal.
    Terminal,
    Failed(String),
    /// Está no menu, mas o arquivo não existe mais.
    Gone,
}

/// Um arquivo que a pessoa abriu. Se ele já tem a permissão, abre direto, sem janela nenhuma nossa.
pub fn open(path: &Path) -> Option<Ask> {
    menu::tidy();
    if !path.exists() {
        return Some(Ask::Gone);
    }
    let Some(info) = elf::read(path) else {
        return Some(Ask::Failed(tr("Este arquivo não é um programa de Linux, ou veio pela metade. Baixe de novo e tente outra vez.").into()));
    };
    if let Some(kind) = info.foreign {
        return Some(Ask::Failed(tf!("Ele foi feito para computadores {}, e o seu é outro tipo. Baixe a versão x86_64.", kind)));
    }
    if !launch::complete(path, &info) {
        return Some(Ask::Failed(tr("O download não terminou, e falta um pedaço dele. Baixe de novo.").into()));
    }
    let allowed = launch::allowed(path);
    // Um script com a permissão pode ter vindo assim de um projeto baixado: só abre direto o que a pessoa já liberou aqui.
    if !launch::executable(path) || (info.kind == Kind::Script && allowed.is_none()) {
        return Some(Ask::Permission(info.kind));
    }
    menu::find(path);
    if allowed.as_deref() == Some("terminal") {
        return launch::terminal(path).err().map(Ask::Failed);
    }
    match launch::start(path) {
        End::Fine => None,
        End::Text => Some(Ask::Terminal),
        End::Failed(why) => Some(Ask::Failed(why)),
    }
}

struct Open {
    sheet: Sheet,
    path: PathBuf,
    file: String,
    face: Face,
    /// Guarda o ícone enquanto a janela existir.
    _temp: Option<Temp>,
}

pub fn show(app: &gtk::Application, path: &Path, ask: &Ask) {
    let sheet = Sheet::new(app, tr("Abrir programa"));
    let file = plain(&path.file_name().unwrap_or_default().to_string_lossy());
    let temp = Temp::new().ok();
    let face = temp.as_ref().map(|t| menu::face(path, t)).unwrap_or_default();
    let me = Rc::new(Open { sheet, path: path.into(), file, face, _temp: temp });
    match ask {
        Ask::Permission(kind) => me.permission(*kind),
        Ask::Terminal => me.terminal(),
        Ask::Failed(why) => me.failed(why),
        Ask::Gone => me.failed(tr("O arquivo foi apagado ou mudou de lugar.")),
    }
    me.sheet.window.present();
}

/// Chama este mesmo aplicativo de novo: agora com a permissão, ele abre direto.
fn again(path: &Path) {
    let exe = std::env::current_exe().unwrap_or_else(|_| "windos-windows".into());
    if let Err(e) = std::process::Command::new(exe).arg("abrir").arg(path).spawn() {
        eprintln!("windos-windows: {e}");
    }
}

impl Open {
    fn picture(&self) -> gtk::Widget {
        pictures::of_png(self.face.icon.clone(), px(52))
    }

    fn place(&self) -> String {
        let dir = self.path.parent().unwrap_or(Path::new("/"));
        plain(&dir.file_name().map_or("/".into(), |n| n.to_string_lossy()))
    }

    fn permission(self: &Rc<Self>, kind: Kind) {
        let s = &self.sheet;
        let bytes = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        let script = kind == Kind::Script;
        let (title, picture) =
            if script { (tf!("Executar o {}?", self.file), badge("lines")) } else { (tf!("Abrir o {}?", self.face.name), self.picture()) };
        s.start(&picture, &title, &[&format!("{} · {}", self.file, if bytes < 1000 { tf!("{} bytes", bytes) } else { ui::size(bytes) }), &tf!("Na pasta {}", self.place())]);
        let card = s.card();
        let detail = tr("Ele vai poder ver e mudar seus arquivos. Só abra se confiar de onde veio.");
        card.add(&ui::row(Some(&ui::dim_icon("shield")), tr("Primeira vez que ele abre"), detail, None));
        let on = Rc::new(Cell::new(true));
        let f = on.clone();
        if script {
            let file = gio::File::for_path(&self.path);
            card.add(&ui::action(Some(&ui::dim_icon("search")), tr("Ver o que está escrito nele"), "", "next", move || read_text(&file)));
            card.add(&ui::switch("terminal", tr("Abrir no terminal"), tr("Para ver o que ele responde."), true, move |v| f.set(v)));
        } else {
            card.add(&ui::switch("plus", tr("Adicionar ao menu"), tr("Some sozinho se você apagar o arquivo."), true, move |v| f.set(v)));
        }
        let me = self.clone();
        s.buttons(tr("Cancelar"), if script { tr("Executar") } else { tr("Abrir") }, s.closer(), move || {
            if let Err(why) = launch::allow(&me.path, script && on.get()) {
                return me.failed(&why);
            }
            if !script
                && on.get()
                && let Err(e) = menu::add(&me.path, &me.face)
            {
                eprintln!("windos-windows: menu: {e}");
            }
            again(&me.path);
            me.sheet.closer()();
        });
    }

    fn terminal(self: &Rc<Self>) {
        let s = &self.sheet;
        s.start(&badge("terminal"), &tf!("O {} é um programa de terminal", self.face.name), &[tr("Ele não tem janela: responde por escrito.")]);
        let me = self.clone();
        s.buttons(tr("Fechar"), tr("Abrir no terminal"), s.closer(), move || {
            match launch::allow(&me.path, true).and_then(|_| launch::terminal(&me.path)) {
                Ok(()) => me.sheet.closer()(),
                Err(why) => me.failed(&why),
            }
        });
    }

    /// Nunca deixa a pessoa sem resposta: o que deu errado, em uma frase.
    fn failed(&self, why: &str) {
        let s = &self.sheet;
        s.start(&badge("alert"), &tf!("O {} não abriu", self.face.name), &[why]);
        s.button(tr("Fechar"), s.closer());
    }
}

/// Do botão direito no gerenciador de arquivos: põe no menu um programa que já tem a permissão, como o de um .tar.gz.
pub fn add(app: &gtk::Application, path: &Path) {
    if !path.exists() || !elf::read(path).is_some_and(|i| i.kind != Kind::Script && i.foreign.is_none()) {
        return show(app, path, &Ask::Failed(tr("Este arquivo não é um programa que dá para pôr no menu.").into()));
    }
    if !launch::executable(path) {
        return show(app, path, &Ask::Permission(Kind::Program));
    }
    let s = Sheet::new(app, tr("Adicionar ao menu"));
    let done = Temp::new().and_then(|t| menu::add(path, &menu::face(path, &t)));
    match done {
        Ok(m) => {
            s.start(&pictures::of_png(m.icon(), px(52)), &tf!("O {} está no seu menu", m.name), &[tr("Ele some sozinho se você apagar o arquivo.")]);
            let (close, path) = (s.closer(), path.to_path_buf());
            s.buttons(tr("Fechar"), tr("Abrir"), s.closer(), move || {
                again(&path);
                close();
            });
        }
        Err(e) => {
            s.start(&badge("alert"), tr("Não consegui pôr no menu"), &[&e.to_string()]);
            s.button(tr("Fechar"), s.closer());
        }
    }
    s.window.present();
}

/// Tira do menu e, se a pessoa quiser, manda o programa para a lixeira.
pub fn remove(app: &gtk::Application, m: &Shortcut) {
    let s = Sheet::new(app, tr("Remover"));
    let folder = menu::own_folder(&m.file);
    let text = tr("As configurações dele podem continuar na sua pasta pessoal.");
    s.start(&pictures::of_png(m.icon(), px(52)), &tf!("Remover o {}?", m.name), &[text]);
    let on = Rc::new(Cell::new(folder.is_none()));
    let what = folder.clone().unwrap_or(m.file.clone());
    if m.file.exists() {
        let home = gtk::glib::home_dir();
        let shown = what.strip_prefix(&home).map_or(what.to_string_lossy().into_owned(), |p| format!("~/{}", p.display()));
        let f = on.clone();
        let title = if folder.is_some() { tr("Mandar a pasta inteira para a lixeira") } else { tr("Mandar o arquivo para a lixeira") };
        s.card().add(&ui::switch("trash", title, &plain(&shown), on.get(), move |v| f.set(v)));
    }
    let (sheet, m) = (s.clone(), m.clone());
    s.buttons(tr("Cancelar"), tr("Remover"), s.closer(), move || match menu::remove(&m, on.get().then_some(what.as_path())) {
        Ok(()) => sheet.closer()(),
        Err(e) => {
            sheet.start(&badge("alert"), &tf!("Não consegui remover o {}", m.name), &[&e]);
            sheet.button(tr("Fechar"), sheet.closer());
        }
    });
    s.window.present();
}

/// Mostra um script no editor de texto.
fn read_text(file: &gio::File) {
    let Some(app) = gio::AppInfo::default_for_type("text/plain", false) else { return };
    if let Err(e) = app.launch(std::slice::from_ref(file), gio::AppLaunchContext::NONE) {
        eprintln!("windos-windows: não consegui abrir o editor: {e}");
    }
}
