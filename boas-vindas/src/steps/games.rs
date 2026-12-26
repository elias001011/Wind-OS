//! Aplicativos de jogos. Nada vem marcado, e cada um mostra de onde vem.

use crate::app::App;
use crate::i18n::tr;
use crate::ui::{self, Card, px};
use crate::{apps, system};
use gtk::prelude::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Os ícones de verdade dos aplicativos, um conjunto só para o sistema inteiro, pelo nome no catálogo.
const ICONS: &str = "/usr/share/windos/catalogo/icones";

/// O mesmo lado dos desenhos neutros (`.tile`).
const SIZE: i32 = 38;

pub fn picture(id: &str) -> gtk::Widget {
    let file = ["svg", "png"].iter().map(|end| std::path::Path::new(ICONS).join(format!("{id}.{end}"))).find(|f| f.exists());
    if let Some(f) = file {
        // Um ícone menor que o espaço fica no tamanho dele, sem esticar.
        let own = gtk::gdk::Texture::from_filename(&f).map_or(SIZE, |t| if f.extension() == Some("svg".as_ref()) { SIZE } else { t.width() });
        let icon = gtk::Image::builder().gicon(&gtk::gio::FileIcon::new(&gtk::gio::File::for_path(f))).css_classes(["app-icon"]);
        let icon = icon.pixel_size(own.min(SIZE)).halign(gtk::Align::Center).valign(gtk::Align::Center).overflow(gtk::Overflow::Hidden).build();
        // A mesma largura para todos, para os nomes ficarem alinhados.
        let place = gtk::CenterBox::builder().width_request(SIZE).build();
        place.set_center_widget(Some(&icon));
        return place.upcast();
    }
    // Drivers e codecs não são aplicativos: levam um desenho neutro.
    let drawn = match id {
        "nvidia" | "broadcom" => "chip",
        "codecs" => "film",
        _ => "package",
    };
    ui::tile(drawn, "")
}

fn source_name(id: &str) -> &'static str {
    match id {
        "debian" => "Debian",
        "flathub" => "Flathub",
        _ => tr("Site oficial"),
    }
}

fn badge(source: &str) -> gtk::Widget {
    let b = ui::line(7);
    b.add_css_class("badge");
    b.set_valign(gtk::Align::Center);
    b.append(&gtk::Box::builder().css_classes(["badge-dot", source]).valign(gtk::Align::Center).build());
    b.append(&gtk::Label::new(Some(source_name(source))));
    b.upcast()
}

pub fn build(app: &Rc<App>) {
    let root = ui::column(0);
    #[cfg(debug_assertions)]
    let all = if crate::example::on() { crate::example::apps() } else { apps::offered() };
    #[cfg(not(debug_assertions))]
    let all = apps::offered();

    // Do nome para a origem e o tamanho.
    let picked: Rc<RefCell<BTreeMap<String, (String, u64)>>> = Rc::default();
    for p in &app.plan.borrow().apps {
        let (id, source) = p.split_once(':').unwrap_or((p, ""));
        let bytes = all.iter().find(|a| a.id == id).and_then(|a| a.sources.iter().find(|s| s.id == source)).and_then(|s| s.bytes);
        picked.borrow_mut().insert(id.into(), (source.into(), bytes.unwrap_or(0)));
    }
    let sum = ui::text(" ", "note");
    let changed = {
        let (picked, sum, app) = (picked.clone(), sum.clone(), Rc::downgrade(app));
        Rc::new(move || {
            let all = picked.borrow();
            let bytes: u64 = all.values().map(|v| v.1).sum();
            sum.set_label(&match (all.len(), bytes) {
                (0, _) => tr("Nada marcado. Dá para instalar depois, pela loja.").to_string(),
                (1, 0) => tr("1 escolhido").into(),
                (n, 0) => tf!("{} escolhidos", n),
                (1, b) => tf!("1 escolhido, cerca de {} para baixar", system::size(b)),
                (n, b) => tf!("{} escolhidos, cerca de {} para baixar", n, system::size(b)),
            });
            app.upgrade().iter().for_each(|a| a.plan.borrow_mut().apps = all.iter().map(|(id, (s, _))| format!("{id}:{s}")).collect());
        })
    };
    let card = Card::new();
    for a in all {
        let source = &a.sources[0];
        let row = ui::row(Some(&picture(&a.id)), &a.name, &a.about, Some(&badge(&source.id)));
        if a.installed {
            row.root.remove(&row.root.last_child().unwrap());
            row.root.append(&ui::label(tr("Já instalado"), "value"));
        } else {
            let on = picked.borrow().contains_key(&a.id);
            let (picked, changed, source) = (picked.clone(), changed.clone(), source.clone());
            let id = a.id.clone();
            ui::tick(&row, &a.name, on, move |on| {
                if on {
                    picked.borrow_mut().insert(id.clone(), (source.id.clone(), source.bytes.unwrap_or(0)));
                } else {
                    picked.borrow_mut().remove(&id);
                }
                changed();
            });
        }
        card.add(&row.root);
    }
    root.append(&card.0);
    root.append(&sum);
    changed();
    sum.set_margin_bottom(px(2));
    app.page(tr("Para jogar"), tr("Marque o que quiser instalar. O selo diz de onde cada um vem."), &root);
}
