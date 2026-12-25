//! Peças da janela, no visual da Wind.

use super::colors::{self, ACCENTS, hex};
use super::icon::Icon;
use crate::prefs::Look;
use gtk::prelude::*;
use gtk::{gdk, glib, pango};
use std::cell::{Cell, RefCell};

thread_local! {
    static SCALE: Cell<f64> = const { Cell::new(1.0) };
    static STYLE: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

/// Converte uma medida do desenho (tela de 1080 linhas) para o tamanho em uso.
pub fn px(n: i32) -> i32 {
    (n as f64 * SCALE.get()).round() as i32
}

/// Área da menor tela ligada.
fn screen() -> (i32, i32) {
    let all = gdk::Display::default().map(|d| d.monitors());
    let sizes = all.iter().flat_map(|m| m.iter::<gdk::Monitor>().flatten().map(|m| (m.geometry().width(), m.geometry().height())));
    sizes.filter(|(w, h)| *w > 0 && *h > 0).min_by_key(|(_, h)| *h).unwrap_or((1920, 1080))
}

/// Em telas baixas tudo diminui um pouco, como na Wind.
fn fit(screen: (i32, i32), wish: f64) -> f64 {
    let base = (screen.1 as f64 / 1080.0).clamp(0.85, 1.0) * wish.clamp(0.5, 2.5);
    let most = f64::min((screen.1 as f64 - 110.0) / 620.0, (screen.0 as f64 - 40.0) / 800.0).max(0.5);
    (base.min(most) * 100.0).round() / 100.0
}

/// Aplica a escala às medidas em px. Linhas de 1 e 2 px continuam finas, e "Px" fica como está.
fn scale_css(css: &str) -> String {
    let k = SCALE.get();
    let mut out = String::with_capacity(css.len() + 256);
    let mut rest = css;
    while let Some(at) = rest.find("px") {
        let head = &rest[..at];
        let start = head.rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |i| i + 1);
        out.push_str(&head[..start]);
        match head[start..].parse::<f64>() {
            Ok(n) if n > 2.0 => out.push_str(&format!("{:.2}", n * k)),
            _ => out.push_str(&head[start..]),
        }
        out.push_str("px");
        rest = &rest[at + 2..];
    }
    (out + rest).replace("Px", "px")
}

pub fn style(look: &Look) {
    let Some(display) = gdk::Display::default() else { return };
    SCALE.set(fit(screen(), look.scale));
    let css = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    STYLE.replace(Some(css));
    recolor(look);
    if let Some(s) = gtk::Settings::default() {
        s.set_property("gtk-font-rendering", gtk::FontRendering::Manual);
        s.set_gtk_xft_antialias(1);
        s.set_gtk_xft_hinting(0);
        s.set_gtk_xft_hintstyle(Some("hintnone"));
    }
}

/// Troca as cores na hora, sem refazer a janela.
pub fn recolor(look: &Look) {
    let dots: String = ACCENTS.iter().skip(1).map(|a| format!(".dot.{} {{ background-color: {}; }}\n", a.id, hex(a.rgb(true)))).collect();
    let font = if look.font.is_empty() { "Inter" } else { &look.font };
    STYLE.with_borrow(|css| {
        if let Some(css) = css {
            css.load_from_string(&format!(
                "{}:root {{ --w-font: \"{font}\"; }}\n{}{dots}",
                colors::css(look.theme, look.accent),
                scale_css(include_str!("style.css")),
            ));
        }
    });
}

pub fn column(gap: i32) -> gtk::Box {
    gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(px(gap)).build()
}

pub fn line(gap: i32) -> gtk::Box {
    gtk::Box::builder().spacing(px(gap)).build()
}

pub fn label(text: &str, class: &str) -> gtk::Label {
    gtk::Label::builder().label(text).css_classes([class]).xalign(0.0).ellipsize(pango::EllipsizeMode::End).build()
}

/// Texto que quebra a linha em vez de alargar a janela.
pub fn text(content: &str, class: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(content)
        .css_classes([class])
        .xalign(0.0)
        .wrap(true)
        .natural_wrap_mode(gtk::NaturalWrapMode::None)
        .max_width_chars(1)
        .hexpand(true)
        .build()
}

pub fn button(name: &str, strong: bool) -> gtk::Button {
    let b = gtk::Button::builder().label(name).css_classes(["pill"]).valign(gtk::Align::Center).build();
    if strong {
        b.add_css_class("strong");
    }
    b
}

pub fn icon_button(icon: &str, size: i32, tip: &str, class: &str) -> gtk::Button {
    let b =
        gtk::Button::builder().child(&Icon::new(icon, px(size))).tooltip_text(tip).css_classes([class]).valign(gtk::Align::Center).build();
    b.update_property(&[gtk::accessible::Property::Label(tip)]);
    b
}

/// Bloco de linhas, separadas por um traço fino que some junto com a linha dele.
#[derive(Clone)]
pub struct Card(pub gtk::Box);

impl Card {
    pub fn new() -> Self {
        let b = column(0);
        b.add_css_class("card");
        Card(b)
    }

    pub fn add(&self, w: &impl IsA<gtk::Widget>) {
        if self.0.first_child().is_some() {
            let line = gtk::Box::builder().css_classes(["thin"]).build();
            w.bind_property("visible", &line, "visible").sync_create().build();
            self.0.append(&line);
        }
        self.0.append(w);
    }
}

/// Linha com o que estiver à esquerda, título, explicação e o que estiver à direita.
pub struct Row {
    pub root: gtk::Box,
    pub detail: gtk::Label,
}

pub fn row(start: Option<&gtk::Widget>, title: &str, detail: &str, end: Option<&gtk::Widget>) -> Row {
    let root = line(14);
    root.add_css_class("row");
    if let Some(s) = start {
        root.append(s);
    }
    let texts = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).hexpand(true).build();
    texts.append(&label(title, "title"));
    let d = text(detail, "detail");
    d.set_visible(!detail.is_empty());
    texts.append(&d);
    root.append(&texts);
    if let Some(e) = end {
        root.append(e);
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
    let i = Icon::new(name, px(20));
    i.add_css_class("dim");
    i.upcast()
}

/// Quadrado colorido com o desenho do aplicativo, igual ao do instalador.
pub fn tile(icon: &str, class: &str) -> gtk::Widget {
    let t = gtk::CenterBox::builder().css_classes(["tile", class]).valign(gtk::Align::Center).build();
    t.set_center_widget(Some(&Icon::new(icon, px(20))));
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
    follow_click(&row.root, &c);
}

pub fn switch(row: &Row, name: &str, on: bool, f: impl Fn(bool) + 'static) {
    let s = gtk::Switch::builder().active(on).valign(gtk::Align::Center).build();
    s.update_property(&[gtk::accessible::Property::Label(name)]);
    s.connect_active_notify(move |s| f(s.is_active()));
    row.root.append(&s);
    follow_click(&row.root, &s);
}

fn follow_click(root: &gtk::Box, target: &impl IsA<gtk::Widget>) {
    let click = gtk::GestureClick::new();
    let target: glib::WeakRef<gtk::Widget> = target.upcast_ref::<gtk::Widget>().downgrade();
    click.connect_released(move |g, _, x, y| {
        let Some(t) = target.upgrade().filter(|t| t.is_sensitive()) else { return };
        // O próprio controle cuida do clique nele.
        let own = g.widget().and_then(|w| w.pick(x, y, gtk::PickFlags::DEFAULT)).is_some_and(|w| w == t || w.is_ancestor(&t));
        if !own {
            t.activate();
        }
    });
    root.add_controller(click);
}

pub fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_fits_small_screens() {
        assert_eq!(fit((1920, 1080), 1.0), 1.0);
        for s in [(1366, 768), (1280, 720), (1024, 600)] {
            let k = fit(s, 2.0);
            assert!(620.0 * k <= s.1 as f64 - 100.0 && 800.0 * k <= s.0 as f64, "{s:?} {k}");
        }
    }

    #[test]
    fn css_changes_only_the_measures() {
        SCALE.set(0.5);
        assert_eq!(scale_css("a{b:10px 1px;c:0.4;d:20Px}"), "a{b:5.00px 1px;c:0.4;d:20px}");
        SCALE.set(1.0);
    }
}
