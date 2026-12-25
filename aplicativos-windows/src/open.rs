//! O que acontece ao clicar em um .exe: o que é o arquivo, se há versão para Linux, e a permissão para executar.

use crate::equal::Equal;
use crate::i18n::tr;
use crate::pe::{self, Info};
use crate::proton::{self, Family};
use crate::sheet::{self, Sheet, badge};
use crate::ui::{self, px};
use crate::{equal, library, pictures};
use gio_unix::DesktopAppInfo;
use gtk::gio;
use gtk::prelude::*;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct Open {
    sheet: Sheet,
    path: PathBuf,
    file: String,
    info: Info,
    /// Nome para mostrar: o do produto ou o do arquivo.
    name: String,
}

pub fn show(app: &gtk::Application, path: &Path) {
    let sheet = Sheet::new(app, tr("Aplicativos de Windows"));
    let info = pe::read(path);
    let file = pe::plain(&path.file_name().unwrap_or_default().to_string_lossy());
    let good = info.is_some();
    let info = info.unwrap_or_default();
    let name = if info.name.is_empty() { sheet::name_from(&file) } else { info.name.clone() };
    let me = Rc::new(Open { sheet, path: path.into(), file, info, name });
    let equal = equal::find(&[&me.file, &me.info.name, &me.info.original]);
    match equal {
        _ if !good => me.broken(),
        Some(e) => me.suggest(e),
        None => me.permission(),
    }
    me.sheet.window.present();
}

impl Open {
    fn picture(&self) -> gtk::Widget {
        pictures::of_file(&self.path, px(52))
    }

    /// Não é um programa que dê para ler.
    fn broken(&self) {
        let s = &self.sheet;
        let text = tr("Ele pode ter vindo pela metade. Baixe de novo e tente outra vez.");
        s.start(&badge("alert"), tr("Este arquivo não é um programa de Windows"), &[text]);
        s.button(tr("Fechar"), s.closer());
    }

    fn suggest(self: &Rc<Self>, e: Equal) {
        let (title, text) = if e.same {
            (tf!("O {} tem versão para Linux", e.name), tr("Ela abre mais rápido e se atualiza junto com o sistema."))
        } else {
            (tf!("Para Linux, tente o {}", e.name), tr("Faz o mesmo trabalho, sem precisar do Proton."))
        };
        let s = &self.sheet;
        s.start(&self.picture(), &title, &[text]);
        let ready = e.others.iter().copied().chain([e.id]).find_map(|id| DesktopAppInfo::new(&format!("{id}.desktop")));
        let icon = pictures::of_app(ready.as_ref(), e.id, px(40));
        let place = if ready.is_some() { tr("Já está instalado") } else { tr("Está na loja") };
        let line = ui::row(Some(&icon), e.name, place, None);
        line.add_css_class("set-item");
        s.card().add(&line);
        let yes = if ready.is_some() { tf!("Abrir o {}", e.name) } else { tr("Abrir a loja").to_string() };
        let (me, close) = (self.clone(), s.closer());
        s.buttons(
            tr("Executar mesmo assim"),
            &yes,
            move || me.permission(),
            move || {
                match &ready {
                    Some(app) => app.launch(&[], gio::AppLaunchContext::NONE).unwrap_or_else(|e| eprintln!("windos-windows: {e}")),
                    None => store(e.id),
                }
                close();
            },
        );
    }

    fn permission(self: &Rc<Self>) {
        let (s, info) = (&self.sheet, &self.info);
        let title = if info.installer { tf!("Instalar o {}?", self.name) } else { tf!("Abrir o {}?", self.name) };
        let bytes = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        s.start(&self.picture(), &title, &[&format!("{} · {}", self.file, ui::size(bytes))]);
        let card = s.card();
        let (title, text) = match (&info.signer, info.maker.as_str()) {
            (Some(n), _) => (tf!("Assinado por {}", n), tr("É o que o arquivo diz. Só abra se confiar de onde ele veio.")),
            (None, "") => (tr("Não diz quem fez").to_string(), tr("Só abra se confiar de onde ele veio.")),
            (None, m) => (tf!("Feito por {}", m), tr("É o que o arquivo diz, e ele não tem assinatura. Só abra se confiar de onde ele veio.")),
        };
        card.add(&ui::row(Some(&ui::dim_icon("shield")), &title, text, None));
        let files = Rc::new(Cell::new(false));
        let f = files.clone();
        card.add(&ui::switch("file", tr("Ver meus arquivos"), tr("Desligado, ele só enxerga a pasta dele."), false, move |on| f.set(on)));
        let me = self.clone();
        let yes = if info.installer { tr("Instalar") } else { tr("Abrir") };
        s.buttons(tr("Cancelar"), yes, s.closer(), move || me.run(files.get()));
    }

    fn run(self: &Rc<Self>, _files: bool) {
        let settings = library::Settings::load();
        if proton::current(settings.proton, &settings).is_none() {
            self.first_time(settings.proton);
        }
    }

    /// Falta o Proton: diz o que é, quanto pesa e baixa.
    fn first_time(self: &Rc<Self>, family: Family) {
        let s = &self.sheet;
        let text = tr("É ele que faz programas de Windows funcionarem aqui. Baixa uma vez só e serve para todos.");
        s.start(&badge("download"), tr("Falta baixar o Proton"), &[text]);
        let size = proton::news().get(&family).map(|r| tf!("{} para baixar", ui::size(r.bytes))).unwrap_or_default();
        s.card().add(&ui::row(Some(&ui::dim_icon("chip")), family.name(), &size, None));
        let me = self.clone();
        s.buttons(tr("Agora não"), tr("Baixar"), s.closer(), move || me.downloading(family));
    }

    fn downloading(self: &Rc<Self>, family: Family) {
        let s = &self.sheet;
        s.start(&badge("download"), tr("Baixando o Proton"), &[&tf!("O {} abre assim que terminar.", self.name)]);
        let bar = gtk::ProgressBar::builder().fraction(0.0).css_classes(["set-progress"]).margin_top(px(24)).build();
        s.add(&bar);
        s.note(family.name());
    }
}

/// Abre a página do aplicativo na loja.
fn store(id: &str) {
    if let Err(e) = gio::AppInfo::launch_default_for_uri(&format!("appstream:{id}"), gio::AppLaunchContext::NONE) {
        eprintln!("windos-windows: não consegui abrir a loja: {e}");
    }
}
