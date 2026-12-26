//! Peças de interface no visual da Wind (WindDE, src/ui.rs e src/settings/mod.rs).

use crate::wind::clamp::Clamp;
use crate::wind::colors;
use crate::wind::i18n::tr;
use crate::wind::icon::Icon;
use crate::wind::look::Look;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::Cell;
use std::rc::Rc;

pub const COLUMN: i32 = 600;

thread_local! {
    static SCALE: Cell<f64> = const { Cell::new(1.0) };
}

/// Converte uma medida do desenho (tela de 1080 linhas) para o tamanho em uso.
pub fn px(n: i32) -> i32 {
    (n as f64 * SCALE.get()).round() as i32
}

/// Aplica a escala às medidas em px do CSS. Linhas de 1 e 2 px continuam finas, e "Px" fica como está.
fn scale_css(css: &str, k: f64, text: f64) -> String {
    let mut out = String::with_capacity(css.len() + 256);
    let mut rest = css;
    while let Some(at) = rest.find("px") {
        let head = &rest[..at];
        let start = head.rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |i| i + 1);
        out.push_str(&head[..start]);
        match head[start..].parse::<f64>() {
            Ok(n) if n > 2.0 => {
                let letter = head[..start].trim_end().ends_with("font-size:");
                out.push_str(&format!("{:.2}", n * k * if letter { text } else { 1.0 }));
            }
            _ => out.push_str(&head[start..]),
        }
        out.push_str("px");
        rest = &rest[at + 2..];
    }
    (out + rest).replace("Px", "px")
}

pub fn style(look: &Look) {
    let Some(display) = gdk::Display::default() else { return };
    let height = display.monitors().iter::<gdk::Monitor>().flatten().map(|m| m.geometry().height()).filter(|h| *h > 0).min();
    let k = ((height.unwrap_or(1080) as f64 / 1080.0).clamp(0.85, 1.0) * look.scale * 100.0).round() / 100.0;
    SCALE.set(k);
    let css = gtk::CssProvider::new();
    css.load_from_string(&format!(
        "{}{}:root {{ --w-font: \"{}\"; }}\n{}",
        colors::css(look.theme, look.accent),
        if look.contrast { colors::stronger(look.theme) } else { "" },
        if look.font.is_empty() { "Inter" } else { &look.font },
        scale_css(include_str!("../../dados/estilo.css"), k, look.text)
    ));
    gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    if let Some(s) = gtk::Settings::default() {
        if look.still {
            s.set_gtk_enable_animations(false);
        }
        // Vale para a janela do GTK de escolher um arquivo. Do GTK 4.20 em diante a propriedade é outra.
        let nick = if look.theme.is_dark() { "dark" } else { "light" };
        let new = s
            .find_property("gtk-interface-color-scheme")
            .and_then(|p| glib::EnumClass::with_type(p.value_type())?.to_value_by_nick(nick));
        if let Some(v) = new {
            s.set_property_from_value("gtk-interface-color-scheme", &v);
        }
        // Sem "hinting", como na Wind: em letra pequena ele apaga o pingo do i.
        s.set_property("gtk-font-rendering", gtk::FontRendering::Manual);
        s.set_gtk_xft_antialias(1);
        s.set_gtk_xft_hinting(0);
        s.set_gtk_xft_hintstyle(Some("hintnone"));
    }
}

pub fn label(text: &str, class: &str) -> gtk::Label {
    gtk::Label::builder().label(text).css_classes([class]).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build()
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

pub fn column() -> gtk::Box {
    gtk::Box::builder().orientation(gtk::Orientation::Vertical).build()
}

pub fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

pub fn icon_button(icon: &str, size: i32, tip: &str, class: &str) -> gtk::Button {
    let b = gtk::Button::builder().child(&Icon::new(icon, size)).tooltip_text(tip).css_classes([class]).valign(gtk::Align::Center).build();
    b.update_property(&[gtk::accessible::Property::Label(tip)]);
    b
}

pub fn pill(text: &str, strong: bool) -> gtk::Button {
    let b = gtk::Button::builder().label(text).css_classes(["pill-button"]).valign(gtk::Align::Center).build();
    if strong {
        b.add_css_class("strong");
    }
    b
}

/// Bloco de linhas, separadas por um traço fino.
#[derive(Clone)]
pub struct Card(pub gtk::Box);

impl Card {
    pub fn new() -> Self {
        let c = column();
        c.add_css_class("set-card");
        Card(c)
    }

    pub fn add(&self, w: &impl IsA<gtk::Widget>) {
        if self.0.first_child().is_some() {
            let line = gtk::Box::builder().css_classes(["set-line"]).build();
            w.bind_property("visible", &line, "visible").sync_create().build();
            self.0.append(&line);
        }
        self.0.append(w);
    }
}

/// Linha com o que estiver à esquerda, texto, explicação e o que estiver à direita.
pub fn row(start: Option<&gtk::Widget>, title: &str, detail: &str, end: Option<&gtk::Widget>) -> gtk::Box {
    let line = gtk::Box::builder().spacing(px(14)).css_classes(["set-row"]).build();
    if let Some(s) = start {
        line.append(s);
    }
    let texts = column();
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
    let i = Icon::new(name, px(20));
    i.add_css_class("set-dim");
    i.upcast()
}

/// Linha com chave. Vale clicar em qualquer ponto dela.
pub fn switch(icon: &str, title: &str, detail: &str, on: bool, f: impl Fn(bool) + 'static) -> gtk::Box {
    let s = gtk::Switch::builder().active(on).valign(gtk::Align::Center).build();
    s.update_property(&[gtk::accessible::Property::Label(title)]);
    s.connect_active_notify(move |s| f(s.is_active()));
    let line = row(Some(&dim_icon(icon)), title, detail, Some(s.upcast_ref()));
    let click = gtk::GestureClick::new();
    click.connect_released(move |g, _, x, y| {
        // A chave cuida do próprio clique.
        let on_switch = g.widget().and_then(|w| w.pick(x, y, gtk::PickFlags::DEFAULT)).is_some_and(|w| w == s || w.is_ancestor(&s));
        if !on_switch {
            s.set_active(!s.is_active());
        }
    });
    line.add_controller(click);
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

/// Uma opção: como aparece e se é a atual.
pub type Options = Vec<(String, bool)>;

/// Linha que mostra o valor atual e abre a lista de opções.
pub fn choice(icon: &str, title: &str, detail: &str, value: &str, options: Options, pick: impl Fn(usize) + 'static) -> gtk::Button {
    let end = gtk::Box::builder().spacing(px(7)).css_classes(["set-value"]).build();
    let text = gtk::Label::builder().label(value).ellipsize(gtk::pango::EllipsizeMode::End).build();
    end.append(&text);
    end.append(&Icon::new("up-down", px(17)));
    let line = row(Some(&dim_icon(icon)), title, detail, Some(end.upcast_ref()));
    let button = gtk::Button::builder().child(&line).css_classes(["set-choice"]).build();
    button.update_property(&[gtk::accessible::Property::Label(&format!("{title}: {value}"))]);
    let pick = Rc::new(pick);
    let options = Rc::new(std::cell::RefCell::new(options));
    button.connect_clicked(move |_| {
        let list = column();
        let pop = gtk::Popover::builder().child(&list).has_arrow(false).css_classes(["wind-menu"]).build();
        for (i, (name, now)) in options.borrow().iter().enumerate() {
            let line = gtk::Box::builder().spacing(px(24)).build();
            let l = label(name, "menu-text");
            l.set_hexpand(true);
            line.append(&l);
            let check = Icon::new("check", px(16));
            check.set_opacity(if *now { 1.0 } else { 0.0 });
            line.append(&check);
            let b = gtk::Button::builder().child(&line).css_classes(["menu-row"]).build();
            let (p, pick, text, name, options) = (pop.downgrade(), pick.clone(), text.clone(), name.clone(), options.clone());
            b.connect_clicked(move |_| {
                p.upgrade().iter().for_each(|p| p.popdown());
                text.set_label(&name);
                options.borrow_mut().iter_mut().enumerate().for_each(|(k, o)| o.1 = k == i);
                pick(i);
            });
            list.append(&b);
        }
        pop.set_parent(&end);
        pop.connect_closed(|p| {
            let p = p.clone();
            glib::idle_add_local_once(move || p.unparent());
        });
        pop.popup();
    });
    button
}

/// Janela sem barra de título do sistema: os botões dela fazem parte do conteúdo.
pub fn window(app: &gtk::Application, title: &str, size: (i32, i32)) -> gtk::ApplicationWindow {
    let w = gtk::ApplicationWindow::builder().application(app).title(title).css_classes(["wind-popup", "wind-settings"]).build();
    // O tamanho inclui a margem da sombra: 40 px em cada sentido.
    w.set_default_size(px(size.0) + 40, if size.1 > 0 { px(size.1) + 40 } else { -1 });
    w.set_titlebar(Some(&gtk::Box::builder().visible(false).build()));
    let keys = gtk::ShortcutController::new();
    keys.set_scope(gtk::ShortcutScope::Global);
    let close = gtk::CallbackAction::new(|w, _| {
        w.downcast_ref::<gtk::Window>().iter().for_each(|w| w.close());
        glib::Propagation::Stop
    });
    keys.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string("<Control>w|<Control>q"), Some(close)));
    w.add_controller(keys);
    w
}

/// Os três botões da janela, do lado escolhido na Wind.
pub fn window_buttons(w: &gtk::ApplicationWindow, left: bool) -> gtk::Box {
    let b = gtk::Box::builder().css_classes(["set-buttons"]).valign(gtk::Align::Start).build();
    b.set_halign(if left { gtk::Align::Start } else { gtk::Align::End });
    let mut all: Vec<(&str, &str, fn(&gtk::ApplicationWindow))> = vec![
        ("minus", tr("Minimizar"), |w| w.minimize()),
        ("square", tr("Maximizar"), |w| if w.is_maximized() { w.unmaximize() } else { w.maximize() }),
        ("close", tr("Fechar"), |w| w.close()),
    ];
    if left {
        all.reverse();
    }
    for (icon, tip, f) in all {
        let button = icon_button(icon, px(18), tip, "set-window");
        button.set_focus_on_click(false);
        let w = w.downgrade();
        button.connect_clicked(move |_| w.upgrade().iter().for_each(f));
        b.append(&button);
    }
    b
}

/// Conteúdo que rola, com a largura máxima da Wind.
pub fn scroll(page: &gtk::Box) -> gtk::ScrolledWindow {
    page.add_css_class("set-page");
    page.set_valign(gtk::Align::Start);
    gtk::ScrolledWindow::builder()
        .child(&Clamp::new(page, px(COLUMN)))
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build()
}

pub fn head(text: &str) -> gtk::Label {
    label(text, "set-head")
}

/// "1,6 GB", com a vírgula do idioma.
pub fn size(bytes: u64) -> String {
    let (n, unit) = match bytes {
        0..1_000_000 => (bytes as f64 / 1e3, "KB"),
        1_000_000..1_000_000_000 => (bytes as f64 / 1e6, "MB"),
        _ => (bytes as f64 / 1e9, "GB"),
    };
    let t = if n < 10.0 && unit != "KB" { format!("{n:.1}") } else { format!("{n:.0}") };
    let t = if crate::wind::i18n::portuguese() { t.replace('.', ",") } else { t };
    format!("{t}\u{a0}{unit}")
}
