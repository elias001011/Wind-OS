//! A janela principal: os programas guardados, o Proton e o GameMode.

use crate::i18n::tr;
use crate::icon::Icon;
use crate::library::{self, Program, Settings};
use crate::proton::{self, Family};
use crate::ui::{self, Card, head, px, row};
use crate::{clamp::Clamp, pictures, wind};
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
    let look = wind::look();
    ui::style(&look);
    let window = ui::window(app, tr("Aplicativos de Windows"), (720, 720));
    let title = ui::label("", "set-title");
    title.set_hexpand(true);
    let back = ui::icon_button("back", px(20), tr("Voltar"), "set-window");
    back.set_margin_end(px(8));
    let line = gtk::Box::builder().build();
    line.append(&back);
    line.append(&title);
    let body = ui::column();
    let all = ui::column();
    all.append(&gtk::WindowHandle::builder().child(&Clamp::new(&line, px(ui::COLUMN))).build());
    all.append(&gtk::Box::builder().vexpand(true).build());
    let over = gtk::Overlay::builder().child(&all).build();
    over.add_overlay(&ui::window_buttons(&window, look.left_buttons));
    window.set_child(Some(&over));
    all.remove(&all.last_child().unwrap());
    all.append(&body);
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
        self.body.append(&ui::scroll(&content));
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
        let options = all.iter().map(|f| (name(*f), *f == p.proton)).collect();
        let own = p.clone();
        card.add(&ui::choice("chip", "Proton", "", &name(p.proton), options, move |i| own.change(|p| p.proton = all[i])));
        root.append(&card.0);

        let card = Card::new();
        card.0.add_css_class("set-gap");
        let dir = p.prefix().join("drive_c");
        card.add(&ui::action(Some(&ui::dim_icon("folder")), tr("Abrir a pasta dele"), "", "next", move || open_folder(&dir)));
        card.add(&ui::action(Some(&ui::dim_icon("trash")), tr("Remover"), tr("Apaga o programa e tudo o que ele guardou."), "next", || {}));
        root.append(&card.0);
        root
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
                (Some(i), _) => tf!("Versão {}", i.version),
                (None, Some(r)) => format!("{} · {}", tf!("Versão {}", r.version), ui::size(r.bytes)),
                (None, None) => String::new(),
            };
            let mark = gtk::Box::builder().css_classes(["radio"]).valign(gtk::Align::Center).build();
            let check = Icon::new("check", px(13));
            check.set_margin_start(px(4));
            mark.append(&check);
            let end: gtk::Widget = if now.is_some() { ui::label("", "").upcast() } else { ui::pill(tr("Baixar"), false).upcast() };
            let line = row(Some(mark.upcast_ref()), f.name(), &detail, Some(&end));
            line.add_css_class("set-item");
            if now.is_some() {
                let b = gtk::ToggleButton::builder().child(&line).css_classes(["set-choice"]).active(f == settings.proton).build();
                b.set_group(first.as_ref());
                b.connect_toggled(move |b| {
                    if b.is_active() {
                        Settings::change(|s| s.proton = f);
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
        let mut options = vec![(newest.clone(), pinned.is_none())];
        options.extend(all.iter().map(|i| (i.version.clone(), pinned.as_ref() == Some(&i.version))));
        let versions: Vec<String> = all.into_iter().map(|i| i.version).collect();
        card.add(&ui::choice("package", tr("Usar a versão"), "", &pinned.unwrap_or(newest), options, move |i| {
            Settings::change(|s| {
                match i.checked_sub(1).and_then(|i| versions.get(i)) {
                    Some(v) => s.pinned.insert(family, v.clone()),
                    None => s.pinned.remove(&family),
                };
            })
        }));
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
