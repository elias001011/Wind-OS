//! Clima no menu iniciar. Vem desligado: só liga quando a pessoa escolhe a cidade.

use crate::app::App;
use crate::prefs;
use crate::ui::{self, Card, px};
use gtk::prelude::*;
use gtk::{gio, glib};
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
use std::rc::Rc;
use wind_ui::i18n::{self, tr};
use wind_ui::icon::Icon;

#[derive(Clone, Debug, PartialEq)]
struct City {
    name: String,
    lat: f64,
    lon: f64,
}

pub fn build(app: &Rc<App>) {
    let root = ui::column(0);
    let (on, city) = prefs::weather();

    let field = gtk::Entry::builder().placeholder_text(tr("Nome da sua cidade")).css_classes(["field"]).hexpand(true).build();
    field.update_property(&[gtk::accessible::Property::Label(tr("Nome da sua cidade"))]);
    let find = ui::button(tr("Buscar"), false);
    let search = ui::line(10);
    search.append(&field);
    search.append(&find);
    root.append(&search);

    let results = ui::column(0);
    results.set_margin_top(px(12));
    root.append(&results);
    if on && !city.is_empty() {
        chosen(app, &results, &city);
    }

    root.append(&ui::text(
        tr("A previsão vem do Open-Meteo e só é pedida quando você abre o menu. O computador não procura onde você está."),
        "set-note",
    ));

    let go = {
        let (app, results, field, find) = (Rc::downgrade(app), results.clone(), field.clone(), find.clone());
        move || {
            let name = field.text().trim().to_string();
            if name.chars().count() < 2 {
                return;
            }
            let (app, results, find) = (app.clone(), results.clone(), find.clone());
            glib::spawn_future_local(async move {
                find.set_sensitive(false);
                let all = gio::spawn_blocking(move || search_city(&name)).await.unwrap_or(None);
                find.set_sensitive(true);
                if let Some(app) = app.upgrade() {
                    list(&app, &results, all);
                }
            });
        }
    };
    let g = go.clone();
    field.connect_activate(move |_| g());
    find.connect_clicked(move |_| go());

    app.page(tr("Clima no menu"), tr("Se quiser, o menu iniciar mostra a temperatura e a previsão da sua cidade."), &root);
    if !on {
        field.grab_focus();
    }
    #[cfg(debug_assertions)]
    if crate::example::on() {
        field.set_text(crate::example::CITY);
        list(app, &results, Some(places(&crate::example::cities())));
    }
}

fn list(app: &Rc<App>, results: &gtk::Box, all: Option<Vec<City>>) {
    ui::clear(results);
    let all = match all {
        None => return results.append(&ui::text(tr("Sem resposta. Confira a internet e tente de novo."), "set-note")),
        Some(a) if a.is_empty() => return results.append(&ui::text(tr("Nenhuma cidade com esse nome."), "set-note")),
        Some(a) => a,
    };
    let card = Card::new();
    for c in all {
        let b = gtk::Button::builder().css_classes(["city"]).build();
        let (name, rest) = c.name.split_once(", ").unwrap_or((&c.name, ""));
        b.set_child(Some(&ui::row(Some(&ui::dim_icon("pin")), name, rest, None).root));
        let (weak, results) = (Rc::downgrade(app), results.clone());
        b.connect_clicked(move |_| {
            let Some(app) = weak.upgrade() else { return };
            app.save(&[
                ("clima", "estilo", prefs::weather_style()),
                ("clima", "cidade", &c.name),
                ("clima", "latitude", &c.lat.to_string()),
                ("clima", "longitude", &c.lon.to_string()),
            ]);
            chosen(&app, &results, &c.name);
        });
        card.add(&b);
    }
    results.append(&card.0);
}

/// A cidade em uso, com o botão de desligar.
fn chosen(app: &Rc<App>, results: &gtk::Box, city: &str) {
    ui::clear(results);
    let off = ui::button(tr("Desligar"), false);
    off.add_css_class("small");
    let card = Card::new();
    let (name, rest) = city.split_once(", ").unwrap_or((city, ""));
    let mark = ui::line(0);
    mark.append(&Icon::new("check", px(20)));
    let end = ui::line(14);
    end.append(&off);
    card.add(&ui::row(Some(mark.upcast_ref()), name, rest, Some(end.upcast_ref())).root);
    results.append(&card.0);
    let (weak, results) = (Rc::downgrade(app), results.clone());
    off.connect_clicked(move |_| {
        weak.upgrade().iter().for_each(|a| a.save(&[("clima", "estilo", "nao")]));
        ui::clear(&results);
    });
}

/// Cidades com esse nome, ou nada se não houver resposta. Demora: chame fora da interface.
fn search_city(name: &str) -> Option<Vec<City>> {
    let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '\r'], " ");
    let language = if i18n::portuguese() { "pt" } else { "en" };
    let mut config = String::from("url = \"https://geocoding-api.open-meteo.com/v1/search\"\n");
    for (k, v) in [("name", name), ("count", "5"), ("language", language), ("format", "json")] {
        config += &format!("data-urlencode = \"{k}={}\"\n", quote(v));
    }
    let mut child = Command::new("curl")
        .args(["--disable", "--silent", "--fail", "--compressed", "--max-time", "8", "--max-filesize", "500000"])
        .args(["--user-agent", "Wind", "--get", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child.stdin.take()?.write_all(config.as_bytes()).ok()?;
    let out = child.wait_with_output().ok().filter(|o| o.status.success())?;
    Some(places(&serde_json::from_slice(&out.stdout).ok()?))
}

/// O nome completo é guardado como a Wind guarda: "Cidade, Estado, País".
fn places(j: &Value) -> Vec<City> {
    let one = |r: &Value| {
        let mut name = r["name"].as_str()?.to_string();
        for more in ["admin1", "country"] {
            if let Some(t) = r[more].as_str().filter(|t| !t.is_empty()) {
                name += &format!(", {t}");
            }
        }
        Some(City { name, lat: r["latitude"].as_f64()?, lon: r["longitude"].as_f64()? })
    };
    j["results"].as_array().into_iter().flatten().filter_map(one).collect()
}
