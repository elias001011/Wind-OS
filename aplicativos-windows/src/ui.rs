//! As peças que faltam na wind-ui: linhas com qualquer desenho à esquerda, linhas que são botões e tamanhos de arquivo.

use gtk::gdk;
use gtk::prelude::*;
use wind_ui::icon::{Icon, Shape};
use wind_ui::{i18n, pieces, style};

pub use wind_ui::pieces::{Card, choice, clear, head, icon_button, label, page as column};
pub use wind_ui::style::px;

/// O que é só deste aplicativo, por cima do estilo comum.
pub fn style() {
    let Some(display) = gdk::Display::default() else { return };
    let css = gtk::CssProvider::new();
    let load = |css: &gtk::CssProvider| css.load_from_string(&style::scale_css(include_str!("../dados/estilo.css")));
    load(&css);
    gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    wind_ui::on_change(move || load(&css));
}

/// Ícone da wind-ui, ou um dos que ela ainda não tem.
pub fn icon(name: &str, size: i32) -> Icon {
    let i = Icon::new(name, size);
    own(&i, name);
    i
}

pub fn own(i: &Icon, name: &str) {
    let stroke = match name {
        "lines" => "M6 7 H18 M6 12 H18 M6 17 H13",
        "terminal" => "M5 7.5 L10 12 L5 16.5 M12.5 17 H19",
        "shield" => "M12 3.5 L19 6.2 V11.5 C19 16 16 19.2 12 20.7 C8 19.2 5 16 5 11.5 V6.2 Z",
        "bag" => "M5 8.5 H19 L18.2 19.5 H5.8 Z M8.5 8.5 V7.5 A3.5 3.5 0 0 1 15.5 7.5 V8.5",
        "download" => "M12 4 V15 M7.5 10.8 L12 15.2 L16.5 10.8 M5 19.5 H19",
        _ => return,
    };
    i.set_shape(&Shape { stroke: stroke.into(), ..Default::default() });
}

/// Texto que quebra a linha em vez de alargar a janela.
pub fn wrapped(text: &str, class: &str) -> gtk::Label {
    let l = label(text, class);
    l.set_wrap(true);
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    l.set_ellipsize(gtk::pango::EllipsizeMode::None);
    l.set_max_width_chars(1);
    l.set_hexpand(true);
    l
}

pub fn pill(text: &str, strong: bool) -> gtk::Button {
    let b = gtk::Button::builder().label(text).css_classes(["pill-button"]).valign(gtk::Align::Center).build();
    if strong {
        b.add_css_class("strong");
    }
    b
}

/// Linha com o que estiver à esquerda, texto, explicação e o que estiver à direita.
pub fn row(start: Option<&gtk::Widget>, title: &str, detail: &str, end: Option<&gtk::Widget>) -> gtk::Box {
    let line = gtk::Box::builder().spacing(px(14)).css_classes(["set-row"]).build();
    if let Some(s) = start {
        line.append(s);
    }
    let texts = column();
    texts.add_css_class("set-texts");
    texts.set_valign(gtk::Align::Center);
    texts.set_hexpand(true);
    texts.append(&label(title, "set-text"));
    if !detail.is_empty() {
        texts.append(&wrapped(detail, "set-detail"));
    }
    line.append(&texts);
    if let Some(e) = end {
        line.append(e);
    }
    line
}

pub fn dim_icon(name: &str) -> gtk::Widget {
    let i = icon(name, px(20));
    i.add_css_class("set-dim");
    i.upcast()
}

/// Linha com chave.
pub fn switch(icon: &str, title: &str, detail: &str, on: bool, f: impl Fn(bool) + 'static) -> gtk::Box {
    let line = pieces::switch_with(Some(icon), title, detail, on, f);
    pieces::find::<Icon>(line.upcast_ref()).iter().for_each(|i| own(i, icon));
    line
}

/// Linha que é um botão: leva a outra página ou faz alguma coisa.
pub fn action(start: Option<&gtk::Widget>, title: &str, detail: &str, end: &str, f: impl Fn() + 'static) -> gtk::Button {
    let arrow = dim_icon(end);
    let b = gtk::Button::builder().child(&row(start, title, detail, Some(&arrow))).css_classes(["set-choice"]).build();
    b.update_property(&[gtk::accessible::Property::Label(title)]);
    b.connect_clicked(move |_| f());
    b
}

/// "1,6 GB", com a vírgula do idioma.
pub fn size(bytes: u64) -> String {
    let (n, unit) = match bytes {
        0..1_000_000 => (bytes as f64 / 1e3, "KB"),
        1_000_000..1_000_000_000 => (bytes as f64 / 1e6, "MB"),
        _ => (bytes as f64 / 1e9, "GB"),
    };
    let t = if n < 10.0 && unit != "KB" { format!("{n:.1}") } else { format!("{n:.0}") };
    let t = if i18n::portuguese() { t.replace('.', ",") } else { t };
    format!("{t}\u{a0}{unit}")
}
