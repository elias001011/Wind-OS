//! A janela principal: os programas guardados, o Proton e o GameMode.

use wind_ui::tf;
use wind_ui::i18n::tr;
use wind_ui::icon::Icon;
use crate::library::{self, Program, Settings};
use crate::proton::{self, Family};
use crate::ui::{self, Card, head, px, row};
use crate::proton::Release;
use wind_ui::clamp::Clamp;
use wind_ui::window;
use crate::sheet::{Sheet, badge};
use crate::{install, open, pictures, share};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, PartialEq)]
pub enum Page {
    Home,
    Program(String),
    Proton,
}

pub struct Home {
    window: gtk::ApplicationWindow,
    title: gtk::Label,
    back: gtk::Button,
    body: gtk::Box,
    page: RefCell<Page>,
}

pub fn show(app: &gtk::Application, page: Page) {
    if let Some(w) = app.active_window() {
        return w.present();
    }
    let window = window::new(app, tr("Aplicativos de Windows"), (px(720), px(720)));
    let title = ui::label("", "set-title");
    title.set_hexpand(true);
    let back = ui::icon_button("back", px(20), tr("Voltar"), "set-window");
    back.set_margin_end(px(8));
    let line = gtk::Box::builder().build();
    line.append(&back);
    line.append(&title);
    let body = ui::column();
    let all = ui::column();
    all.append(&gtk::WindowHandle::builder().child(&Clamp::new(&line, px(window::COLUMN))).build());
    all.append(&body);
    window.set_child(Some(&window::with_buttons(&window, &all)));
    let me = Rc::new(Home { window, title, back, body, page: RefCell::new(page) });
    let m = me.clone();
    me.back.connect_clicked(move |_| m.go(Page::Home));
    me.draw();
    me.window.present();
}

impl Home {
    fn go(self: &Rc<Self>, page: Page) {
        self.page.replace(page);
        self.draw();
    }

    fn draw(self: &Rc<Self>) {
        let page = self.page.borrow().clone();
        self.back.set_visible(page != Page::Home);
        let (title, content) = match &page {
            Page::Home => (tr("Aplicativos de Windows").to_string(), self.home()),
            Page::Proton => ("Proton".to_string(), self.proton()),
            Page::Program(id) => match Program::load(id) {
                Some(p) => (p.name.clone(), self.program(&p)),
                None => return self.go(Page::Home),
            },
        };
        self.title.set_label(&title);
        ui::clear(&self.body);
        let scroll = window::scroll(&content);
        scroll.set_vexpand(true);
        self.body.append(&scroll);
    }

    /// Botão que leva a outra página.
    fn to(self: &Rc<Self>, start: &gtk::Widget, title: &str, detail: &str, page: Page) -> gtk::Button {
        let me = self.clone();
        ui::action(Some(start), title, detail, "next", move || me.go(page.clone()))
    }

    fn banner(&self, settings: &Settings) -> Option<gtk::Button> {
        let new = proton::updates(settings);
        let (family, release) = new.first()?;
        let end = gtk::Label::builder().label(tr("Ver atualizações")).css_classes(["set-value"]).build();
        let line = row(Some(&ui::dim_icon("restart")), &tf!("Novo {}", family.name()), &tf!("Versão {}", release.version), Some(end.upcast_ref()));
        line.remove_css_class("set-row");
        let b = gtk::Button::builder().child(&line).css_classes(["banner"]).build();
        b.connect_clicked(|_| updates_page());
        Some(b)
    }

    fn home(self: &Rc<Self>) -> gtk::Box {
        let root = ui::column();
        let settings = Settings::load();
        if let Some(b) = self.banner(&settings) {
            root.append(&b);
        }
        let programs = library::all();
        let card = Card::new();
        for p in &programs {
            let line = gtk::Box::builder().build();
            let icon = pictures::of_png(p.icon(), px(40));
            let b = self.to(&icon, &p.name, &p.maker, Page::Program(p.id.clone()));
            b.set_hexpand(true);
            line.append(&b);
            card.add(&line);
        }
        let me = self.clone();
        let detail = if programs.is_empty() { tr("Ou clique em um .exe na pasta onde ele está.") } else { "" };
        card.add(&ui::action(Some(&ui::dim_icon("plus")), tr("Abrir um arquivo .exe"), detail, "next", move || me.choose()));
        root.append(&card.0);

        root.append(&head(tr("Para todos")));
        let card = Card::new();
        let now = proton::current(settings.proton, &settings);
        let version = now.map_or(tr("Falta baixar").to_string(), |i| format!("{} {}", i.family.short(), i.version));
        card.add(&self.to(&ui::dim_icon("chip"), "Proton", &version, Page::Proton));
        card.add(&ui::switch(
            "gamepad",
            tr("Usar o GameMode"),
            tr("Põe o computador em desempenho máximo enquanto um deles estiver aberto."),
            settings.gamemode,
            |on| Settings::change(|s| s.gamemode = on),
        ));
        root.append(&card.0);
        root.append(&ui::wrapped(tr("Jogos com anti-cheat e programas que instalam driver próprio podem não funcionar."), "set-note"));
        root
    }

    fn program(self: &Rc<Self>, p: &Program) -> gtk::Box {
        let root = ui::column();
        let card = Card::new();
        for (i, e) in p.entries.iter().enumerate() {
            let icon = pictures::of_png(Some(p.folder().join(&e.icon)).filter(|_| !e.icon.is_empty()), px(40));
            let open = ui::pill(tr("Abrir"), i == 0);
            let id = p.id.clone();
            open.connect_clicked(move |_| open::launch(&id, i));
            let detail = if i == 0 { [&p.maker, &p.version].into_iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" · ") } else { String::new() };
            let line = row(Some(&icon), &e.name, &detail, Some(open.upcast_ref()));
            line.add_css_class("set-item");
            card.add(&line);
        }
        root.append(&card.0);

        root.append(&head(tr("Opções")));
        let card = Card::new();
        let own = p.clone();
        card.add(&ui::switch(
            "file",
            tr("Ver meus arquivos"),
            tr("Desligado, ele só enxerga a pasta dele."),
            p.files,
            move |on| own.change(|p| p.files = on),
        ));
        let settings = Settings::load();
        let all = [None, Some(Family::Cachy), Some(Family::Ge)];
        let name = move |f: Option<Family>| f.map_or(tf!("Igual aos outros ({})", settings.proton.short()), |f| f.name().into());
        let (own, now) = (p.clone(), p.id.clone());
        let options = move || {
            let now = Program::load(&now).and_then(|p| p.proton);
            all.iter().map(|f| (name(*f), *f == now)).collect()
        };
        card.add(&ui::choice(Some("chip"), "Proton", &name(p.proton), options, move |i| own.change(|p| p.proton = all[i])));
        root.append(&card.0);

        let card = Card::new();
        card.0.add_css_class("set-gap");
        let dir = p.prefix().join("drive_c");
        card.add(&ui::action(Some(&ui::dim_icon("folder")), tr("Abrir a pasta dele"), "", "next", move || open_folder(&dir)));
        card.add(&ui::action(Some(&ui::dim_icon("trash")), tr("Remover"), tr("Apaga o programa e tudo o que ele guardou."), "next", {
            let (me, p) = (self.clone(), p.clone());
            move || me.remove(&p)
        }));
        root.append(&card.0);
        root
    }

    /// Janela de pergunta por cima desta.
    fn ask(&self, title: &str) -> Option<Sheet> {
        let s = Sheet::new(&self.window.application()?, title);
        s.window.set_transient_for(Some(&self.window));
        s.window.set_modal(true);
        Some(s)
    }

    fn remove(self: &Rc<Self>, p: &Program) {
        let Some(app) = self.window.application() else { return };
        let me = self.clone();
        remove(&app, Some(&self.window), p, move || me.go(Page::Home));
    }

    fn download(self: &Rc<Self>, family: Family, release: Option<Release>) {
        let Some(s) = self.ask("Proton") else { return };
        s.start(&badge("download"), &tf!("Baixando o {}", family.name()), &[]);
        let (me, ok, bad) = (self.clone(), s.clone(), s.clone());
        open::download(
            &s,
            family,
            release,
            move || {
                ok.closer()();
                me.draw();
            },
            move |why| {
                bad.start(&badge("alert"), tr("O Proton não baixou"), &[why]);
                bad.button(tr("Fechar"), bad.closer());
            },
        );
        s.window.present();
    }

    /// As últimas versões que existem. Só consulta o GitHub porque a pessoa pediu.
    fn versions(self: &Rc<Self>, family: Family) {
        let Some(s) = self.ask(tr("Outras versões")) else { return };
        s.start(&badge("package"), tr("Outras versões"), &[tr("Vendo quais existem.")]);
        s.window.present();
        let me = self.clone();
        glib::spawn_future_local(async move {
            let found = gio::spawn_blocking(move || proton::releases(family, 12)).await;
            let list = match found {
                Ok(Ok(l)) if !l.is_empty() => l,
                Ok(Err(e)) => {
                    s.start(&badge("alert"), tr("Não deu para ver as versões"), &[&e]);
                    return s.button(tr("Fechar"), s.closer());
                }
                _ => return s.closer()(),
            };
            s.start(&badge("package"), family.name(), &[tr("A escolhida fica fixa: não muda nas atualizações.")]);
            let card = s.card();
            let have: Vec<String> = proton::installed(family).into_iter().map(|i| i.version).collect();
            for r in list.into_iter().take(5) {
                let detail = if have.contains(&r.version) { tr("Já está aqui").to_string() } else { ui::size(r.bytes) };
                let (me, s, there) = (me.clone(), s.clone(), have.contains(&r.version));
                card.add(&ui::action(None, &r.version.clone(), &detail, if there { "check" } else { "download" }, move || {
                    let v = r.version.clone();
                    Settings::change(|s| {
                        s.pinned.insert(family, v);
                    });
                    s.closer()();
                    if there { me.draw() } else { me.download(family, Some(r.clone())) }
                }));
            }
            s.button(tr("Fechar"), s.closer());
        });
    }

    /// As versões guardadas, menos a que está em uso.
    fn discard(self: &Rc<Self>) {
        let Some(s) = self.ask(tr("Apagar uma versão")) else { return };
        let settings = Settings::load();
        let now = proton::current(settings.proton, &settings).map(|i| i.path);
        s.start(&badge("trash"), tr("Apagar uma versão"), &[tr("Cada uma ocupa perto de 1,6 GB. A que está em uso não aparece aqui.")]);
        let card = s.card();
        for i in Family::ALL.into_iter().flat_map(proton::installed).filter(|i| Some(&i.path) != now.as_ref()) {
            let mut users: Vec<String> = share::users(&i).into_iter().map(String::from).collect();
            if proton::current(i.family, &settings).is_some_and(|c| c.path == i.path) {
                users.extend(library::all().into_iter().filter(|p| p.proton == Some(i.family)).map(|p| p.name));
            }
            let detail = if users.is_empty() { tr("Ninguém usa").to_string() } else { tf!("Usado por: {}", users.join(", ")) };
            let name = format!("{} {}", i.family.name(), i.version);
            let (me, s) = (self.clone(), s.clone());
            card.add(&ui::action(None, &name.clone(), &detail.clone(), "trash", move || {
                let text = if users.is_empty() { tr("Dá para baixar de novo quando quiser.").to_string() } else { format!("{detail}. {}", tr("Eles vão passar para outra versão, ou pedir para baixar esta de novo.")) };
                s.start(&badge("trash"), &tf!("Apagar o {}?", name), &[&text]);
                let (me, sheet, i) = (me.clone(), s.clone(), i.clone());
                s.buttons(tr("Cancelar"), tr("Apagar"), s.closer(), move || match proton::discard(&i) {
                    Ok(()) => {
                        sheet.closer()();
                        me.draw();
                    }
                    Err(e) => {
                        sheet.start(&badge("alert"), tr("Não consegui apagar"), &[&e]);
                        sheet.button(tr("Fechar"), sheet.closer());
                    }
                });
            }));
        }
        s.button(tr("Fechar"), s.closer());
        s.window.present();
    }

    fn proton(self: &Rc<Self>) -> gtk::Box {
        let root = ui::column();
        let settings = Settings::load();
        let news = proton::news();
        let card = Card::new();
        let mut first: Option<gtk::ToggleButton> = None;
        for f in Family::ALL {
            let now = proton::current(f, &settings);
            let detail = match (&now, news.get(&f)) {
                (Some(i), _) => match &share::users(i)[..] {
                    [] => tf!("Versão {}", i.version),
                    u => tf!("Versão {}, usada também por: {}", i.version, u.join(", ")),
                },
                (None, Some(r)) => format!("{} · {}", tf!("Versão {}", r.version), ui::size(r.bytes)),
                (None, None) => String::new(),
            };
            let mark = gtk::Box::builder().css_classes(["radio"]).valign(gtk::Align::Center).build();
            let check = Icon::new("check", px(13));
            check.set_margin_start(px(4));
            mark.append(&check);
            let end: gtk::Widget = if now.is_some() {
                gtk::Box::builder().build().upcast()
            } else {
                let b = ui::pill(tr("Baixar"), false);
                let me = self.clone();
                b.connect_clicked(move |_| me.download(f, None));
                b.upcast()
            };
            let line = row(Some(mark.upcast_ref()), f.name(), &detail, Some(&end));
            line.add_css_class("set-item");
            if now.is_some() {
                let b = gtk::ToggleButton::builder().child(&line).css_classes(["set-choice"]).active(f == settings.proton).build();
                b.set_group(first.as_ref());
                let me = self.clone();
                b.connect_toggled(move |b| {
                    if b.is_active() {
                        Settings::change(|s| s.proton = f);
                        // As versões de baixo são as deste Proton.
                        let me = me.clone();
                        glib::idle_add_local_once(move || me.draw());
                    }
                });
                card.add(&b);
                first.get_or_insert(b);
            } else {
                card.add(&line);
            }
        }
        root.append(&card.0);
        root.append(&ui::wrapped(tr("O do CachyOS é feito para desempenho. Se um jogo não abrir com ele, tente o GE."), "set-note"));

        root.append(&head(tr("Versão")));
        let card = Card::new();
        let family = settings.proton;
        let all = proton::installed(family);
        let pinned = settings.pinned.get(&family).cloned();
        let newest = tr("A mais nova").to_string();
        let versions: Vec<String> = all.into_iter().map(|i| i.version).collect();
        let (first, names) = (newest.clone(), versions.clone());
        let options = move || {
            let pinned = Settings::load().pinned.get(&family).cloned();
            let mut out = vec![(first.clone(), pinned.is_none())];
            out.extend(names.iter().map(|v| (v.clone(), pinned.as_ref() == Some(v))));
            out
        };
        card.add(&ui::choice(Some("package"), tr("Usar a versão"), &pinned.unwrap_or(newest), options, move |i| {
            Settings::change(|s| {
                match i.checked_sub(1).and_then(|i| versions.get(i)) {
                    Some(v) => s.pinned.insert(family, v.clone()),
                    None => s.pinned.remove(&family),
                };
            })
        }));
        let me = self.clone();
        card.add(&ui::action(Some(&ui::dim_icon("download")), tr("Baixar outra versão"), "", "next", move || me.versions(family)));
        if Family::ALL.into_iter().flat_map(proton::installed).count() > 1 {
            let me = self.clone();
            card.add(&ui::action(Some(&ui::dim_icon("trash")), tr("Apagar uma versão"), "", "next", move || me.discard()));
        }
        card.add(&ui::action(
            Some(&ui::dim_icon("restart")),
            tr("Atualizações"),
            tr("O Proton se atualiza junto com o sistema."),
            "next",
            updates_page,
        ));
        root.append(&card.0);
        root
    }

    fn choose(self: &Rc<Self>) {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(tr("Programas de Windows")));
        filter.add_suffix("exe");
        filter.add_suffix("msi");
        let d = gtk::FileDialog::builder().title(tr("Escolha o programa")).default_filter(&filter).build();
        let me = self.clone();
        d.open(Some(&self.window), gio::Cancellable::NONE, move |f| {
            let Some(path) = f.ok().and_then(|f| f.path()) else { return };
            let exe = std::env::current_exe().unwrap_or_else(|_| "windos-windows".into());
            if let Err(e) = std::process::Command::new(exe).arg("abrir").arg(path).spawn() {
                eprintln!("windos-windows: {e}");
            }
            me.window.close();
        });
    }
}

/// A página de atualizações da Wind, que é onde tudo se atualiza.
fn updates_page() {
    if let Err(e) = std::process::Command::new("wind-shell").args(["configuracoes", "atualizacoes"]).spawn() {
        eprintln!("windos-windows: não consegui abrir as atualizações: {e}");
    }
}

fn open_folder(dir: &std::path::Path) {
    let file = gio::File::for_path(dir);
    glib::spawn_future_local(async move {
        let l = gtk::FileLauncher::new(Some(&file));
        if let Err(e) = l.launch_future(gtk::Window::NONE).await {
            eprintln!("windos-windows: não consegui abrir a pasta: {e}");
        }
    });
}

/// Pergunta e remove, por cima da lista ou a partir do menu.
pub fn remove(app: &gtk::Application, over: Option<&gtk::ApplicationWindow>, p: &Program, done: impl Fn() + 'static) {
    let s = Sheet::new(app, tr("Remover"));
    s.window.set_transient_for(over);
    s.window.set_modal(over.is_some());
    let text = tr("Vai embora tudo o que ele guardou, como jogos salvos e configurações. Não dá para desfazer.");
    s.start(&pictures::of_png(p.icon(), px(52)), &tf!("Remover o {}?", p.name), &[text]);
    let (p, sheet) = (p.clone(), s.clone());
    s.buttons(tr("Cancelar"), tr("Remover"), s.closer(), move || match install::remove(&p) {
        Ok(()) => {
            sheet.closer()();
            done();
        }
        Err(e) => {
            sheet.start(&badge("alert"), &tf!("Não consegui remover o {}", p.name), &[&e.to_string()]);
            sheet.button(tr("Fechar"), sheet.closer());
        }
    });
    s.window.present();
}
