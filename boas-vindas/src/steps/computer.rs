//! Drivers e codecs que faltam. Só aparece quando falta algum.

use crate::app::App;
use crate::drivers;
use crate::ui::{self, Card};
use gtk::prelude::*;
use std::rc::Rc;
use wind_ui::i18n::{known, tr};
use wind_ui::pieces;

pub fn build(app: &Rc<App>) {
    let root = ui::column(0);
    let card = Card::new();
    #[cfg(debug_assertions)]
    let all = if crate::example::on() { vec![drivers::NVIDIA, drivers::CODECS] } else { drivers::missing() };
    #[cfg(not(debug_assertions))]
    let all = drivers::missing();
    for m in all {
        let on = app.plan.borrow().drivers.contains(&m.id);
        let weak = Rc::downgrade(app);
        // O ícone entra depois porque alguns só existem aqui.
        let row = pieces::switch(known(m.title), known(m.detail), on, move |on| {
            let Some(a) = weak.upgrade() else { return };
            let mut plan = a.plan.borrow_mut();
            plan.drivers.retain(|d| *d != m.id);
            if on {
                plan.drivers.push(m.id);
            }
        });
        row.prepend(&ui::dim_icon(m.icon));
        card.add(&row);
    }
    root.append(&card.0);
    root.append(&ui::text(tr("O resto do computador já está com tudo o que precisa."), "set-note"));
    app.page(tr("Este computador"), tr("Falta pouco para ele funcionar inteiro. Ligue o que quiser instalar."), &root);
}
