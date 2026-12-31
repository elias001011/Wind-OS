//! Trazer de um Windows ou de outro Linux: escolher o sistema, pedir a senha, olhar o disco e escolher o que vem.

use crate::app::{App, Bring};
use crate::source::disk::{self, Lock, Refused, Source, System};
use crate::source::{Account, Choice, Folder, Found, Kind, Problem, copy, linux, volume::Disk, windows};
use crate::system::{count, size};
use crate::ui::{self, Card, px};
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
        Kind::Others => tr("Outras pastas"),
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
        Kind::Others => "folder",
    }
}

pub fn build(app: &Rc<App>) {
    #[cfg(debug_assertions)]
    if crate::example::on() {
        match std::env::var("CENA").as_deref() {
            Ok("escolher") => return choose(app, "x", Found::example(false)),
            Ok("escolher-linux") => return choose(app, "x", Found::example(true)),
            Ok("varios") => return list(app),
            Ok(c @ ("linux" | "senha")) => {
                let all = app.sources.borrow().clone();
                return offer(
                    app,
                    all.iter().find(|s| (s.lock == Lock::Password) == (c == "senha") && s.system == System::Linux).unwrap(),
                    false,
                );
            }
            Ok("bitlocker") => return locked(app),
            Ok("nada") => return nothing(app),
            Ok("lendo") => return reading(app, System::Windows, &Arc::default()),
            _ => return offer(app, &app.sources.borrow()[0].clone(), false),
        }
    }
    // Já olhou o disco: volta direto para as escolhas.
    let seen = app.plan.borrow().bring.as_ref().map(|b| (b.source.clone(), b.found.clone()));
    if let Some((source, found)) = seen {
        return choose(app, &source, found);
    }
    let all = app.sources.borrow().clone();
    // Uma cópia que parou no meio vem antes de tudo.
    if let Some(s) = copy::unfinished().and_then(|(id, _)| all.iter().find(|s| s.id == id)) {
        return offer(app, s, true);
    }
    start(app);
}

/// Com um sistema só, vai direto a ele. Com mais de um, a pessoa escolhe.
fn start(app: &Rc<App>) {
    let all = app.sources.borrow().clone();
    match &all[..] {
        [] => nothing(app),
        [one] => offer(app, one, false),
        _ => list(app),
    }
}

/// Os sistemas que há no computador.
fn list(app: &Rc<App>) {
    let root = ui::column(0);
    let card = Card::new();
    for s in app.sources.borrow().iter() {
        let disk = if s.model.is_empty() { size(s.size) } else { tf!("{}, de {}", s.model, size(s.size)) };
        let detail = if s.lock == Lock::None { disk } else { tf!("{}. Protegido com senha", disk) };
        let icon = if s.lock == Lock::None { "disk" } else { "lock" };
        let b = gtk::Button::builder().css_classes(["city"]).build();
        b.set_child(Some(&ui::row(Some(&ui::dim_icon(icon)), system_name(s.system), &detail, Some(&ui::dim_icon("next"))).root));
        let (app, s) = (Rc::downgrade(app), s.clone());
        b.connect_clicked(move |_| app.upgrade().iter().for_each(|a| offer(a, &s, false)));
        card.add(&b);
    }
    root.append(&card.0);
    app.page(tr("Trazer seus arquivos"), tr("Estes sistemas estão no seu computador. De qual você quer trazer?"), &root);
    no(app);
    app.no_next();
}

fn system_name(s: System) -> &'static str {
    match s {
        System::Windows => "Windows",
        System::Linux => "Linux",
    }
}

fn pages(n: u64) -> String {
    if n == 1 { tr("1 página").to_string() } else { tf!("{} páginas", count(n)) }
}

fn leave(app: &Rc<App>) {
    if app.only_bring { app.window.close() } else { app.forward() }
}

fn no(app: &Rc<App>) {
    app.on_skip(tr("Agora não"), leave);
}

fn point(card: &Card, icon: &str, title: &str, detail: &str) {
    card.add(&ui::row(Some(&ui::dim_icon(icon)), title, detail, None).root);
}

/// O que vem, de onde e o que não muda. Se o disco tem senha, ela é pedida aqui.
fn offer(app: &Rc<App>, s: &Source, again: bool) {
    if s.lock == Lock::BitLocker {
        return locked(app);
    }
    let windows = s.system == System::Windows;
    let root = ui::column(0);
    let card = Card::new();
    let files = if windows {
        tr("Documentos, imagens, músicas, vídeos, área de trabalho e downloads.")
    } else {
        tr("Documentos, imagens, músicas, vídeos, downloads e as pastas que você criou.")
    };
    point(&card, "folder", tr("Vêm os seus arquivos"), files);
    if windows {
        point(
            &card,
            "star",
            tr("Vêm os favoritos e o papel de parede"),
            tr("Do Chrome, Edge, Brave e Firefox para o Brave. Senhas não são lidas."),
        );
        point(&card, "lock", tr("O Windows continua igual"), tr("O disco dele é aberto só para leitura. Nada é mudado nem apagado."));
    } else {
        point(
            &card,
            "star",
            tr("Vêm os favoritos do navegador"),
            tr("Do Firefox, Chrome e outros para o Brave. Senhas e chaves não são lidas."),
        );
        point(&card, "lock", tr("O outro Linux continua igual"), tr("O disco dele é aberto só para leitura. Nada é mudado nem apagado."));
    }
    root.append(&card.0);
    let field = (s.lock == Lock::Password).then(|| {
        let f = gtk::PasswordEntry::builder().placeholder_text(tr("Senha do disco")).css_classes(["field"]).show_peek_icon(true).build();
        f.update_property(&[gtk::accessible::Property::Label(tr("Senha do disco"))]);
        f.set_margin_top(px(14));
        root.append(&f);
        f
    });
    let note = ui::text(
        if field.is_some() {
            tr(
                "É a senha que ele pede ao ligar. Ela só abre o disco agora e não fica guardada. Depois, o sistema pede a sua duas vezes, para destravar e para ler.",
            )
        } else {
            tr("Você escolhe o que trazer na próxima tela. Antes, o sistema pede a sua senha para abrir o disco.")
        },
        "set-note",
    );
    root.append(&note);
    let (title, detail) = match (again, windows) {
        (true, _) => (
            tf!("A cópia do {} parou no meio", system_name(s.system)),
            tr("Dá para continuar de onde ela estava. O que já veio não é copiado de novo.").to_string(),
        ),
        (_, true) => (tr("Trazer do Windows").into(), tf!("Há um disco do Windows neste computador, de {}.", size(s.size))),
        _ if s.model.is_empty() => (tr("Trazer de outro Linux").into(), tf!("Há outro Linux neste computador, em {}.", size(s.size))),
        _ => (tr("Trazer de outro Linux").into(), tf!("Ele está no disco {}, em {}.", s.model, size(s.size))),
    };
    app.page(&title, &detail, &root);
    no(app);
    if again {
        // A pessoa pode querer outra coisa agora.
        app.on_back(start);
    } else if app.sources.borrow().len() > 1 {
        app.on_back(list);
    }
    let name = if again { tr("Continuar") } else { tr("Escolher") };
    let Some(field) = field else {
        let s = s.clone();
        return app.on_next(name, move |a| read(a, s.clone(), None));
    };
    let (f, note, s) = (field.clone(), note.clone(), s.clone());
    app.on_next(name, move |a| read(a, s.clone(), Some((f.clone(), note.clone()))));
    app.allow_next(false);
    let weak = Rc::downgrade(app);
    field.connect_changed(move |f| weak.upgrade().iter().for_each(|a| a.allow_next(!f.text().is_empty())));
    let weak = Rc::downgrade(app);
    field.connect_activate(move |_| weak.upgrade().iter().for_each(|a| a.press_next()));
    field.grab_focus();
}

fn nothing(app: &Rc<App>) {
    let root = ui::column(0);
    let card = Card::new();
    point(
        &card,
        "disk",
        tr("Nenhum outro sistema neste computador"),
        tr("Pendrives, discos externos e discos só com arquivos abrem direto no aplicativo Arquivos."),
    );
    root.append(&card.0);
    app.page(tr("Trazer arquivos"), "", &root);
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
    root.append(&ui::text(tr("Para voltar a esta tela, abra Trazer arquivos no menu."), "set-note"));
    app.page(
        tr("O disco do Windows está protegido"),
        tr("Ele usa o BitLocker, que só o Windows abre. Seus arquivos estão lá, inteiros."),
        &root,
    );
    app.no_skip();
    if app.sources.borrow().len() > 1 {
        app.on_back(list);
    }
    app.on_next(if app.only_bring { tr("Fechar") } else { tr("Continuar") }, leave);
}

fn reading(app: &Rc<App>, system: System, stop: &Arc<AtomicBool>) {
    let root = ui::column(0);
    let bar = gtk::ProgressBar::builder().css_classes(["set-progress"]).valign(gtk::Align::Center).build();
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
    let title = if system == System::Windows { tr("Olhando o Windows") } else { tr("Olhando o outro Linux") };
    app.page(title, tr("Procurando as contas e os arquivos de cada uma."), &root);
    app.no_skip();
    app.no_next();
    let stop = stop.clone();
    app.on_back(move |a| {
        stop.store(true, Ordering::Relaxed);
        build(a);
    });
}

/// Abre o disco e olha o que há nele. `asked` é o campo com a senha do disco e o recado embaixo dele.
fn read(app: &Rc<App>, s: Source, asked: Option<(gtk::PasswordEntry, gtk::Label)>) {
    app.allow_next(false);
    let app = app.clone();
    glib::spawn_future_local(async move {
        let password = asked.as_ref().map(|(f, _)| f.text());
        let opened = disk::open(&s, password.as_deref()).await;
        // A análise dos arquivos demora; não deixa a senha no campo nem retém a cópia enquanto isso.
        drop(password);
        if let Some((field, _)) = &asked { field.set_text(""); }
        let disks = match opened {
            Ok(d) => d,
            // Fechou o pedido de senha: continua onde estava, sem reclamar.
            Err(Refused::Password) => return app.allow_next(true),
            Err(Refused::Wrong) => {
                if let Some((f, note)) = asked {
                    note.set_label(tr("Essa senha não abriu o disco. Confira e tente de novo."));
                    note.add_css_class("warn");
                    f.set_text("");
                    f.grab_focus();
                }
                return;
            }
            Err(Refused::Other) => return failed(&app, &s, &Problem::Broken),
        };
        let stop: Arc<AtomicBool> = Arc::default();
        reading(&app, s.system, &stop);
        let (theirs, system) = (stop.clone(), s.system);
        let look = move || match system {
            System::Windows => disks.into_iter().next().map_or(Err(Problem::Broken), |d| windows::look(d, &theirs)),
            System::Linux => linux::look(disks.into_iter().map(|d| Arc::new(d) as Arc<dyn Disk>).collect(), &theirs),
        };
        let found = gio::spawn_blocking(look).await.unwrap_or(Err(Problem::Broken));
        // A pessoa voltou, ou fechou a janela, enquanto o disco era lido.
        if stop.load(Ordering::Relaxed) || !app.window.is_visible() {
            return;
        }
        match found {
            Ok(f) => choose(&app, &s.id, f),
            Err(e) => failed(&app, &s, &e),
        }
    });
}

fn failed(app: &Rc<App>, s: &Source, why: &Problem) {
    let root = ui::column(0);
    let card = Card::new();
    let windows = s.system == System::Windows;
    let (icon, title, detail) = match why {
        Problem::Nobody => (
            "disk",
            if windows { tr("Este disco não tem contas do Windows") } else { tr("Este disco não tem contas de outro Linux") },
            if windows {
                tr("Se ele guarda arquivos seus, abra no aplicativo Arquivos.")
            } else {
                tr("As pastas pessoais podem estar em outro disco. Arquivos soltos abrem no aplicativo Arquivos.")
            },
        ),
        Problem::Protected => (
            "lock",
            tr("As pastas pessoais estão protegidas"),
            tr("Só o outro sistema abre. Entre nele, copie para um pendrive o que quiser trazer e abra aqui, no aplicativo Arquivos."),
        ),
        Problem::Format => (
            "disk",
            tr("Este disco usa um formato que não leio"),
            tr("Tente abrir no aplicativo Arquivos. Se não abrir, entre no outro sistema e copie para um pendrive."),
        ),
        _ if windows => (
            "alert",
            tr("Não consegui ler este disco"),
            tr("Ligue o Windows, desligue por ele normalmente e tente de novo. Se repetir, o disco pode estar com defeito."),
        ),
        _ => (
            "alert",
            tr("Não consegui ler este disco"),
            tr("Ligue o outro Linux, desligue por ele normalmente e tente de novo. Se repetir, o disco pode estar com defeito."),
        ),
    };
    point(&card, icon, title, detail);
    root.append(&card.0);
    app.page(if windows { tr("Trazer do Windows") } else { tr("Trazer de outro Linux") }, "", &root);
    app.no_skip();
    app.on_back(build);
    app.on_next(if app.only_bring { tr("Fechar") } else { tr("Continuar") }, leave);
}

/// O que já vem marcado: as pastas pessoais. Downloads costuma ser grande e cheio do que não se usa mais.
fn first_choice(a: &Account) -> Choice {
    let usual = |f: &&Folder| f.elsewhere.is_none() && f.total.files > 0 && ![Kind::Downloads, Kind::Others].contains(&f.kind);
    let kinds = a.folders.iter().filter(usual).map(|f| f.kind).collect();
    Choice {
        account: a.key(),
        kinds,
        wallpaper: a.has_wallpaper() && crate::system::on_wind(),
        browsers: a.browsers.iter().map(|b| b.name).collect(),
    }
}

fn empty_choice(a: &Account) -> Choice {
    Choice { account: a.key(), kinds: Vec::new(), wallpaper: false, browsers: Vec::new() }
}

fn bytes(found: &Found, choices: &[Choice]) -> u64 {
    let of = |c: &Choice| {
        let a = found.account(&c.account);
        a.map_or(0, |a| a.folders.iter().filter(|f| c.kinds.contains(&f.kind)).map(|f| f.total.bytes).sum())
    };
    choices.iter().map(of).sum()
}

fn choose(app: &Rc<App>, source: &str, found: Found) {
    let root = ui::column(0);
    let several = found.accounts.len() > 1;
    let before = app.plan.borrow().bring.as_ref().map(|b| b.choices.clone());
    let before = before.or_else(|| copy::unfinished().filter(|(id, _)| id == source).map(|(_, c)| c));
    let start = found.accounts.iter().enumerate().map(|(i, a)| match &before {
        Some(all) => all.iter().find(|c| c.account == a.key()).cloned().unwrap_or_else(|| empty_choice(a)),
        // Com várias contas, a maior vem marcada e as outras esperam a pessoa.
        None if i == 0 => first_choice(a),
        None => empty_choice(a),
    });
    let choices: Rc<RefCell<Vec<Choice>>> = Rc::new(RefCell::new(start.collect()));
    let room = copy::home_room();
    let sum = ui::label("", "set-note");
    let changed = {
        let (app, choices, found, sum, source) = (Rc::downgrade(app), choices.clone(), found.clone(), sum.clone(), source.to_string());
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
                (!picked.is_empty()).then(|| Bring { found: found.clone(), source: source.clone(), choices: picked, bytes });
        })
    };

    for (i, a) in found.accounts.iter().enumerate() {
        if several {
            let name = if found.system().is_some() { a.name.clone() } else { format!("{}, {}", a.name, a.system) };
            root.append(&ui::label(&name, "set-head"));
        }
        let mut cells: Vec<gtk::Widget> = Vec::new();
        for f in &a.folders {
            let mut detail = match (&f.elsewhere, f.total.files) {
                (Some(why), _) => why.clone(),
                (None, 0) => tr("Só no OneDrive").to_string(),
                (None, 1) => tf!("1 arquivo, {}", size(f.total.bytes)),
                (None, n) => tf!("{} arquivos, {}", count(n), size(f.total.bytes)),
            };
            if let [first, more @ ..] = &f.names[..] {
                let names = match more {
                    [] => first.clone(),
                    [second] => tf!("{} e {}", first, second),
                    _ => tf!("{} e mais {}", first, more.len()),
                };
                detail = format!("{names}. {detail}");
            }
            let row = ui::row(Some(&ui::dim_icon(kind_icon(f.kind))), kind_name(f.kind), &detail, None);
            if f.elsewhere.is_none() && f.total.files > 0 {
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
            let row = ui::row(Some(&ui::dim_icon("star")), &title, &pages(b.marks.count() as u64), None);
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

    let title = tf!("O que trazer do {}", found.system().unwrap_or("Linux"));
    app.page(&title, tr("Tudo é copiado para as mesmas pastas daqui. Nada é substituído."), &root);
    changed();
    app.on_back(|a| {
        a.plan.borrow_mut().bring = None;
        build(a);
    });
    app.on_skip(tr("Não trazer nada"), |a| {
        a.plan.borrow_mut().bring = None;
        leave(a);
    });
    app.on_next(if app.only_bring { tr("Copiar") } else { tr("Continuar") }, |a| a.forward());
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
