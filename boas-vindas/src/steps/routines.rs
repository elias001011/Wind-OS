//! Automações: o que o sistema pode fazer sozinho. Tudo vem desligado, e o que precisa da senha é pedido junto, ao continuar.

use crate::app::App;
use crate::routines::{self, Clean, Copies, Routines};
use crate::ui::{self, Card};
use gtk::glib;
use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use wind_ui::config;
use wind_ui::i18n::tr;
use wind_ui::pieces;

pub fn build(app: &Rc<App>) {
    page(app, None);
}

/// `failed` é por que o último pedido não valeu, inteiro ou em parte.
fn page(app: &Rc<App>, failed: Option<&str>) {
    let now = Routines::now();
    let to = Rc::new(Cell::new(now));
    let root = ui::column(0);
    let card = Card::new();

    let on = config::text("atualizacoes", "procurar").as_deref() == Some("true");
    let a = Rc::downgrade(app);
    card.add(&pieces::switch_with(
        Some("restart"),
        tr("Procurar atualizações"),
        tr("Uma vez por dia. Só avisa: quem instala é você."),
        on,
        move |on| a.upgrade().iter().for_each(|a| a.save(&[("atualizacoes", "procurar", if on { "true" } else { "false" })])),
    ));

    // Diz da senha só quando ela vai ser pedida.
    let ask = ui::text(tr("A senha de administrador é pedida uma vez, ao continuar."), "set-note");
    ask.set_visible(failed.is_some());
    if let Some(why) = failed {
        ask.set_label(why);
        ask.add_css_class("warn");
    }
    #[allow(clippy::type_complexity)]
    let change: Rc<dyn Fn(&dyn Fn(&mut Routines))> = {
        let (to, ask) = (to.clone(), ask.clone());
        Rc::new(move |f| {
            let mut t = to.get();
            f(&mut t);
            to.set(t);
            ask.remove_css_class("warn");
            ask.set_label(tr("A senha de administrador é pedida uma vez, ao continuar."));
            ask.set_visible(now.differs(&t));
        })
    };

    if let Some(c) = now.clean {
        let (t, set) = (to.clone(), change.clone());
        card.add(&pieces::choice_with(
            Some("clean"),
            tr("Limpar o sistema"),
            tr("Tira as sobras, nunca os seus arquivos. Espera o jogo fechar."),
            c.name(),
            move || Clean::ALL.iter().map(|c| (c.name().to_string(), Some(*c) == t.get().clean)).collect(),
            move |i| set(&|r| r.clean = Some(Clean::ALL[i])),
        ));
    }
    match now.copies {
        Some(Copies::Always) => {
            let end = pieces::label(tr("Sempre"), "set-fact");
            let text = tr("Uma antes de cada atualização, para voltar se algo quebrar.");
            card.add(&ui::row(Some(&ui::dim_icon("history")), tr("Guardar cópias do sistema"), text, Some(end.upcast_ref())).root);
        }
        Some(Copies::Choice(on)) => {
            let set = change.clone();
            let text = tr("Uma antes de cada atualização, para voltar se algo quebrar. Baixa o Timeshift.");
            card.add(&pieces::switch_with(Some("history"), tr("Guardar cópias do sistema"), text, on, move |on| {
                set(&|r| r.copies = Some(Copies::Choice(on)))
            }));
        }
        None => {}
    }
    // Sem lugar para tamanho nenhum, não há o que escolher.
    if let Some(s) = now.swap.filter(|s| routines::sizes(*s).len() > 1) {
        let (t, set, all) = (to.clone(), change.clone(), routines::sizes(s));
        let name = |s: u64| if s == 0 { tr("Não").to_string() } else { format!("{s}\u{a0}GB") };
        let list = all.clone();
        let text = tr("Para quando a memória encher: o jogo fica lento em vez de fechar.");
        card.add(&pieces::choice_with(
            Some("disk"),
            tr("Swap no disco"),
            text,
            &name(s),
            move || list.iter().map(|s| (name(*s), Some(*s) == t.get().swap)).collect(),
            move |i| set(&|r| r.swap = Some(all[i])),
        ));
    }
    root.append(&card.0);
    if now.copies.is_some() {
        root.append(&ui::text(tr("As cópias do sistema não incluem os seus arquivos pessoais. Guarde os arquivos importantes também em outro disco."), "set-note"));
    }
    root.append(&ask);
    let detail = match now.copies {
        Some(Copies::Always) => tr("Só as cópias do sistema já vêm ligadas. O resto é você quem liga."),
        _ => tr("O sistema só faz sozinho o que você ligar aqui."),
    };
    app.page(tr("Automações"), detail, &root);

    app.on_next(tr("Continuar"), move |a| {
        let to = to.get();
        if !now.differs(&to) {
            return a.forward();
        }
        let (app, ask, body) = (a.clone(), ask.clone(), card.0.clone());
        glib::spawn_future_local(async move {
            // Baixar o Timeshift leva um tempo.
            let slow = to.copies == Some(Copies::Choice(true)) && now.copies != to.copies;
            ask.remove_css_class("warn");
            ask.set_label(if slow { tr("Baixando o Timeshift…") } else { tr("Aplicando…") });
            body.set_sensitive(false);
            app.waiting(true);
            let done = now.change(to).await;
            app.waiting(false);
            body.set_sensitive(true);
            match done {
                Ok(()) => app.forward(),
                // A pessoa cancelou: as escolhas dela continuam na tela.
                Err(why) if why.is_empty() => {
                    ask.set_label(tr("Sem a senha isso não muda. Continue para tentar de novo, ou pule."));
                    ask.add_css_class("warn");
                }
                // Uma parte pode ter valido: a tela volta a mostrar como está.
                Err(why) => page(&app, Some(&why)),
            }
        });
    });
}
