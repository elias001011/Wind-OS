//! Tema e cor. Cada toque já vale para o sistema todo, então dá para ver antes de seguir.

use crate::app::{App, thumbnail};
use crate::colors::{ACCENTS, Theme};
use crate::i18n::tr;
use crate::icon::Icon;
use crate::ui::{self, Card, px};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::rc::Rc;

pub fn build(app: &Rc<App>) {
    let root = ui::column(0);
    let look = app.look.borrow().clone();
    let themes = gtk::Box::builder().spacing(px(12)).homogeneous(true).build();
    let all = [
        (tr("Preto"), "black", Theme::Dark { black: true }, "escuro", "true"),
        (tr("Escuro"), "dark", Theme::Dark { black: false }, "escuro", "false"),
        (tr("Claro"), "light", Theme::Light, "claro", ""),
    ];
    let mut first: Option<gtk::ToggleButton> = None;
    let mut pictures = Vec::new();
    for (name, class, theme, value, black) in all {
        let (b, picture) = card(name, class);
        pictures.push(picture);
        match &first {
            Some(f) => b.set_group(Some(f)),
            None => first = Some(b.clone()),
        }
        b.set_active(theme == look.theme);
        let a = Rc::downgrade(app);
        b.connect_clicked(move |_| {
            let Some(a) = a.upgrade() else { return };
            let mut all = vec![("aparencia", "tema", value)];
            if !black.is_empty() {
                all.push(("aparencia", "preto_absoluto", black));
            }
            a.save(&all);
        });
        themes.append(&b);
    }
    root.append(&themes);
    let (file, k) = (look.wallpaper.clone(), app.window.scale_factor().max(1));
    glib::spawn_future_local(async move {
        let made = gio::spawn_blocking(move || thumbnail(&file, px(212) * k, px(118) * k)).await;
        if let Ok(Some(t)) = made {
            pictures.iter().for_each(|p| p.set_paintable(Some(&t)));
        }
    });

    let accents = ui::line(4);
    accents.set_valign(gtk::Align::Center);
    let mut first: Option<gtk::ToggleButton> = None;
    for c in ACCENTS {
        let dot = gtk::Box::builder().css_classes(["dot", c.id]).build();
        let b = gtk::ToggleButton::builder().child(&dot).css_classes(["accent"]).tooltip_text(crate::i18n::known(c.name)).build();
        b.update_property(&[gtk::accessible::Property::Label(crate::i18n::known(c.name))]);
        match &first {
            Some(f) => b.set_group(Some(f)),
            None => first = Some(b.clone()),
        }
        b.set_active(c == look.accent);
        let a = Rc::downgrade(app);
        b.connect_clicked(move |_| a.upgrade().iter().for_each(|a| a.save(&[("aparencia", "destaque", c.id)])));
        accents.append(&b);
    }
    let card = Card::new();
    card.0.set_margin_top(px(14));
    card.add(&ui::row(None, tr("Cor de destaque"), tr("Botões, chaves e indicadores."), Some(accents.upcast_ref())).root);
    root.append(&card.0);

    app.page(
        &tf!("Boas-vindas ao {}", crate::system::name()),
        tr("São poucos passos, e dá para pular qualquer um. Comece pelo visual."),
        &root,
    );
    app.on_skip(tr("Pular tudo"), |a| a.last());
}

fn card(name: &str, class: &str) -> (gtk::ToggleButton, gtk::Picture) {
    let picture =
        gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).can_shrink(true).height_request(px(118)).hexpand(true).build();
    let mock = ui::column(0);
    mock.add_css_class("mock");
    mock.add_css_class(class);
    mock.set_halign(gtk::Align::Center);
    mock.set_valign(gtk::Align::Center);
    let panel = ui::column(6);
    panel.add_css_class("mock-panel");
    panel.append(&gtk::Box::builder().css_classes(["mock-bar"]).build());
    let pair = gtk::Box::builder().spacing(px(6)).homogeneous(true).build();
    for _ in 0..2 {
        pair.append(&gtk::Box::builder().css_classes(["mock-tile"]).hexpand(true).build());
    }
    panel.append(&pair);
    mock.append(&panel);
    mock.append(&gtk::Box::builder().css_classes(["mock-dock"]).halign(gtk::Align::Center).build());
    let view = gtk::Overlay::builder().child(&picture).css_classes(["view"]).overflow(gtk::Overflow::Hidden).build();
    view.add_overlay(&mock);
    let foot = ui::line(0);
    foot.add_css_class("theme-name");
    let l = ui::label(name, "title");
    l.set_hexpand(true);
    foot.append(&l);
    let check = gtk::CenterBox::builder().css_classes(["check"]).build();
    check.set_center_widget(Some(&Icon::new("check", px(14))));
    foot.append(&check);
    let body = ui::column(0);
    body.append(&view);
    body.append(&foot);
    let b = gtk::ToggleButton::builder().child(&body).css_classes(["theme"]).build();
    b.update_property(&[gtk::accessible::Property::Label(name)]);
    (b, picture)
}
