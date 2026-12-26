//! Trazer do Windows: explicar, pedir a senha, olhar o disco e escolher.

use crate::app::{App, Bring};
use crate::system::{count, size};
use crate::ui::{self, Card, px};
use crate::windows::disk::{self, Partition, Refused};
use crate::windows::{self, Account, Choice, Found, Kind, Problem, copy};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wind_ui::i18n::tr;
use wind_ui::icon::Icon;

pub fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Documents => tr("Documentos"),
        Kind::Pictures => tr("Imagens"),
        Kind::Music => tr("Músicas"),
        Kind::Videos => tr("Vídeos"),
        Kind::Desktop => tr("Área de trabalho"),
        Kind::Downloads => tr("Downloads"),
        Kind::OneDrive => tr("OneDrive"),
    }
}

fn kind_icon(k: Kind) -> &'static str {
    match k {
        Kind::Documents => "file",
        Kind::Pictures => "image",
        Kind::Music => "music",
        Kind::Videos => "film",
        Kind::Desktop => "monitor",
        Kind::Downloads => "download",
        Kind::OneDrive => "cloud",
    }
}

pub fn build(app: &Rc<App>) {
    #[cfg(debug_assertions)]
    if crate::example::on() {
        match std::env::var("CENA").as_deref() {
            Ok("escolher") => return choose(app, "x", crate::example::found()),
            Ok("bitlocker") => return locked(app),
            Ok("lendo") => return reading(app, &Arc::default()),
            _ => {}
        }
    }
    // Já olhou o disco: volta direto para as escolhas.
    let seen = app.plan.borrow().bring.as_ref().map(|b| (b.partition.clone(), b.found.clone()));
    if let Some((partition, found)) = seen {
        return choose(app, &partition, found);
    }
    let all = app.partitions.borrow().clone();
    let unfinished = copy::unfinished();
    // O disco da cópia que parou, ou o maior que não esteja protegido.
    let again = unfinished.as_ref().and_then(|(id, _)| all.iter().find(|p| p.id == *id && !p.locked));
    match again.or(all.iter().find(|p| !p.locked)) {
        Some(p) => offer(app, p, again.is_some()),
        None if all.is_empty() => nothing(app),
        None => locked(app),
    }
}

fn leave(app: &Rc<App>) {
    if app.only_windows { app.window.close() } else { app.forward() }
}

fn no(app: &Rc<App>) {
    app.on_skip(tr("Agora não"), leave);
}

fn point(card: &Card, icon: &str, title: &str, detail: &str) {
    card.add(&ui::row(Some(&ui::dim_icon(icon)), title, detail, None).root);
}

fn offer(app: &Rc<App>, p: &Partition, again: bool) {
    let root = ui::column(0);
    let card = Card::new();
    point(&card, "folder", tr("Vêm os seus arquivos"), tr("Documentos, imagens, músicas, vídeos, área de trabalho e downloads."));
    point(
        &card,
        "star",
        tr("Vêm os favoritos e o papel de parede"),
        tr("Do Chrome, Edge, Brave e Firefox para o Brave. Senhas não são lidas."),
    );
    point(&card, "lock", tr("O Windows continua igual"), tr("O disco dele é aberto só para leitura. Nada é mudado nem apagado."));
    root.append(&card.0);
    root.append(&ui::text(
        tr("Você escolhe o que trazer na próxima tela. Antes, o sistema pede a sua senha para abrir o disco."),
        "set-note",
    ));
    let (title, detail) = if again {
        (
            tr("A cópia do Windows parou no meio"),
            tr("Dá para continuar de onde ela estava. O que já veio não é copiado de novo.").to_string(),
        )
    } else {
        (tr("Trazer do Windows"), tf!("Há um disco do Windows neste computador, de {}.", size(p.size)))
    };
    app.page(title, &detail, &root);
    no(app);
    let p = p.clone();
    app.on_next(if again { tr("Continuar") } else { tr("Escolher") }, move |a| read(a, p.clone()));
}

fn nothing(app: &Rc<App>) {
    let root = ui::column(0);
    let card = Card::new();
    point(&card, "disk", tr("Nenhum disco do Windows encontrado"), tr("Pendrives e discos externos abrem direto no aplicativo Arquivos."));
    root.append(&card.0);
    app.page(tr("Trazer do Windows"), "", &root);
    app.no_skip();
    app.on_next(tr("Fechar"), |a| a.window.close());
}

/// BitLocker. A chave não é pedida: quem abre é o Windows.
fn locked(app: &Rc<App>) {
    let root = ui::column(0);
    let card = Card::new();
    let ways = [
        (
            tr("Use um pendrive"),
            tr("Ligue o Windows, copie para ele o que quiser trazer e abra aqui, no aplicativo Arquivos. Não muda nada no Windows."),
        ),
        (
            tr("Ou desligue a proteção por um tempo"),
            tr(
                "No Windows: Configurações, Privacidade e segurança, Criptografia do dispositivo. Espere terminar, traga os arquivos por aqui e ligue de novo depois.",
            ),
        ),
    ];
    for (i, (title, detail)) in ways.into_iter().enumerate() {
        let n =
            gtk::Label::builder().label((i + 1).to_string()).css_classes(["key"]).valign(gtk::Align::Center).width_request(px(26)).build();
        card.add(&ui::row(Some(n.upcast_ref()), title, detail, None).root);
    }
    root.append(&card.0);
    root.append(&ui::text(tr("Para voltar a esta tela, abra Boas-vindas no menu."), "set-note"));
    app.page(
        tr("O disco do Windows está protegido"),
        tr("Ele usa o BitLocker, que só o Windows abre. Seus arquivos estão lá, inteiros."),
        &root,
    );
    app.no_skip();
    app.on_next(if app.only_windows { tr("Fechar") } else { tr("Continuar") }, leave);
}

fn reading(app: &Rc<App>, stop: &Arc<AtomicBool>) {
    let root = ui::column(0);
    let bar = gtk::ProgressBar::builder().css_classes(["bar"]).valign(gtk::Align::Center).build();
    bar.set_pulse_step(0.06);
    let weak = bar.downgrade();
    glib::timeout_add_local(std::time::Duration::from_millis(90), move || match weak.upgrade() {
        Some(b) if b.root().is_some() => {
            b.pulse();
            glib::ControlFlow::Continue
        }
        Some(_) | None => glib::ControlFlow::Break,
    });
    bar.set_margin_top(px(20));
    root.append(&bar);
    root.append(&ui::text(tr("Somando o tamanho das pastas. Em um disco cheio isso leva um ou dois minutos."), "set-note"));
    app.page(tr("Olhando o Windows"), tr("Procurando as contas e os arquivos de cada uma."), &root);
    app.no_skip();
    app.no_next();
    let stop = stop.clone();
    app.on_back(move |a| {
        stop.store(true, Ordering::Relaxed);
        build(a);
    });
}

fn read(app: &Rc<App>, p: Partition) {
    app.allow_next(false);
    let app = app.clone();
    glib::spawn_future_local(async move {
        let disk = match disk::open(&p).await {
            Ok(d) => d,
            // Fechou o pedido de senha: continua onde estava, sem reclamar.
            Err(Refused::Password) => return app.allow_next(true),
            Err(Refused::Other) => return failed(&app, &Problem::Broken),
        };
        let stop: Arc<AtomicBool> = Arc::default();
        reading(&app, &stop);
        let s = stop.clone();
        let found = gio::spawn_blocking(move || windows::look(disk, &s)).await.unwrap_or(Err(Problem::Broken));
        // A pessoa voltou, ou fechou a janela, enquanto o disco era lido.
        if stop.load(Ordering::Relaxed) || !app.window.is_visible() {
            return;
        }
        match found {
            Ok(f) => choose(&app, &p.id, f),
            Err(e) => failed(&app, &e),
        }
    });
}

fn failed(app: &Rc<App>, why: &Problem) {
    let root = ui::column(0);
    let card = Card::new();
    match why {
        Problem::NoWindows => point(
            &card,
            "disk",
            tr("Este disco não tem contas do Windows"),
            tr("Se ele guarda arquivos seus, abra no aplicativo Arquivos."),
        ),
        _ => point(
            &card,
            "alert",
            tr("Não consegui ler este disco"),
            tr("Ligue o Windows, desligue por ele normalmente e tente de novo. Se repetir, o disco pode estar com defeito."),
        ),
    }
    root.append(&card.0);
    app.page(tr("Trazer do Windows"), "", &root);
    app.no_skip();
    app.on_back(build);
    app.on_next(if app.only_windows { tr("Fechar") } else { tr("Continuar") }, leave);
}

/// O que já vem marcado: as pastas pessoais. Downloads costuma ser grande e cheio do que não se usa mais.
fn first_choice(a: &Account) -> Choice {
    let kinds =
        a.folders.iter().filter(|f| f.other_disk.is_none() && f.total.files > 0 && f.kind != Kind::Downloads).map(|f| f.kind).collect();
    Choice {
        account: a.name.clone(),
        kinds,
        wallpaper: a.has_wallpaper() && crate::system::on_wind(),
        browsers: a.browsers.iter().map(|b| b.name).collect(),
    }
}

fn empty_choice(a: &Account) -> Choice {
    Choice { account: a.name.clone(), kinds: Vec::new(), wallpaper: false, browsers: Vec::new() }
}

fn bytes(found: &Found, choices: &[Choice]) -> u64 {
    let of = |c: &Choice| {
        let a = found.accounts.iter().find(|a| a.name == c.account);
        a.map_or(0, |a| a.folders.iter().filter(|f| c.kinds.contains(&f.kind)).map(|f| f.total.bytes).sum())
    };
    choices.iter().map(of).sum()
}

fn choose(app: &Rc<App>, partition: &str, found: Found) {
    let root = ui::column(0);
    let several = found.accounts.len() > 1;
    let before = app.plan.borrow().bring.as_ref().map(|b| b.choices.clone());
    let before = before.or_else(|| copy::unfinished().filter(|(id, _)| id == partition).map(|(_, c)| c));
    let start = found.accounts.iter().enumerate().map(|(i, a)| match &before {
        Some(all) => all.iter().find(|c| c.account == a.name).cloned().unwrap_or_else(|| empty_choice(a)),
        // Com várias contas, a maior vem marcada e as outras esperam a pessoa.
        None if i == 0 => first_choice(a),
        None => empty_choice(a),
    });
    let choices: Rc<RefCell<Vec<Choice>>> = Rc::new(RefCell::new(start.collect()));
    let room = copy::home_room();
    let sum = ui::label("", "set-note");
    let changed = {
        let (app, choices, found, sum, partition) =
            (Rc::downgrade(app), choices.clone(), found.clone(), sum.clone(), partition.to_string());
        Rc::new(move || {
            let Some(app) = app.upgrade() else { return };
            let picked: Vec<Choice> =
                choices.borrow().iter().filter(|c| !c.kinds.is_empty() || c.wallpaper || !c.browsers.is_empty()).cloned().collect();
            let bytes = bytes(&found, &picked);
            let fits = bytes <= room;
            sum.set_label(&if fits {
                tf!("{} marcados. Cabem {} neste computador.", size(bytes), size(room))
            } else {
                tf!("São {}, e aqui só cabem {}. Desmarque alguma pasta.", size(bytes), size(room))
            });
            if fits {
                sum.remove_css_class("warn")
            } else {
                sum.add_css_class("warn")
            }
            app.allow_next(fits && !picked.is_empty());
            app.plan.borrow_mut().bring =
                (!picked.is_empty()).then(|| Bring { found: found.clone(), partition: partition.clone(), choices: picked, bytes });
        })
    };

    for (i, a) in found.accounts.iter().enumerate() {
        if several {
            root.append(&ui::label(&a.name, "set-head"));
        }
        let mut cells: Vec<gtk::Widget> = Vec::new();
        for f in &a.folders {
            let detail = match (f.other_disk, f.total.files) {
                (Some(d), _) => tf!("Fica no disco {}:, fora daqui", d),
                (None, 0) => tr("Só no OneDrive").to_string(),
                (None, 1) => tf!("1 arquivo, {}", size(f.total.bytes)),
                (None, n) => tf!("{} arquivos, {}", count(n), size(f.total.bytes)),
            };
            let row = ui::row(Some(&ui::dim_icon(kind_icon(f.kind))), kind_name(f.kind), &detail, None);
            if f.other_disk.is_none() && f.total.files > 0 {
                let on = choices.borrow()[i].kinds.contains(&f.kind);
                let (choices, changed, kind) = (choices.clone(), changed.clone(), f.kind);
                ui::tick(&row, kind_name(f.kind), on, move |on| {
                    set(&mut choices.borrow_mut()[i].kinds, kind, on);
                    changed();
                });
            } else {
                row.root.set_sensitive(false);
                row.root.set_opacity(0.55);
            }
            cells.push(row.root.upcast());
        }
        for b in &a.browsers {
            let title = tf!("Favoritos do {}", b.name);
            let row = ui::row(Some(&ui::dim_icon("star")), &title, &tf!("{} páginas", count(b.marks.count() as u64)), None);
            let on = choices.borrow()[i].browsers.contains(&b.name);
            let (choices, changed, name) = (choices.clone(), changed.clone(), b.name);
            ui::tick(&row, &title, on, move |on| {
                set(&mut choices.borrow_mut()[i].browsers, name, on);
                changed();
            });
            cells.push(row.root.upcast());
        }
        if a.has_wallpaper() && crate::system::on_wind() {
            let row = ui::row(Some(&ui::dim_icon("palette")), tr("Papel de parede"), tr("Vira o fundo daqui também"), None);
            let on = choices.borrow()[i].wallpaper;
            let (choices, changed) = (choices.clone(), changed.clone());
            ui::tick(&row, tr("Papel de parede"), on, move |on| {
                choices.borrow_mut()[i].wallpaper = on;
                changed();
            });
            cells.push(row.root.upcast());
        }
        let grid = gtk::Grid::builder().column_homogeneous(true).column_spacing(px(10)).row_spacing(px(8)).build();
        for (n, c) in cells.iter().enumerate() {
            c.add_css_class("set-card");
            c.set_hexpand(true);
            grid.attach(c, n as i32 % 2, n as i32 / 2, 1, 1);
        }
        root.append(&grid);
    }
    root.append(&sum);
    let away: u64 = found.accounts.iter().flat_map(|a| &a.folders).map(|f| f.total.away).sum();
    if away > 0 {
        root.append(&warning(&tf!(
            "{} arquivos estão só no OneDrive, na internet, e não vêm. Para trazer, marque no Windows: Sempre manter neste dispositivo.",
            count(away)
        )));
    }
    if found.sleeping {
        root.append(&warning(tr(
            "O Windows não foi desligado de vez, e as últimas mudanças podem faltar. Para ter tudo, desligue por ele segurando Shift.",
        )));
    }

    app.page(tr("O que trazer do Windows"), tr("Tudo é copiado para as mesmas pastas daqui. Nada é substituído."), &root);
    changed();
    app.on_skip(tr("Não trazer nada"), |a| {
        a.plan.borrow_mut().bring = None;
        leave(a);
    });
    app.on_next(if app.only_windows { tr("Copiar") } else { tr("Continuar") }, |a| a.forward());
    changed();
}

fn set<T: PartialEq>(all: &mut Vec<T>, one: T, on: bool) {
    all.retain(|k| *k != one);
    if on {
        all.push(one);
    }
}

fn warning(text: &str) -> gtk::Box {
    let b = ui::line(10);
    b.set_margin_top(px(10));
    b.set_margin_start(px(4));
    let i = Icon::new("alert", px(17));
    i.add_css_class("warn");
    i.set_valign(gtk::Align::Start);
    b.append(&i);
    let l = ui::text(text, "set-note");
    l.set_margin_top(0);
    l.add_css_class("flat");
    b.append(&l);
    b
}
