//! A janela pequena das perguntas: um desenho e um título em cima, os detalhes no meio e dois botões embaixo.
//! É a mesma para os programas de Windows e para os de Linux.

use crate::ui::{self, Card, px};
use gtk::glib;
use gtk::prelude::*;

#[derive(Clone)]
pub struct Sheet {
    pub window: gtk::ApplicationWindow,
    body: gtk::Box,
}

impl Sheet {
    pub fn new(app: &gtk::Application, title: &str) -> Self {
        let window = wind_ui::window::new(app, title, (px(464), 0));
        window.set_default_size(px(464) + 40, -1);
        window.set_resizable(false);
        let body = ui::column();
        body.add_css_class("open");
        wind_ui::window::Titlebar::new(&window, wind_ui::window::Controls::Close).follow();
        window.set_child(Some(&body));
        let keys = gtk::EventControllerKey::new();
        let w = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                w.upgrade().iter().for_each(|w| w.close());
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
        Sheet { window, body }
    }

    /// Começa outra pergunta na mesma janela.
    pub fn start(&self, picture: &gtk::Widget, title: &str, lines: &[&str]) {
        ui::clear(&self.body);
        let head = gtk::Box::builder().spacing(px(16)).build();
        picture.set_valign(gtk::Align::Start);
        head.append(picture);
        let texts = ui::column();
        texts.set_valign(gtk::Align::Center);
        let t = ui::wrapped(title, "open-name");
        t.set_lines(3);
        t.set_ellipsize(gtk::pango::EllipsizeMode::End);
        texts.append(&t);
        lines.iter().filter(|l| !l.is_empty()).for_each(|l| texts.append(&ui::wrapped(l, "open-maker")));
        head.append(&texts);
        self.body.append(&head);
    }

    /// Troca o título e o texto sem mexer no resto.
    pub fn retitle(&self, title: &str, line: &str) {
        let mut texts = [Some(title), Some(line)].into_iter();
        wind_ui::pieces::walk(self.body.upcast_ref(), &mut |w| {
            if let Some(l) = w.downcast_ref::<gtk::Label>().filter(|l| l.has_css_class("open-name") || l.has_css_class("open-maker")) {
                l.set_label(texts.next().flatten().unwrap_or_default());
            }
        });
    }

    pub fn card(&self) -> Card {
        let card = Card::new();
        card.0.set_margin_top(px(20));
        self.body.append(&card.0);
        card
    }

    pub fn add(&self, w: &impl IsA<gtk::Widget>) {
        self.body.append(w);
    }

    /// O botão da direita é o principal. O foco começa no da esquerda, para um Enter sem querer não confirmar.
    pub fn buttons(&self, no: &str, yes: &str, on_no: impl Fn() + 'static, on_yes: impl Fn() + 'static) {
        let line = gtk::Box::builder().spacing(px(12)).homogeneous(true).margin_top(px(22)).build();
        let (a, b) = (ui::pill(no, false), ui::pill(yes, true));
        a.connect_clicked(move |_| on_no());
        b.connect_clicked(move |_| on_yes());
        line.append(&a);
        line.append(&b);
        self.body.append(&line);
        a.grab_focus();
    }

    /// Um botão só, da largura da janela.
    pub fn button(&self, text: &str, f: impl Fn() + 'static) {
        let b = ui::pill(text, true);
        b.set_margin_top(px(22));
        b.connect_clicked(move |_| f());
        self.body.append(&b);
        b.grab_focus();
    }

    /// Para usar como ação de um botão.
    pub fn closer(&self) -> impl Fn() + 'static {
        let w = self.window.downgrade();
        move || w.upgrade().iter().for_each(|w| w.close())
    }
}

pub fn badge(icon: &str) -> gtk::Widget {
    let b = gtk::Box::builder().css_classes(["ask-badge"]).halign(gtk::Align::Center).valign(gtk::Align::Start).build();
    let i = ui::icon(icon, px(22));
    i.set_hexpand(true);
    b.append(&i);
    b.set_hexpand(false);
    b.upcast()
}

/// Nome para mostrar a partir do nome do arquivo: "SuperTuxKart-1.5-installer-x86_64.exe" vira "SuperTuxKart".
pub fn name_from(file: &str) -> String {
    const NOISE: [&str; 24] = [
        "setup", "installer", "install", "instalador", "win", "win32", "win64", "windows", "x64", "x86", "x86_64", "amd64", "i386", "64", "32",
        "64bit", "32bit", "linux", "portable", "release", "latest", "stable", "glibc", "gnu",
    ];
    let lower = file.to_lowercase();
    let end = [".exe", ".msi", ".appimage", ".deb", ".run", ".sh", ".bin"].iter().find(|e| lower.ends_with(*e)).map_or(file.len(), |e| file.len() - e.len());
    let stem = file.get(..end).unwrap_or(file).replace("x86_64", "x64").replace("X86_64", "x64");
    let words = stem.split(['-', '_', ' ']).flat_map(|w| {
        // "npp.8.9.Installer" se divide nos pontos; "1.5" e "v1.5" são versões.
        if w.contains('.') { w.split('.').collect::<Vec<_>>() } else { vec![w] }
    });
    let version = |w: &str| w.trim_start_matches(['v', 'V']).starts_with(|c: char| c.is_ascii_digit());
    let mut out: Vec<&str> = Vec::new();
    for w in words.filter(|w| !w.is_empty()) {
        if version(w) && !out.is_empty() {
            break;
        }
        if !NOISE.contains(&w.to_lowercase().as_str()) {
            out.push(w);
        }
    }
    let name = crate::pe::plain(&out.join(" "));
    if name.is_empty() { crate::pe::plain(file) } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_a_partir_do_arquivo() {
        assert_eq!(name_from("SuperTuxKart-1.5-installer-x86_64.exe"), "SuperTuxKart");
        assert_eq!(name_from("npp.8.9.9.1.Installer.x64.exe"), "npp");
        assert_eq!(name_from("setup.exe"), "setup.exe");
        assert_eq!(name_from("Meu Jogo.exe"), "Meu Jogo");
        assert_eq!(name_from("Antigravity-x86_64.AppImage"), "Antigravity");
        assert_eq!(name_from("7z2606-x64.exe"), "7z2606");
    }
}
