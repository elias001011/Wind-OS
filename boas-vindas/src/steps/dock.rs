//! Do seu jeito: onde a dock fica, o tamanho dela e se some sozinha. Vale na hora, com as mesmas chaves das Configurações.

use crate::app::{App, thumbnail};
use crate::ui::{self, Card, px};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::rc::Rc;
use wind_ui::config;
use wind_ui::i18n::{known, tr};
use wind_ui::pieces;

/// O nome de cada lugar no `wind.conf`. O primeiro é o de fábrica.
pub const SIDES: [(&str, &str); 4] = [("embaixo", "Embaixo"), ("em-cima", "Em cima"), ("esquerda", "Esquerda"), ("direita", "Direita")];
/// Tamanho de fábrica e limites, em pontos, iguais aos da página Dock.
const SIZE: i32 = 68;
const SIZES: std::ops::RangeInclusive<i32> = 44..=100;

pub fn build(app: &Rc<App>) {
    let root = ui::column(0);
    let look = app.look.borrow().clone();
    let now = config::text("dock", "posicao").unwrap_or_default();
    let now = SIDES.iter().position(|s| s.0 == now).unwrap_or(0);
    let full = config::text("dock", "estilo").as_deref() == Some("largura");
    let sides = gtk::Box::builder().spacing(px(12)).homogeneous(true).build();
    let mut first: Option<gtk::ToggleButton> = None;
    let mut pictures = Vec::new();
    for (i, (id, name)) in SIDES.into_iter().enumerate() {
        let picture =
            gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).can_shrink(true).height_request(px(84)).hexpand(true).build();
        let name = known(name);
        let b = pieces::card_choice(name, &picture, &bar(id, full));
        b.update_property(&[gtk::accessible::Property::Label(&tf!("Dock: {}", name))]);
        pictures.push(picture);
        b.set_group(first.as_ref());
        b.set_active(i == now);
        let a = Rc::downgrade(app);
        b.connect_toggled(move |b| {
            if b.is_active() {
                a.upgrade().iter().for_each(|a| a.save(&[("dock", "posicao", id)]));
            }
        });
        sides.append(&b);
        first.get_or_insert(b);
    }
    root.append(&sides);
    let (file, k) = (look.wallpaper, app.window.scale_factor().max(1));
    glib::spawn_future_local(async move {
        let made = gio::spawn_blocking(move || thumbnail(&file, px(150) * k, px(84) * k)).await;
        if let Ok(Some(t)) = made {
            pictures.iter().for_each(|p| p.set_paintable(Some(&t)));
        }
    });

    let card = Card::new();
    card.0.set_margin_top(px(14));
    let size = config::text("dock", "tamanho").and_then(|t| t.parse().ok()).unwrap_or(SIZE).clamp(*SIZES.start(), *SIZES.end());
    let a = Rc::downgrade(app);
    card.add(&pieces::range(
        "scale",
        tr("Tamanho"),
        size,
        SIZES,
        4,
        |v| v.to_string(),
        move |v| {
            a.upgrade().iter().for_each(|a| a.save(&[("dock", "tamanho", &v.to_string())]));
        },
    ));
    let hide = config::text("dock", "ocultar").as_deref() == Some("true");
    let a = Rc::downgrade(app);
    card.add(&pieces::switch_with(
        Some("hide"),
        tr("Ocultar sozinha"),
        tr("Some quando uma janela chega nela e volta com o mouse na borda da tela."),
        hide,
        move |on| a.upgrade().iter().for_each(|a| a.save(&[("dock", "ocultar", if on { "true" } else { "false" })])),
    ));
    root.append(&card.0);
    root.append(&ui::text(tr("O resto fica em Configurações, Dock."), "set-note"));
    app.page(tr("Do seu jeito"), tr("Escolha onde a dock fica. Ela muda na hora, é só olhar."), &root);
}

/// A dock no lugar dela, em miniatura.
fn bar(side: &str, full: bool) -> gtk::Box {
    let standing = matches!(side, "esquerda" | "direita");
    let along = if full { gtk::Align::Fill } else { gtk::Align::Center };
    let (h, v) = match side {
        "em-cima" => (along, gtk::Align::Start),
        "esquerda" => (gtk::Align::Start, along),
        "direita" => (gtk::Align::End, along),
        _ => (along, gtk::Align::End),
    };
    let classes = ["mini-dock", if standing { "standing" } else { "lying" }, if full { "full" } else { "loose" }];
    gtk::Box::builder().css_classes(classes).halign(h).valign(v).hexpand(true).vexpand(true).build()
}
