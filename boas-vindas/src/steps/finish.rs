//! O último passo: faz o que foi escolhido, mostrando o andamento, ou só se despede.

use crate::app::{App, Bring};
use crate::source::copy::{self, Progress, Report, Why};
use crate::source::{Kind, favorites, target};
use crate::system::{count, size};
use crate::ui::{self, Card, Row, px};
use crate::{apps, drivers};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wind_ui::i18n::{known, tr};
use wind_ui::icon::Icon;

/// Quem instala, com a senha de administrador. Recebe os nomes e avisa a cada um.
const INSTALLER: &str = "/usr/share/windos/boas-vindas/instalar";

/// Uma linha do andamento: a barra enquanto trabalha, uma marca no fim.
#[derive(Clone)]
struct Job {
    row: Rc<Row>,
    bar: gtk::ProgressBar,
    mark: gtk::Box,
}

impl Job {
    fn new(card: &Card, icon: &gtk::Widget, title: &str) -> Job {
        let bar = gtk::ProgressBar::builder()
            .css_classes(["set-progress"])
            .valign(gtk::Align::Center)
            .width_request(px(150))
            .visible(false)
            .build();
        bar.set_pulse_step(0.08);
        let mark = ui::line(0);
        let end = ui::line(0);
        end.append(&bar);
        end.append(&mark);
        let row = ui::row(Some(icon), title, tr("Na fila"), Some(end.upcast_ref()));
        card.add(&row.root);
        Job { row: Rc::new(row), bar, mark }
    }

    fn say(&self, text: &str) {
        self.row.say(text);
    }

    /// Sem fração, a barra só vai e volta.
    fn work(&self, text: &str, fraction: Option<f64>) {
        self.say(text);
        ui::clear(&self.mark);
        let starting = !self.bar.is_visible();
        self.bar.set_visible(true);
        match fraction {
            Some(f) => self.bar.set_fraction(f.clamp(0.0, 1.0)),
            None if starting => {
                let bar = self.bar.downgrade();
                glib::timeout_add_local(std::time::Duration::from_millis(90), move || {
                    match bar.upgrade().filter(|b| b.is_visible() && b.root().is_some()) {
                        Some(b) => {
                            b.pulse();
                            glib::ControlFlow::Continue
                        }
                        None => glib::ControlFlow::Break,
                    }
                });
            }
            None => {}
        }
    }

    fn end(&self, text: &str, good: bool) {
        self.say(text);
        self.bar.set_visible(false);
        ui::clear(&self.mark);
        let i = Icon::new(if good { "check" } else { "alert" }, px(20));
        if !good {
            i.add_css_class("warn");
        }
        self.mark.append(&i);
    }

    fn button(&self, name: &str, f: impl Fn() + 'static) {
        ui::clear(&self.mark);
        self.bar.set_visible(false);
        let b = ui::button(name, false);
        b.add_css_class("small");
        b.connect_clicked(move |_| f());
        self.mark.append(&b);
    }
}

thread_local! {
    static STOP: RefCell<Arc<AtomicBool>> = RefCell::default();
}

pub fn build(app: &Rc<App>) {
    #[cfg(debug_assertions)]
    if crate::example::on() && std::env::var("CENA").is_ok_and(|c| c == "andamento" || c == "fim") {
        return example(app);
    }
    app.no_back();
    app.no_skip();
    let plan = app.plan.take();
    let names: Vec<String> = plan.drivers.iter().map(|d| d.to_string()).chain(plan.apps.iter().cloned()).collect();
    if names.is_empty() && plan.bring.is_none() {
        return goodbye(app);
    }

    let root = ui::column(0);
    let card = Card::new();
    root.append(&card.0);
    let extra = ui::column(0);
    root.append(&extra);
    app.busy.set(true);
    STOP.with_borrow(|s| s.store(false, Ordering::Relaxed));
    // Quantos trabalhos ainda correm: a cópia e a instalação andam juntas.
    let left = Rc::new(Cell::new(plan.bring.is_some() as u32 + !names.is_empty() as u32));
    let ended = {
        let app = Rc::downgrade(app);
        Rc::new(move || {
            left.set(left.get() - 1);
            let Some(app) = app.upgrade().filter(|_| left.get() == 0) else { return };
            app.busy.set(false);
            app.title_only(tr("Pronto"), tr("Pode fechar. Nada fica rodando depois."));
            app.no_skip();
            app.on_next(if app.only_bring { tr("Fechar") } else { tr("Começar a usar") }, |a| a.window.close());
        })
    };
    app.page(tr("Terminando"), tr("O sistema já dá para usar. Isto continua enquanto a janela estiver aberta ou minimizada."), &root);
    app.on_next(tr("Continuar usando"), |a| a.window.minimize());
    app.on_skip(tr("Parar"), ask_to_close);
    if let Some(b) = plan.bring {
        bring(app, &card, &extra, b, ended.clone());
    }
    if !names.is_empty() {
        install(&card, names, ended);
    }
}

fn goodbye(app: &Rc<App>) {
    if app.only_bring {
        return app.window.close();
    }
    let root = ui::column(0);
    if crate::system::on_wind() {
        let card = Card::new();
        for (keys, what) in [
            ("Super", tr("Abre o menu. É só digitar para procurar")),
            ("Super + E", tr("Arquivos")),
            ("Super + I", tr("Configurações")),
            ("Super + Tab", tr("Todas as janelas e áreas de trabalho")),
            ("Super + Shift + S", tr("Captura um pedaço da tela")),
        ] {
            let k = gtk::Label::builder().label(keys).css_classes(["key"]).valign(gtk::Align::Center).build();
            card.add(&ui::row(None, what, "", Some(k.upcast_ref())).root);
        }
        root.append(&card.0);
        root.append(&ui::text(tr("A tecla Super é a do logo do Windows. Para rever estas telas, abra Boas-vindas no menu."), "set-note"));
    }
    app.page(tr("Tudo pronto"), tr("Alguns atalhos ajudam no começo."), &root);
    app.on_next(tr("Começar a usar"), |a| a.window.close());
}

/// Fechar no meio: diz o que acontece antes de parar.
pub fn ask_to_close(app: &Rc<App>) {
    let ask = gtk::AlertDialog::builder()
        .message(tr("Parar agora?"))
        .detail(tr("O que já veio fica, e dá para continuar depois. Um aplicativo no meio da instalação termina antes de parar."))
        .buttons([tr("Continuar"), tr("Parar")])
        .cancel_button(0)
        .default_button(0)
        .modal(true)
        .build();
    let app = app.clone();
    glib::spawn_future_local(async move {
        if ask.choose_future(Some(&app.window)).await == Ok(1) {
            STOP.with_borrow(|s| s.store(true, Ordering::Relaxed));
            app.busy.set(false);
            app.window.close();
        }
    });
}

enum News {
    Moving(Progress),
    Done(Box<Report>),
}

fn bring(app: &Rc<App>, card: &Card, extra: &gtk::Box, b: Bring, ended: Rc<impl Fn() + 'static>) {
    let files = b.choices.iter().any(|c| !c.kinds.is_empty() || c.wallpaper);
    let marks = favorites_of(&b);
    let system = b.found.system().unwrap_or("Linux").to_string();
    let copying = files.then(|| Job::new(card, &ui::tile("folder", ""), &tf!("Arquivos do {}", system)));
    let saving = marks.as_ref().map(|_| Job::new(card, &ui::tile("star", "gold"), tr("Favoritos")));
    copy::remember(&b.source, &b.choices);
    let stop = STOP.with_borrow(|s| s.clone());
    let (tx, rx) = async_channel::unbounded();
    let total = b.bytes.max(1);
    let theirs = stop.clone();
    std::thread::spawn(move || {
        let report = copy::run(&b.found, &b.choices, &target, &theirs, &|p| {
            let _ = tx.send_blocking(News::Moving(p));
        });
        let _ = tx.send_blocking(News::Done(Box::new(report)));
    });
    let (app, extra) = (Rc::downgrade(app), extra.clone());
    glib::spawn_future_local(async move {
        while let Ok(news) = rx.recv().await {
            match news {
                News::Moving(p) => copying.iter().for_each(|j| {
                    j.work(&tf!("{} de {}", size(p.bytes), size(total.max(p.bytes))), Some(p.bytes as f64 / total as f64));
                    j.row.root.set_tooltip_text(Some(&p.name));
                }),
                News::Done(r) => {
                    copying.iter().for_each(|j| j.row.root.set_tooltip_text(None));
                    // Uma imagem que o sistema não abre deixaria a tela sem fundo.
                    let opens = |f: &&PathBuf| gtk::gdk::Texture::from_filename(f).is_ok();
                    if let (Some(file), Some(app)) = (r.wallpaper.as_ref().filter(opens), app.upgrade()) {
                        app.save(&[("fundo", "imagem", &file.to_string_lossy())]);
                    }
                    if !r.stopped && !r.full {
                        copy::forget();
                    }
                    if let Some(j) = &copying {
                        copied(j, &r, &extra, &system);
                    }
                    break;
                }
            }
        }
        if let (Some(j), Some(m)) = (saving, marks) {
            save_favorites(&j, m);
        }
        ended();
    });
}

fn favorites_of(b: &Bring) -> Option<favorites::Marks> {
    let all = b.choices.iter().flat_map(|c| {
        let a = b.found.account(&c.account);
        a.into_iter().flat_map(|a| &a.browsers).filter(|b| c.browsers.contains(&b.name)).cloned()
    });
    let mut all: Vec<favorites::Browser> = all.collect();
    // O mais usado fica como era; os outros viram pastas.
    all.sort_by_key(|b| std::cmp::Reverse(b.marks.count()));
    (!all.is_empty()).then(|| favorites::together(all))
}

fn save_favorites(j: &Job, marks: favorites::Marks) {
    let n = marks.count() as u64;
    match favorites::save(marks.clone(), &glib::user_config_dir(), &target(Kind::Documents)) {
        Ok(favorites::Done::Brave) => {
            j.end(&if n == 1 { tr("1 página, já no Brave").to_string() } else { tf!("{} páginas, já no Brave", count(n)) }, true)
        }
        Ok(favorites::Done::File(f)) => {
            let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
            j.end(&tf!("Em Documentos, no arquivo {}, para importar no navegador", name), true)
        }
        Err(favorites::Refused::Open) => {
            j.say(tr("Feche o Brave para receber os favoritos"));
            let again = j.clone();
            j.button(tr("Tentar de novo"), move || save_favorites(&again, marks.clone()));
        }
        Err(favorites::Refused::Write) => j.end(tr("Não deu para gravar no Brave"), false),
    }
}

fn copied(j: &Job, r: &Report, extra: &gtk::Box, system: &str) {
    let done = r.files + r.same;
    let text = match (r.full, r.stopped, r.missed.len()) {
        (true, ..) => tr("Faltou espaço. Libere um pouco e abra Trazer arquivos, no menu.").to_string(),
        (_, true, _) => tr("Parou no meio. Dá para continuar depois.").to_string(),
        (_, _, 0) => tf!("{} arquivos, {}", count(done), size(r.bytes)),
        // Atalhos e chaves ficam lá de propósito: não é defeito.
        (_, _, n) if r.missed.iter().all(|m| matches!(m.why, Why::Link | Why::Secret)) => {
            tf!("{} arquivos vieram. Ficaram de fora: {}", count(done), count(n as u64))
        }
        (_, _, 1) => tf!("{} arquivos vieram, e 1 não deu", count(done)),
        (_, _, n) => tf!("{} arquivos vieram, e {} não deram", count(done), count(n as u64)),
    };
    j.end(&text, r.missed.is_empty() && !r.full && !r.stopped);
    if r.missed.is_empty() {
        return;
    }
    extra.append(&missed(r, system));
    let e = extra.clone();
    e.set_visible(false);
    j.button(tr("Ver quais"), move || e.set_visible(!e.is_visible()));
}

fn reason(w: Why, system: &str) -> String {
    let text = match w {
        Why::Read => return tf!("O disco do {} não conseguiu ler", system),
        Why::Encrypted => return tf!("Protegidos com a senha do {}", system),
        Why::Unsupported => return tf!("Em um formato que só o {} lê", system),
        Why::Away => tr("Só no OneDrive, na internet"),
        Why::Write => tr("Não deu para gravar aqui"),
        Why::Secret => tr("Pastas de chaves e senhas, que não são copiadas"),
        Why::Link => tr("Atalhos para outros lugares, que não são seguidos"),
    };
    text.into()
}

/// O que não veio, por motivo. Uma lista enorme não ajuda ninguém: mostra o começo e guarda o resto em arquivo.
fn missed(r: &Report, system: &str) -> gtk::Box {
    const SHOWN: usize = 40;
    let out = ui::column(0);
    for why in [Why::Read, Why::Write, Why::Encrypted, Why::Unsupported, Why::Away, Why::Secret, Why::Link] {
        let all: Vec<&str> = r.missed.iter().filter(|m| m.why == why).map(|m| m.path.as_str()).collect();
        if all.is_empty() {
            continue;
        }
        out.append(&ui::label(&format!("{} ({})", reason(why, system), count(all.len() as u64)), "set-head"));
        let card = Card::new();
        let mut text = all[..all.len().min(SHOWN)].join("\n");
        if all.len() > SHOWN {
            text += &format!("\n{}", tf!("e mais {}", count((all.len() - SHOWN) as u64)));
        }
        let l = ui::text(&text, "set-detail");
        l.add_css_class("list");
        l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        l.set_selectable(true);
        card.0.append(&l);
        out.append(&card.0);
    }
    out
}

/// O ajudante escreve "inicio nome", "fim nome" ou "erro nome". O resto da saída é do apt e do Flatpak.
fn install(card: &Card, names: Vec<String>, ended: Rc<impl Fn() + 'static>) {
    let all = apps::offered();
    let missing = [drivers::NVIDIA, drivers::BROADCOM, drivers::CODECS];
    let jobs: Vec<(String, Job)> = names
        .iter()
        .map(|n| {
            let id = n.split(':').next().unwrap_or(n);
            let title = all.iter().find(|a| a.id == id).map(|a| a.name.clone());
            let title = title.or_else(|| missing.iter().find(|m| m.id == id).map(|m| known(m.title).to_string()));
            (n.clone(), Job::new(card, &super::games::picture(id), &title.unwrap_or_else(|| id.to_string())))
        })
        .collect();
    run_installer(Rc::new(jobs), names, Some(ended));
}

fn run_installer(jobs: Rc<Vec<(String, Job)>>, names: Vec<String>, ended: Option<Rc<impl Fn() + 'static>>) {
    glib::spawn_future_local(async move {
        let mut args = vec!["pkexec".to_string(), INSTALLER.into()];
        args.extend(names.iter().cloned());
        let args: Vec<&std::ffi::OsStr> = args.iter().map(|a| a.as_ref()).collect();
        let flags = gio::SubprocessFlags::STDIN_PIPE | gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE;
        let find = |n: &str| jobs.iter().find(|(name, _)| name == n).map(|(_, j)| j);
        let mut finished: Vec<String> = Vec::new();
        if let Ok(p) = gio::Subprocess::newv(&args, flags) {
            let out = gio::DataInputStream::new(&p.stdout_pipe().unwrap());
            // Com a entrada fechada, o ajudante termina o que começou e não passa para o próximo.
            let input = p.stdin_pipe();
            let stop = STOP.with_borrow(|s| s.clone());
            while let Ok(Some(line)) = out.read_line_utf8_future(glib::Priority::DEFAULT).await {
                if stop.load(Ordering::Relaxed) {
                    input.iter().for_each(|i| drop(i.close(gio::Cancellable::NONE)));
                }
                match line.split_once(' ') {
                    Some(("inicio", n)) => find(n).iter().for_each(|j| j.work(tr("Instalando"), None)),
                    Some(("fim", n)) => {
                        finished.push(n.into());
                        find(n).iter().for_each(|j| j.end(tr("Pronto"), true));
                        prepare(n);
                    }
                    Some(("erro", n)) => {
                        finished.push(n.into());
                        find(n).iter().for_each(|j| again(j, n, tr("Não instalou. Confira a internet")))
                    }
                    _ => {}
                }
            }
            let _ = p.wait_future().await;
        }
        // Sem a senha, ou se o ajudante caiu.
        for n in names.iter().filter(|n| !finished.contains(n)) {
            find(n).iter().for_each(|j| again(j, n, tr("Não foi instalado")));
        }
        if let Some(f) = ended {
            f();
        }
    });
}

/// Steam, Heroic e Lutris usam o mesmo Proton do sistema, em vez de cada um baixar o seu.
/// Quem liga um ao outro é o app dos aplicativos de Windows, na conta da pessoa.
fn prepare(name: &str) {
    const PREPARE: &str = "windos-proton";
    let id = name.split(':').next().unwrap_or(name);
    if ["steam", "heroic", "lutris"].contains(&id)
        && crate::system::has(PREPARE)
        && let Ok(mut c) = std::process::Command::new(PREPARE).args(["preparar", id]).stdout(std::process::Stdio::null()).spawn()
    {
        std::thread::spawn(move || c.wait());
    }
}

fn again(j: &Job, name: &str, why: &str) {
    j.say(why);
    let (job, name) = (j.clone(), name.to_string());
    j.button(tr("Tentar de novo"), move || {
        job.work(tr("Esperando a senha"), None);
        run_installer(Rc::new(vec![(name.clone(), job.clone())]), vec![name.clone()], None::<Rc<fn()>>);
    });
}

#[cfg(debug_assertions)]
fn example(app: &Rc<App>) {
    let root = ui::column(0);
    let card = Card::new();
    root.append(&card.0);
    let extra = ui::column(0);
    root.append(&extra);
    let files = Job::new(&card, &ui::tile("folder", ""), &tf!("Arquivos do {}", "Windows"));
    let marks = Job::new(&card, &ui::tile("star", "gold"), tr("Favoritos"));
    let steam = Job::new(&card, &super::games::picture("steam"), "Steam");
    let heroic = Job::new(&card, &super::games::picture("heroic"), "Heroic");
    if std::env::var("CENA").is_ok_and(|c| c == "fim") {
        copied(&files, &crate::example::report(), &extra, "Windows");
        extra.set_visible(true);
        marks.end(&tf!("{} páginas, já no Brave", 245), true);
        steam.end(tr("Pronto"), true);
        heroic.end(tr("Pronto"), true);
        app.page(tr("Pronto"), tr("Pode fechar. Nada fica rodando depois."), &root);
        app.on_next(tr("Começar a usar"), |a| a.window.close());
        app.no_skip();
    } else {
        files.work(&tf!("{} de {}", size(18_240_000_000), size(42_310_000_000)), Some(0.43));
        steam.end(tr("Pronto"), true);
        heroic.work(tr("Instalando"), Some(0.3));
        app.page(tr("Terminando"), tr("O sistema já dá para usar. Isto continua enquanto a janela estiver aberta ou minimizada."), &root);
        app.on_next(tr("Continuar usando"), |a| a.window.minimize());
        app.on_skip(tr("Parar"), |_| {});
    }
    app.no_back();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::{Choice, Found};

    #[test]
    fn chosen_bookmarks_come() {
        for linux in [false, true] {
            let found = Found::example(linux);
            let a = found.accounts.iter().find(|a| !a.browsers.is_empty()).unwrap();
            let all = a.browsers.iter().map(|b| b.name).collect();
            let choices = vec![Choice { account: a.key(), kinds: Vec::new(), wallpaper: false, browsers: all }];
            let n: usize = a.browsers.iter().map(|b| b.marks.count()).sum();
            let b = Bring { source: String::new(), found: found.clone(), choices, bytes: 0 };
            assert_eq!(favorites_of(&b).unwrap().count(), n);
        }
    }
}
