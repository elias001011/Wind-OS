//! Ícones: os de dentro dos programas de Windows, os dos aplicativos do sistema e um genérico para quem não tem.

use crate::ui;
use wind_ui::icon::Icon;
use crate::pe::{self, Picture};
use gio_unix::DesktopAppInfo;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::path::{Path, PathBuf};

fn texture(p: Picture) -> Option<gdk::Texture> {
    match p {
        Picture::Png(d) => gdk::Texture::from_bytes(&glib::Bytes::from_owned(d)).ok(),
        Picture::Dots(w, h, d) => {
            let bytes = glib::Bytes::from_owned(d);
            Some(gdk::MemoryTexture::new(w as i32, h as i32, gdk::MemoryFormat::R8g8b8a8, &bytes, w * 4).upcast())
        }
    }
}

/// Quadro com o desenho de um programa sem ícone.
fn plain(size: i32) -> gtk::Widget {
    let b = gtk::Box::builder().css_classes(["no-icon"]).width_request(size).height_request(size).valign(gtk::Align::Center).build();
    let i = Icon::new("window", size / 2);
    i.set_hexpand(true);
    b.append(&i);
    b.set_hexpand(false);
    b.upcast()
}

fn image(t: Option<gdk::Texture>, size: i32) -> gtk::Widget {
    match t {
        Some(t) => gtk::Image::builder().paintable(&t).pixel_size(size).valign(gtk::Align::Center).build().upcast(),
        None => plain(size),
    }
}

/// O ícone que está dentro de um .exe.
pub fn of_file(path: &Path, size: i32) -> gtk::Widget {
    image(pe::icon(path).and_then(texture), size)
}

/// Um ícone já guardado.
pub fn of_png(path: Option<PathBuf>, size: i32) -> gtk::Widget {
    image(path.and_then(|p| gdk::Texture::from_filename(p).ok()), size)
}

/// Guarda o ícone de um .exe como PNG.
pub fn save(from: &Path, to: &Path) -> bool {
    pe::icon(from).and_then(texture).is_some_and(|t| t.save_to_png(to).is_ok())
}

/// O ícone de um aplicativo para Linux: o do tema, ou o que a loja já guardou no computador.
pub fn of_app(app: Option<&DesktopAppInfo>, id: &str, size: i32) -> gtk::Widget {
    let img = gtk::Image::builder().pixel_size(size).valign(gtk::Align::Center).build();
    if let Some(i) = app.and_then(|a| a.icon()) {
        img.set_from_gicon(&i);
        return img.upcast();
    }
    if gdk::Display::default().is_some_and(|d| gtk::IconTheme::for_display(&d).has_icon(id)) {
        img.set_icon_name(Some(id));
        return img.upcast();
    }
    let kept = ["/var/lib/flatpak".into(), glib::user_data_dir().join("flatpak")]
        .into_iter()
        .map(|d: PathBuf| d.join(format!("appstream/flathub/x86_64/active/icons/128x128/{id}.png")))
        .find(|p| p.exists());
    match kept.and_then(|p| gdk::Texture::from_filename(p).ok()) {
        Some(t) => {
            img.set_paintable(Some(&t));
            img.upcast()
        }
        None => {
            let b = plain(size);
            b.first_child().and_downcast::<Icon>().iter().for_each(|i| ui::own(i, "bag"));
            b
        }
    }
}
