//! O que esta janela tem a mais que as peças comuns da Wind (`wind-ui`): linhas com caixa de marcar ou desenho, textos que
//! quebram e o espaço um pouco mais justo.

use gtk::gdk;
use gtk::prelude::*;
use std::cell::OnceCell;
use wind_ui::icon::{Icon, Shape};
use wind_ui::pieces;
pub use wind_ui::pieces::{Card, clear, label};
pub use wind_ui::style::px;

thread_local! {
    static STYLE: OnceCell<gtk::CssProvider> = const { OnceCell::new() };
}

/// Os ajustes desta janela, por cima do estilo da Wind.
pub fn style() {
    let Some(display) = gdk::Display::default() else { return };
    STYLE.with(|s| {
        let css = s.get_or_init(gtk::CssProvider::new);
        css.load_from_string(&wind_ui::style::scale_css(include_str!("style.css")));
        gtk::style_context_add_provider_for_display(&display, css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    });
}

/// Um ícone da Wind, ou um dos que só existem aqui.
pub fn icon(name: &str, size: i32) -> Icon {
    let own = match name {
        "download" => "M12 4 V15 M7.5 10.5 L12 15 L16.5 10.5 M4.5 16.5 V18 A1.5 1.5 0 0 0 6 19.5 H18 A1.5 1.5 0 0 0 19.5 18 V16.5",
        "film" => {
            "M5.5 5 H18.5 A1.5 1.5 0 0 1 20 6.5 V17.5 A1.5 1.5 0 0 1 18.5 19 H5.5 A1.5 1.5 0 0 1 4 17.5 V6.5 A1.5 1.5 0 0 1 5.5 5 Z M8 5 V19 M16 5 V19 M4 9.7 H8 M4 14.3 H8 M16 9.7 H20 M16 14.3 H20"
        }
        _ => return Icon::new(name, size),
    };
    let i = Icon::new("", size);
    i.set_shape(&Shape { stroke: own.into(), ..Default::default() });
    i
}

pub fn column(gap: i32) -> gtk::Box {
    gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(px(gap)).build()
}

pub fn line(gap: i32) -> gtk::Box {
    gtk::Box::builder().spacing(px(gap)).build()
}

/// Texto que quebra a linha em vez de alargar a janela.
pub fn text(content: &str, class: &str) -> gtk::Label {
    let l = pieces::note(content);
    l.set_css_classes(&[class]);
    l.set_natural_wrap_mode(gtk::NaturalWrapMode::None);
    l
}

pub fn button(name: &str, strong: bool) -> gtk::Button {
    let b = gtk::Button::builder().label(name).css_classes(["pill-button"]).valign(gtk::Align::Center).build();
    if strong {
        b.add_css_class("strong");
    }
    b
}

/// Linha com o que estiver à esquerda, título, explicação e o que estiver à direita.
pub struct Row {
    pub root: gtk::Box,
    detail: gtk::Label,
}

pub fn row(start: Option<&gtk::Widget>, title: &str, detail: &str, end: Option<&gtk::Widget>) -> Row {
    let root = pieces::row(None, title, "", end);
    let texts = root.first_child().and_downcast::<gtk::Box>().expect("a linha começa pelos textos");
    let d = text(detail, "set-detail");
    d.set_visible(!detail.is_empty());
    texts.append(&d);
    if let Some(s) = start {
        root.prepend(s);
    }
    Row { root, detail: d }
}

impl Row {
    pub fn say(&self, text: &str) {
        self.detail.set_label(text);
        self.detail.set_visible(!text.is_empty());
    }
}

/// Ícone apagado, para o começo de uma linha.
pub fn dim_icon(name: &str) -> gtk::Widget {
    let i = icon(name, px(20));
    i.add_css_class("set-dim");
    i.upcast()
}

/// Quadrado com um desenho neutro, no lugar do ícone do que não é aplicativo.
pub fn tile(name: &str, class: &str) -> gtk::Widget {
    let t = gtk::CenterBox::builder().css_classes(["drawing", class]).valign(gtk::Align::Center).build();
    t.set_center_widget(Some(&icon(name, px(20))));
    t.upcast()
}

/// Caixa de marcar. Vale clicar em qualquer ponto da linha onde ela está.
pub fn tick(row: &Row, name: &str, on: bool, f: impl Fn(bool) + 'static) {
    let c = gtk::ToggleButton::builder()
        .active(on)
        .valign(gtk::Align::Center)
        .css_classes(["tick"])
        .accessible_role(gtk::AccessibleRole::Checkbox);
    let c = c.child(&Icon::new("check", px(15))).build();
    let say = |c: &gtk::ToggleButton| {
        let state = if c.is_active() { gtk::AccessibleTristate::True } else { gtk::AccessibleTristate::False };
        c.update_state(&[gtk::accessible::State::Checked(state)]);
    };
    c.update_property(&[gtk::accessible::Property::Label(name)]);
    say(&c);
    c.connect_toggled(move |c| {
        say(c);
        f(c.is_active())
    });
    row.root.append(&c);
    let click = gtk::GestureClick::new();
    let own = c.downgrade();
    click.connect_released(move |g, _, x, y| {
        let Some(c) = own.upgrade() else { return };
        // A caixa cuida do próprio clique.
        if !g.widget().and_then(|w| w.pick(x, y, gtk::PickFlags::DEFAULT)).is_some_and(|w| w == c || w.is_ancestor(&c)) {
            c.activate();
        }
    });
    row.root.add_controller(click);
}
