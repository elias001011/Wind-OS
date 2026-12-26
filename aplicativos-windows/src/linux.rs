//! Programas de Linux baixados (AppImage, executável, .run, .sh): pede a permissão de execução na primeira vez.

use crate::elf::{self, Kind};
use crate::wind::i18n::tr;
use crate::wind::sheet::{self, Sheet, badge};
use crate::wind::ui::{self, px};
use crate::pe::plain;
use crate::pictures;
use gtk::gio;
use gtk::prelude::*;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct Open {
    sheet: Sheet,
    path: PathBuf,
    file: String,
    name: String,
}

pub fn show(app: &gtk::Application, path: &Path) {
    let sheet = Sheet::new(app, tr("Abrir programa"));
    let file = plain(&path.file_name().unwrap_or_default().to_string_lossy());
    let name = sheet::name_from(&file);
    let me = Rc::new(Open { sheet, path: path.into(), file, name });
    match elf::read(path) {
        Some(i) if i.foreign.is_some() => me.failed(&tf!("Ele foi feito para computadores {}, e o seu é outro tipo. Baixe a versão x86_64.", i.foreign.unwrap())),
        Some(i) => me.permission(i.kind),
        None => me.failed(tr("Este arquivo não é um programa de Linux, ou veio pela metade. Baixe de novo e tente outra vez.")),
    }
    me.sheet.window.present();
}

impl Open {
    fn place(&self) -> String {
        let dir = self.path.parent().unwrap_or(Path::new("/"));
        plain(&dir.file_name().map_or("/".into(), |n| n.to_string_lossy()))
    }

    fn permission(self: &Rc<Self>, kind: Kind) {
        let s = &self.sheet;
        let bytes = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        let (title, picture) = match kind {
            Kind::Script => (tf!("Executar o {}?", self.file), badge("text")),
            _ => (tf!("Abrir o {}?", self.name), pictures::of_png(None, px(52))),
        };
        s.start(&picture, &title, &[&format!("{} · {}", self.file, ui::size(bytes)), &tf!("Na pasta {}", self.place())]);
        let card = s.card();
        let detail = tr("Ele vai poder ver e mudar seus arquivos. Só abra se confiar de onde veio.");
        card.add(&ui::row(Some(&ui::dim_icon("shield")), tr("Primeira vez que ele abre"), detail, None));
        let on = Rc::new(Cell::new(true));
        let f = on.clone();
        if kind == Kind::Script {
            let file = gio::File::for_path(&self.path);
            card.add(&ui::action(Some(&ui::dim_icon("search")), tr("Ver o que está escrito nele"), "", "next", move || read_text(&file)));
            card.add(&ui::switch("terminal", tr("Abrir no terminal"), tr("Para ver o que ele responde."), true, move |v| f.set(v)));
        } else {
            card.add(&ui::switch("plus", tr("Adicionar ao menu"), tr("Some sozinho se você apagar o arquivo."), true, move |v| f.set(v)));
        }
        let yes = if kind == Kind::Script { tr("Executar") } else { tr("Abrir") };
        s.buttons(tr("Cancelar"), yes, s.closer(), || {});
    }

    /// Nunca deixa a pessoa sem resposta: o que deu errado, em uma frase.
    fn failed(&self, why: &str) {
        let s = &self.sheet;
        s.start(&badge("alert"), &tf!("O {} não abriu", self.name), &[why]);
        s.button(tr("Fechar"), s.closer());
    }
}

/// Mostra um script no editor de texto.
fn read_text(file: &gio::File) {
    let Some(app) = gio::AppInfo::default_for_type("text/plain", false) else { return };
    if let Err(e) = app.launch(std::slice::from_ref(file), gio::AppLaunchContext::NONE) {
        eprintln!("windos-windows: não consegui abrir o editor: {e}");
    }
}
