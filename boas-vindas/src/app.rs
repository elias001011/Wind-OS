//! A janela: um passo por vez, com o que fazer embaixo.

use crate::prefs;
use crate::source::{Choice, Found, disk::Source};
use crate::steps::{self, Step};
use crate::ui::{self, px};
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wind_ui::clamp::Clamp;
use wind_ui::config::{self, Look};
use wind_ui::i18n::tr;
use wind_ui::{style, window};

/// Largura do conteúdo.
const COLUMN: i32 = 660;

/// O que a pessoa escolheu e só é feito no último passo.
#[derive(Default, Clone)]
pub struct Plan {
    /// "steam:debian", como o instalador de aplicativos entende.
    pub apps: Vec<String>,
    pub drivers: Vec<&'static str>,
    pub bring: Option<Bring>,
}

#[derive(Clone)]
pub struct Bring {
    pub found: Found,
    /// `Source::id` do disco.
    pub source: String,
    pub choices: Vec<Choice>,
    pub bytes: u64,
}

type Action = Rc<dyn Fn(&Rc<App>)>;

pub struct App {
    pub window: gtk::ApplicationWindow,
    title: gtk::Label,
    detail: gtk::Label,
    body: gtk::Box,
    scroll: gtk::ScrolledWindow,
    dots: gtk::Box,
    skip: gtk::Button,
    back: gtk::Button,
    next: gtk::Button,
    on_next: RefCell<Option<Action>>,
    on_skip: RefCell<Option<Action>>,
    on_back: RefCell<Option<Action>>,
    steps: RefCell<Vec<Step>>,
    at: Cell<usize>,
    pub plan: RefCell<Plan>,
    pub sources: RefCell<Vec<Source>>,
    pub look: RefCell<Look>,
    /// Pergunta antes de fechar, enquanto há algo em andamento.
    pub busy: Cell<bool>,
    /// Aberto só para trazer arquivos, sem as boas-vindas.
    pub only_bring: bool,
    /// O que está sendo copiado e instalado, com a tela que mostra isso.
    pub work: RefCell<Option<Rc<Work>>>,
    /// Está em "Conheça a Wind", e não na tela do andamento.
    pub tour: Cell<bool>,
}

/// Continua correndo enquanto a pessoa vê a última tela.
pub struct Work {
    pub root: gtk::Box,
    pub done: Cell<bool>,
    /// A pessoa já viu como terminou.
    pub seen: Cell<bool>,
}

pub fn open(gtk_app: &gtk::Application, only_bring: bool, first: bool) {
    ui::style();
    let name = if only_bring { tr("Trazer arquivos") } else { tr("Boas-vindas") };
    let window = window::new(gtk_app, name, (px(760), px(580)));
    window.set_resizable(false);

    let title = ui::label("", "page-title");
    let detail = ui::text("", "page-detail");
    let head = ui::column(0);
    head.append(&title);
    head.append(&detail);
    head.set_margin_top(px(18));
    head.set_margin_bottom(px(18));
    let body = ui::column(0);
    body.set_margin_bottom(px(8));
    let scroll = gtk::ScrolledWindow::builder()
        .child(&Clamp::new(&body, px(COLUMN)))
        .overlay_scrolling(false)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();

    let dots = ui::line(7);
    dots.set_halign(gtk::Align::Center);
    dots.set_valign(gtk::Align::Center);
    let skip = gtk::Button::builder().css_classes(["quiet"]).valign(gtk::Align::Center).build();
    let (back, next) = (ui::button(tr("Voltar"), false), ui::button("", true));
    let right = ui::line(10);
    right.append(&back);
    right.append(&next);
    let foot = gtk::CenterBox::builder().start_widget(&skip).center_widget(&dots).end_widget(&right).build();
    foot.set_margin_top(px(12));
    foot.set_margin_bottom(px(24));

    let root = ui::column(0);
    root.append(&Clamp::new(&head, px(COLUMN)));
    root.append(&scroll);
    root.append(&Clamp::new(&foot, px(COLUMN)));
    // A janela tem um tamanho só, sem maximizar.
    window::Titlebar::new(&window, window::Controls::Fixed).follow();
    window.set_child(Some(&root));

    let app = Rc::new(App {
        window,
        title,
        detail,
        body,
        scroll,
        dots,
        skip,
        back,
        next,
        on_next: RefCell::default(),
        on_skip: RefCell::default(),
        on_back: RefCell::default(),
        steps: RefCell::default(),
        at: Cell::new(0),
        plan: RefCell::default(),
        sources: RefCell::default(),
        look: RefCell::new(config::look(None)),
        busy: Cell::new(false),
        only_bring,
        work: RefCell::default(),
        tour: Cell::new(false),
    });
    app.connect();
    // A janela aparece antes de consultar os discos. Um serviço que demora não parece uma falha do app.
    app.title_only(tr("Preparando…"), tr("Procurando os discos e as opções deste computador."));
    let spin = gtk::Spinner::builder().spinning(true).halign(gtk::Align::Center).valign(gtk::Align::Center).vexpand(true).build();
    app.body.append(&spin);
    app.no_back();
    app.no_next();
    app.on_skip(if only_bring { tr("Fechar") } else { tr("Pular as boas-vindas") }, |a| a.window.close());
    if first {
        let dismissed = Cell::new(false);
        app.window.connect_map(move |_| {
            if !dismissed.replace(true) {
                crate::dismiss_invite();
            }
        });
    }
    app.window.present();

    let me = app.clone();
    glib::spawn_future_local(async move {
        let steps = steps::which(&me).await;
        // Não reabra nem avance caso a pessoa tenha fechado enquanto os discos eram consultados.
        if !me.window.get_visible() { return; }
        *me.steps.borrow_mut() = steps;
        me.show_dots();
        let first = steps::first(&me);
        me.go(first);
    });
}

impl App {
    fn connect(self: &Rc<Self>) {
        // A janela é dona do app: quando ela fecha, tudo acaba.
        let own = RefCell::new(Some(self.clone()));
        self.window.connect_close_request(move |w| {
            let busy = own.borrow().as_ref().is_some_and(|a| a.busy.get());
            if busy {
                let app = own.borrow().clone();
                app.iter().for_each(steps::finish::ask_to_close);
                return glib::Propagation::Stop;
            }
            let _ = w;
            own.take();
            glib::Propagation::Proceed
        });
        let run = |b: &gtk::Button, which: fn(&App) -> &RefCell<Option<Action>>| {
            let weak = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                let Some(a) = weak.upgrade() else { return };
                let action = which(&a).borrow().clone();
                if let Some(f) = action {
                    f(&a);
                }
            });
        };
        run(&self.next, |a| &a.on_next);
        run(&self.skip, |a| &a.on_skip);
        run(&self.back, |a| &a.on_back);
        let keys = gtk::ShortcutController::new();
        keys.set_scope(gtk::ShortcutScope::Global);
        let quit = gtk::CallbackAction::new(|w, _| {
            w.root().and_downcast::<gtk::Window>().iter().for_each(|w| w.close());
            glib::Propagation::Stop
        });
        keys.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string("<Control>w|<Control>q"), Some(quit)));
        self.window.add_controller(keys);
    }

    /// Volta tudo ao comum. Cada passo muda o que for diferente nele.
    pub fn go(self: &Rc<Self>, at: usize) {
        let Some(step) = self.steps.borrow().get(at).copied() else { return };
        self.at.set(at);
        self.show_dots();
        self.on_next(tr("Continuar"), |a| a.forward());
        self.on_skip(tr("Pular"), |a| a.forward());
        if at == 0 {
            self.back.set_visible(false)
        } else {
            self.on_back(|a| a.go(a.at.get() - 1))
        }
        steps::build(self, step);
    }

    pub fn forward(self: &Rc<Self>) {
        self.go(self.at.get() + 1);
    }

    pub fn last(self: &Rc<Self>) {
        let n = self.steps.borrow().len();
        self.go(n.saturating_sub(1));
    }

    fn show_dots(&self) {
        ui::clear(&self.dots);
        let n = self.steps.borrow().len();
        for i in 0..n {
            let dot = gtk::Box::builder().css_classes(["step"]).build();
            if i == self.at.get() {
                dot.add_css_class("now");
            }
            self.dots.append(&dot);
        }
        self.dots.set_visible(n > 2);
    }

    pub fn title_only(&self, title: &str, detail: &str) {
        self.title.set_label(title);
        self.detail.set_label(detail);
        self.detail.set_visible(!detail.is_empty());
    }

    /// Troca o conteúdo.
    pub fn page(&self, title: &str, detail: &str, body: &impl IsA<gtk::Widget>) {
        self.title_only(title, detail);
        ui::clear(&self.body);
        self.body.append(body);
        self.scroll.vadjustment().set_value(0.0);
        self.next.grab_focus();
    }

    pub fn on_next(&self, name: &str, f: impl Fn(&Rc<App>) + 'static) {
        self.next.set_label(name);
        self.next.set_sensitive(true);
        self.next.set_visible(true);
        self.on_next.replace(Some(Rc::new(f)));
    }

    pub fn on_skip(&self, name: &str, f: impl Fn(&Rc<App>) + 'static) {
        self.skip.set_label(name);
        self.skip.set_visible(true);
        self.on_skip.replace(Some(Rc::new(f)));
    }

    pub fn on_back(&self, f: impl Fn(&Rc<App>) + 'static) {
        self.back.set_visible(true);
        self.on_back.replace(Some(Rc::new(f)));
    }

    /// Como se a pessoa tivesse apertado o botão principal.
    pub fn press_next(&self) {
        if self.next.is_sensitive() {
            self.next.emit_clicked();
        }
    }

    pub fn no_skip(&self) {
        self.skip.set_visible(false);
    }

    pub fn no_back(&self) {
        self.back.set_visible(false);
    }

    pub fn no_next(&self) {
        self.next.set_visible(false);
    }

    /// Um pedido em andamento: nada de mudar de tela no meio.
    pub fn waiting(&self, on: bool) {
        [&self.next, &self.skip, &self.back].iter().for_each(|b| b.set_sensitive(!on));
    }

    pub fn allow_next(&self, on: bool) {
        self.next.set_sensitive(on);
    }

    /// Grava preferências da Wind e já pinta esta janela com elas, sem esperar o aviso de que o arquivo mudou.
    pub fn save(&self, all: &[(&str, &str, &str)]) {
        prefs::save(all);
        let look = config::look(None);
        if *self.look.borrow() != look {
            style::recolor(&look);
            self.look.replace(look);
        }
    }
}

/// Imagem reduzida para o tamanho em que aparece.
pub fn thumbnail(file: &std::path::Path, w: i32, h: i32) -> Option<gdk::Texture> {
    let p = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(file, -1, h, true).ok()?;
    let p = if p.width() < w { gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(file, w, -1, true).ok()? } else { p };
    let format = if p.has_alpha() { gdk::MemoryFormat::R8g8b8a8 } else { gdk::MemoryFormat::R8g8b8 };
    Some(gdk::MemoryTexture::new(p.width(), p.height(), format, &p.read_pixel_bytes(), p.rowstride() as usize).upcast())
}
