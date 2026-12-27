//! Conheça a Wind: sempre a última tela. Quatro desenhos e os atalhos como estão agora, sem virar manual.

use super::finish;
use crate::app::App;
use crate::keys::{Key, Keys};
use crate::ui::{self, Card, px};
use gtk::prelude::*;
use std::rc::Rc;
use wind_ui::i18n::tr;
use wind_ui::pieces;

pub fn build(app: &Rc<App>) {
    app.tour.set(true);
    let root = ui::column(12);
    if crate::system::on_wind() {
        let keys = Keys::load();
        let grid = gtk::Grid::builder().column_homogeneous(true).column_spacing(px(12)).row_spacing(px(12)).build();
        let all = [
            (menu(), tr("Menu"), tr("Aplicativos, arquivos e clima. É só digitar."), Some("Super".to_string())),
            (island(), tr("Ilha"), tr("Rede, som e avisos ficam no canto."), keys.shown(Key::Panel)),
            (layouts(), tr("Lado a lado"), tr("Escolha como dividir a tela entre as janelas."), keys.shown(Key::Layouts)),
            (areas(), tr("Áreas de trabalho"), tr("Todas as janelas e áreas de uma vez."), keys.shown(Key::Areas)),
        ];
        for (i, (picture, title, text, key)) in all.into_iter().enumerate() {
            grid.attach(&part(&picture, title, text, key), i as i32 % 2, i as i32 / 2, 1, 1);
        }
        root.append(&grid);
        let line = gtk::Box::builder().css_classes(["set-card", "shortcuts"]).build();
        for (name, key) in [(tr("Arquivos"), Key::Files), (tr("Configurações"), Key::Settings), (tr("Captura"), Key::Capture)] {
            let Some(k) = keys.shown(key) else { continue };
            let one = ui::line(9);
            one.set_halign(gtk::Align::Center);
            one.set_hexpand(true);
            one.append(&pieces::label(name, "set-text"));
            one.append(&chip(&k));
            line.append(&one);
        }
        line.set_visible(line.first_child().is_some());
        root.append(&line);
        app.page(
            tr("Conheça a Wind"),
            tr("A tecla Super é a do logo do Windows. Para rever estas telas, abra Boas-vindas no menu."),
            &root,
        );
    } else {
        // Em outro ambiente, o menu e os atalhos são os dele.
        let card = Card::new();
        let icon = |n| ui::dim_icon(n);
        card.add(&ui::row(Some(&icon("star")), tr("Boas-vindas"), tr("Continua no menu, para rever estas telas."), None).root);
        card.add(
            &ui::row(Some(&icon("download")), tr("Trazer arquivos"), tr("De um Windows ou de outro Linux, quando quiser."), None).root,
        );
        root.append(&card.0);
        app.page(tr("Tudo pronto"), "", &root);
    }
    app.no_skip();
    if app.work.borrow().is_some() {
        app.on_back(finish::show);
    }
    buttons(app);
}

/// O botão principal. Muda se o que está instalando ou copiando termina com esta tela aberta.
pub fn buttons(app: &Rc<App>) {
    let work = app.work.borrow().as_ref().map(|w| (w.done.get(), w.seen.get()));
    match work {
        Some((false, _)) => app.on_next(tr("Continuar usando"), |a| a.window.minimize()),
        // Terminou, e a pessoa ainda não viu se deu tudo certo.
        Some((true, false)) => app.on_next(tr("Ver como ficou"), finish::show),
        _ => app.on_next(tr("Começar a usar"), |a| a.window.close()),
    }
}

fn part(picture: &gtk::Widget, title: &str, text: &str, key: Option<String>) -> gtk::Box {
    let root = ui::column(0);
    root.set_css_classes(&["set-card", "part"]);
    let scene = gtk::CenterBox::builder().css_classes(["scene"]).overflow(gtk::Overflow::Hidden).build();
    scene.set_center_widget(Some(picture));
    root.append(&scene);
    let line = ui::line(8);
    line.add_css_class("part-name");
    let name = pieces::label(title, "set-strong");
    name.set_hexpand(true);
    line.append(&name);
    key.iter().for_each(|k| line.append(&chip(k)));
    root.append(&line);
    root.append(&ui::text(text, "set-detail"));
    root
}

fn chip(keys: &str) -> gtk::Label {
    gtk::Label::builder().label(keys).css_classes(["key"]).valign(gtk::Align::Center).build()
}

// Os desenhos, com as cores do tema.

fn block(class: &str) -> gtk::Box {
    gtk::Box::builder().css_classes(["draw", class]).build()
}

fn menu() -> gtk::Widget {
    let panel = ui::column(6);
    panel.add_css_class("draw-panel");
    panel.append(&block("search"));
    let icons = gtk::Box::builder().spacing(px(7)).homogeneous(true).build();
    (0..5).for_each(|_| icons.append(&block("app")));
    if let Some(first) = icons.first_child() {
        first.add_css_class("lit");
    }
    panel.append(&icons);
    panel.set_valign(gtk::Align::Center);
    panel.upcast()
}

fn island() -> gtk::Widget {
    let bar = ui::line(12);
    bar.add_css_class("draw-panel");
    bar.add_css_class("island");
    for i in ["bell", "wifi", "volume"] {
        bar.append(&ui::icon(i, px(18)));
    }
    bar.append(&gtk::Label::builder().label("12:40").css_classes(["set-strong"]).build());
    bar.set_valign(gtk::Align::Center);
    bar.upcast()
}

fn layouts() -> gtk::Widget {
    let all = ui::line(10);
    // Largura de cada parte, em pontos, e em quantas a coluna se divide.
    let plans: [&[(i32, i32)]; 3] = [&[(32, 1), (32, 1)], &[(42, 1), (22, 1)], &[(32, 1), (32, 2)]];
    for (n, plan) in plans.into_iter().enumerate() {
        let one = ui::line(3);
        for (i, (w, cut)) in plan.iter().enumerate() {
            let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(px(3)).homogeneous(true).build();
            for _ in 0..*cut {
                let b = block("pane");
                b.set_size_request(px(*w), px(if *cut == 1 { 44 } else { 20 }));
                if n == 0 && i == 0 {
                    b.add_css_class("lit");
                }
                column.append(&b);
            }
            one.append(&column);
        }
        all.append(&one);
    }
    all.set_valign(gtk::Align::Center);
    all.upcast()
}

fn areas() -> gtk::Widget {
    let all = ui::line(10);
    for i in 0..3 {
        let screen = ui::line(4);
        screen.add_css_class("draw-panel");
        screen.add_css_class("screen");
        if i == 0 {
            screen.add_css_class("current");
        }
        for w in [&[24, 24][..], &[36], &[]][i] {
            let b = block("window");
            b.set_size_request(px(*w), px(28));
            screen.append(&b);
        }
        screen.set_size_request(px(70), px(44));
        all.append(&screen);
    }
    all.set_valign(gtk::Align::Center);
    all.upcast()
}
