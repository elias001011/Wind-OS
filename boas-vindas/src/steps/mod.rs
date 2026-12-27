//! Os passos, um arquivo para cada.

pub mod bring;
mod computer;
pub mod dock;
pub mod finish;
mod games;
mod look;
mod routines;
pub mod tour;
mod weather;

use crate::app::App;
use crate::{apps, drivers, source, system};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Look,
    Dock,
    Routines,
    Weather,
    Bring,
    Computer,
    Games,
    Finish,
}

/// Só os passos que servem a este computador. O que já está pronto não vira tela.
pub async fn which(app: &Rc<App>) -> Vec<Step> {
    #[cfg(debug_assertions)]
    if crate::example::on() {
        app.sources.replace(crate::example::sources());
        if app.only_bring {
            return vec![Step::Bring, Step::Finish];
        }
        return vec![Step::Look, Step::Dock, Step::Routines, Step::Weather, Step::Bring, Step::Computer, Step::Games, Step::Finish];
    }
    app.sources.replace(source::disk::sources().await);
    if app.only_bring {
        return vec![Step::Bring, Step::Finish];
    }
    let wind = system::on_wind();
    let all = [
        (Step::Look, wind),
        (Step::Dock, wind),
        (Step::Routines, wind),
        (Step::Weather, wind),
        (Step::Bring, !app.sources.borrow().is_empty()),
        (Step::Computer, !drivers::missing().is_empty()),
        (Step::Games, !apps::offered().is_empty()),
        (Step::Finish, true),
    ];
    all.into_iter().filter(|(_, on)| *on).map(|(s, _)| s).collect()
}

/// Por onde começar. Nos testes, `PASSO=n` abre direto em um deles.
pub fn first(_app: &Rc<App>) -> usize {
    #[cfg(debug_assertions)]
    if let Some(n) = std::env::var("PASSO").ok().and_then(|n| n.parse().ok()) {
        return n;
    }
    0
}

pub fn build(app: &Rc<App>, step: Step) {
    match step {
        Step::Look => look::build(app),
        Step::Dock => dock::build(app),
        Step::Routines => routines::build(app),
        Step::Weather => weather::build(app),
        Step::Bring => bring::build(app),
        Step::Computer => computer::build(app),
        Step::Games => games::build(app),
        Step::Finish => finish::build(app),
    }
}
