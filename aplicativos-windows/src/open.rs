//! O que acontece ao clicar em um .exe: o que é o arquivo, se há versão para Linux, e a permissão para executar.

use wind_ui::tf;
use crate::equal::Equal;
use wind_ui::i18n::tr;
use crate::pe::{self, Info};
use crate::proton::{self, Family, Release};
use crate::sheet::{self, Sheet, badge};
use crate::ui::{self, px};
use crate::library::{self, Entry, Program, Settings};

use crate::{equal, install, pictures, run};
use gio_unix::DesktopAppInfo;
use gtk::{gio, glib};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct Open {
    sheet: Sheet,
    path: PathBuf,
    file: String,
    info: Info,
    /// O mesmo programa, já instalado: um instalador mais novo atualiza este, e o que ele guardou fica.
    old: Option<Program>,
    /// Nome para mostrar: o do produto ou o do arquivo.
    name: String,
}

pub fn show(app: &gtk::Application, path: &Path) {
    let sheet = Sheet::new(app, tr("Aplicativos de Windows"));
    let info = pe::read(path);
    let file = pe::plain(&path.file_name().unwrap_or_default().to_string_lossy());
    let good = info.is_some();
    let info = info.unwrap_or_default();
    let name = if info.name.is_empty() { sheet::name_from(&file) } else { info.name.clone() };
    let old = library::all().into_iter().find(|p| info.installer && !p.origin.is_empty() && p.origin == origin(&name) && p.maker == info.maker);
    let me = Rc::new(Open { sheet, path: path.into(), file, info, old, name });
    let equal = equal::find(&[&me.file, &me.info.name, &me.info.original]);
    match equal {
        _ if !good => {
            me.broken(tr("Este arquivo não é um programa de Windows"), tr("Ele pode ter vindo pela metade. Baixe de novo e tente outra vez."))
        }
        _ if me.info.cut => me.broken(tr("Este arquivo está incompleto"), tr("O download parou no meio. Baixe de novo e tente outra vez.")),
        _ if me.info.library => me.broken(tr("Este arquivo não se abre sozinho"), tr("Ele é uma peça de outro programa. Abra o .exe que está na mesma pasta.")),
        // Quem já usa a versão de Windows só quer atualizar.
        Some(e) if me.old.is_none() => me.suggest(e),
        _ => me.permission(),
    }
    me.sheet.window.present();
}

impl Open {
    fn picture(&self) -> gtk::Widget {
        pictures::of_file(&self.path, px(47))
    }

    /// Nada que dê para executar.
    fn broken(&self, title: &str, text: &str) {
        let s = &self.sheet;
        s.start(&badge("alert"), title, &[text]);
        s.button(tr("Fechar"), s.closer());
    }

    fn suggest(self: &Rc<Self>, e: Equal) {
        let (title, text) = if e.same {
            (tf!("O {} tem versão para Linux", e.name), tr("Ela abre mais rápido e se atualiza junto com o sistema."))
        } else {
            (tf!("Para Linux, tente o {}", e.name), tr("Faz o mesmo trabalho, sem precisar do Proton."))
        };
        let s = &self.sheet;
        s.start(&self.picture(), &title, &[text]);
        let ready = e.others.iter().copied().chain([e.id]).find_map(|id| DesktopAppInfo::new(&format!("{id}.desktop")));
        let icon = pictures::of_app(ready.as_ref(), e.id, px(40));
        let place = if ready.is_some() { tr("Já está instalado") } else { tr("Está na loja") };
        let line = ui::row(Some(&icon), e.name, place, None);
        line.add_css_class("set-item");
        s.card().add(&line);
        let yes = if ready.is_some() { tf!("Abrir o {}", e.name) } else { tr("Abrir a loja").to_string() };
        let (me, sheet) = (self.clone(), s.clone());
        s.buttons(
            tr("Executar mesmo assim"),
            &yes,
            move || me.permission(),
            move || {
                match &ready {
                    Some(app) => {
                        app.launch(&[], gio::AppLaunchContext::NONE).unwrap_or_else(|e| eprintln!("windos-windows: {e}"));
                        sheet.closer()();
                    }
                    None => store(&sheet, e.id),
                }
            },
        );
    }

    fn permission(self: &Rc<Self>) {
        let (s, info) = (&self.sheet, &self.info);
        let title = match &self.old {
            Some(_) => tf!("Atualizar o {}?", self.name),
            None if info.installer => tf!("Instalar o {}?", self.name),
            None => tf!("Abrir o {}?", self.name),
        };
        let bytes = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        s.start(&self.picture(), &title, &[&format!("{} · {}", self.file, ui::size(bytes))]);
        let card = s.card();
        let (title, text) = match (&info.signer, info.maker.as_str()) {
            (Some(n), _) => (tf!("Assinado por {}", n), tr("É o que o arquivo diz. Só abra se confiar de onde ele veio.")),
            (None, "") => (tr("Não diz quem fez").to_string(), tr("Só abra se confiar de onde ele veio.")),
            (None, m) => (tf!("Feito por {}", m), tr("É o que o arquivo diz, e ele não tem assinatura. Só abra se confiar de onde ele veio.")),
        };
        card.add(&ui::row(Some(&ui::dim_icon("shield")), &title, text, None));
        let on = self.old.as_ref().is_some_and(|p| p.files);
        let files = Rc::new(Cell::new(on));
        let f = files.clone();
        card.add(&ui::switch("file", tr("Ver meus arquivos"), tr("Desligado, ele só enxerga a pasta dele."), on, move |on| f.set(on)));
        let me = self.clone();
        let yes = match &self.old {
            Some(_) => tr("Atualizar"),
            None if info.installer => tr("Instalar"),
            None => tr("Abrir"),
        };
        s.buttons(tr("Cancelar"), yes, s.closer(), move || me.run(files.get()));
    }

    /// A pessoa deixou. Se faltar o Proton, ele vem antes.
    fn run(self: &Rc<Self>, files: bool) {
        let settings = Settings::load();
        if proton::current(settings.proton, &settings).is_none() {
            return self.first_time(settings.proton, files);
        }
        // Um programa solto em Downloads não ganha a pasta inteira. Um jogo na pasta dele precisa dela para gravar.
        let dir = self.path.parent().unwrap_or(Path::new("/")).to_path_buf();
        let folders = if self.info.installer || run::is_common(&dir) { Vec::new() } else { vec![dir] };
        let entry = Entry { name: self.name.clone(), target: self.path.to_string_lossy().into_owned(), ..Default::default() };
        let known = self.old.clone().or_else(|| library::all().into_iter().find(|p| p.entries.iter().any(|e| e.target == entry.target)));
        let mut p = Program {
            id: library::new_id(&self.name),
            name: self.name.clone(),
            maker: self.info.maker.clone(),
            version: self.info.version.clone(),
            entries: vec![entry],
            folders,
            files,
            origin: if self.info.installer { origin(&self.name) } else { String::new() },
            ..Default::default()
        };
        // Já está na lista: abre o mesmo, com o que ele guardou.
        if let Some(mut old) = known {
            old.files = files;
            p = old;
        }
        if self.info.installer { self.installing(p) } else { self.portable(p) }
    }

    /// Programa que não se instala: vai para a lista e abre.
    fn portable(&self, mut p: Program) {
        match install::keep(&mut p) {
            Ok(()) => {
                launch(&p.id, 0);
                self.sheet.closer()();
            }
            Err(e) => self.failed(&e.to_string(), None),
        }
    }

    /// O instalador é do próprio programa: esta janela só espera, e depois acha o que ele deixou.
    fn installing(self: &Rc<Self>, p: Program) {
        let s = &self.sheet;
        s.start(&self.picture(), &tf!("Instalando o {}", self.name), &[tr("Siga as janelas dele. Quando terminar, ele aparece no seu menu.")]);
        let bar = gtk::ProgressBar::builder().css_classes(["set-progress"]).margin_top(px(24)).pulse_step(0.08).build();
        s.add(&bar);
        let beat = pulse(&bar);
        let kept = if self.old.is_some() { Rc::default() } else { self.early(&p, &bar) };
        let me = self.clone();
        glib::spawn_future_local(async move {
            let target = me.path.to_string_lossy().into_owned();
            let (program, args) = if target.to_lowercase().ends_with(".msi") {
                ("msiexec".to_string(), vec!["/i".into(), windows_path(&target).into()])
            } else {
                (target, Vec::new())
            };
            let run = p.clone();
            // O arquivo entra pela pasta dele, também quando quem abre é o msiexec.
            let end = gio::spawn_blocking(move || run::wait(&run, &program, &args)).await;
            beat.remove();
            // Muitos instaladores já abrem o programa: a pessoa usou e fechou, e não há mais o que perguntar.
            let used = kept.get();
            match end {
                Ok(Ok(_)) => me.installed(p, used),
                Ok(Err(run::Trouble::NoProton)) => me.failed(tr("Falta o Proton."), None),
                Ok(Err(run::Trouble::Start(e))) => me.failed(&e.to_string(), Some(p)),
                Err(_) => me.failed(tr("Algo parou no meio."), Some(p)),
            }
        });
    }

    /// Põe no menu assim que o instalador cria os atalhos, mesmo que ele continue aberto. Diz se ele abriu o programa.
    fn early(self: &Rc<Self>, p: &Program, bar: &gtk::ProgressBar) -> Rc<Cell<bool>> {
        let used = Rc::new(Cell::new(false));
        let mut kept = false;
        let (seen, me, mut p, bar) = (used.clone(), Rc::downgrade(self), p.clone(), bar.downgrade());
        let last = RefCell::new(Vec::new());
        glib::timeout_add_local(std::time::Duration::from_secs(2), move || {
            // A barra sai da janela quando a espera termina.
            let (Some(me), Some(_)) = (me.upgrade(), bar.upgrade().filter(|b| b.root().is_some())) else { return glib::ControlFlow::Break };
            if kept {
                seen.set(p.entries.iter().any(|e| is_running(&e.target)));
                if !seen.get() {
                    return glib::ControlFlow::Continue;
                }
                // Escondida, e não fechada: o programa vive enquanto este processo viver.
                me.sheet.window.set_visible(false);
                return glib::ControlFlow::Break;
            }
            let found = install::shortcuts(&p.prefix());
            if found.is_empty() || *last.borrow() != found {
                last.replace(found);
                return glib::ControlFlow::Continue;
            }
            p.entries = found;
            name_after(&mut p);
            if install::keep(&mut p).is_ok() {
                kept = true;
                me.sheet.retitle(&tf!("O {} já está no seu menu", p.name), tr("Esta janela fecha junto com o instalador."));
                return glib::ControlFlow::Continue;
            }
            glib::ControlFlow::Break
        });
        used
    }

    fn installed(self: &Rc<Self>, mut p: Program, used: bool) {
        let mut found = install::shortcuts(&p.prefix());
        if found.is_empty() {
            found = install::guess(&p.prefix());
        }
        let s = &self.sheet;
        if found.is_empty() {
            // Cancelado, ou um programa que abriu sem se instalar.
            let text = tr("Ou a instalação foi cancelada, ou este programa abre sem instalar.");
            s.start(&self.picture(), &tf!("O {} não instalou nada", self.name), &[text]);
            let (drop, close) = (p.clone(), s.closer());
            let me = self.clone();
            return s.buttons(
                tr("Descartar"),
                tr("Guardar na lista"),
                move || {
                    let _ = install::remove(&drop);
                    close();
                },
                move || {
                    let mut p = p.clone();
                    match install::keep(&mut p) {
                        Ok(()) => me.sheet.closer()(),
                        Err(e) => me.failed(&e.to_string(), None),
                    }
                },
            );
        }
        p.entries = found;
        name_after(&mut p);
        if let Err(e) = install::keep(&mut p) {
            return self.failed(&e.to_string(), None);
        }
        if used {
            return s.closer()();
        }
        s.start(&pictures::of_png(p.icon(), px(47)), &tf!("O {} está pronto", p.name), &[tr("Ele está no seu menu e nos Aplicativos de Windows.")]);
        let close = s.closer();
        let done = s.closer();
        s.buttons(tr("Fechar"), tf!("Abrir o {}", p.name).as_str(), close, move || {
            launch(&p.id, 0);
            done();
        });
    }

    fn failed(&self, why: &str, leftover: Option<Program>) {
        if let Some(p) = leftover.filter(|p| self.old.as_ref().is_none_or(|o| o.id != p.id)) {
            let _ = install::remove(&p);
        }
        let s = &self.sheet;
        s.start(&badge("alert"), &tf!("O {} não abriu", self.name), &[why]);
        s.button(tr("Fechar"), s.closer());
        s.window.present();
    }

    /// Falta o Proton: diz o que é, quanto pesa e baixa.
    fn first_time(self: &Rc<Self>, family: Family, files: bool) {
        let s = &self.sheet;
        let text = tr("É ele que faz programas de Windows funcionarem aqui. Baixa uma vez só e serve para todos.");
        s.start(&badge("download"), tr("Falta baixar o Proton"), &[text]);
        s.card().add(&ui::row(Some(&ui::dim_icon("chip")), family.name(), tr("Uns 530 MB para baixar e 2,3 GB no disco"), None));
        let me = self.clone();
        s.buttons(tr("Agora não"), tr("Baixar"), s.closer(), move || me.downloading(family, files));
    }

    fn downloading(self: &Rc<Self>, family: Family, files: bool) {
        let s = &self.sheet;
        s.start(&badge("download"), tr("Baixando o Proton"), &[&tf!("O {} continua assim que terminar.", self.name)]);
        let me = self.clone();
        let again = self.clone();
        download(
            s,
            family,
            None,
            move || me.run(files),
            move |why| {
                let s = &again.sheet;
                s.start(&badge("alert"), tr("O Proton não baixou"), &[why]);
                let me = again.clone();
                s.buttons(tr("Fechar"), tr("Tentar de novo"), s.closer(), move || me.downloading(family, files));
            },
        );
    }
}

/// Barra e texto na janela enquanto um Proton é baixado. Fechar a janela para tudo, e o que já veio fica guardado.
pub fn download(sheet: &Sheet, family: Family, release: Option<Release>, done: impl Fn() + 'static, failed: impl Fn(&str) + 'static) {
    let bar = gtk::ProgressBar::builder().css_classes(["set-progress"]).margin_top(px(24)).build();
    sheet.add(&bar);
    let text = ui::label(tr("Procurando a versão mais nova"), "set-note");
    text.set_margin_start(0);
    sheet.add(&text);
    let (tx, rx) = async_channel::unbounded::<(f64, String)>();
    glib::spawn_future_local(async move {
        while let Ok((at, what)) = rx.recv().await {
            bar.set_fraction(at);
            text.set_label(&what);
        }
    });
    glib::spawn_future_local(async move {
        let end = gio::spawn_blocking(move || {
            let release = match release {
                Some(r) => r,
                None => proton::look(&[family])?.remove(&family).ok_or_else(|| tr("Não achei nenhuma versão para baixar.").to_string())?,
            };
            proton::install(family, &release, &|at, what| {
                let _ = tx.try_send((at, what.to_string()));
            })
        });
        match end.await {
            Ok(Ok(())) => done(),
            Ok(Err(e)) => failed(&e),
            Err(_) => failed(tr("Algo parou no meio.")),
        }
    });
}

/// Move a barra enquanto não dá para saber quanto falta.
pub fn pulse(bar: &gtk::ProgressBar) -> glib::SourceId {
    let bar = bar.downgrade();
    glib::timeout_add_local(std::time::Duration::from_millis(120), move || match bar.upgrade() {
        Some(b) => {
            b.pulse();
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    })
}

/// Se há um programa de Windows aberto com este nome de arquivo.
fn is_running(target: &str) -> bool {
    let Some(file) = target.rsplit('\\').next().filter(|f| !f.is_empty()).map(str::to_lowercase) else { return false };
    std::fs::read_dir("/proc").into_iter().flatten().flatten().any(|d| {
        let first = std::fs::read(d.path().join("cmdline")).unwrap_or_default();
        let first = String::from_utf8_lossy(first.split(|b| *b == 0).next().unwrap_or_default()).to_lowercase();
        first.rsplit(['\\', '/']).next() == Some(&file)
    })
}

/// O nome sem a versão nem o "Setup", que mudam de um instalador para o outro: "SuperTuxKart 1.5" vira "supertuxkart".
fn origin(name: &str) -> String {
    let words = name.to_lowercase();
    let keep = |w: &&str| !w.starts_with(|c: char| c.is_ascii_digit()) && !w.starts_with("(x") && !["setup", "installer", "edition)", "x64", "x86", "64-bit", "32-bit"].contains(w);
    words.split_whitespace().filter(keep).collect::<Vec<_>>().join(" ")
}

/// O nome do atalho é o do programa; o do instalador às vezes é "Setup".
fn name_after(p: &mut Program) {
    if let [only] = &p.entries[..] {
        p.name = only.name.clone();
    }
}

/// Como o Windows vê um arquivo do computador.
fn windows_path(path: &str) -> String {
    format!("Z:{}", path.replace('/', "\\"))
}

/// Abre em outro processo, que fica só esperando o programa fechar, sem janela e sem GTK.
pub fn launch(id: &str, n: usize) {
    let exe = std::env::current_exe().unwrap_or_else(|_| "windos-windows".into());
    if let Err(e) = std::process::Command::new(exe).args(["executar", id, &n.to_string()]).spawn() {
        eprintln!("windos-windows: {e}");
    }
}

/// Abre a página do aplicativo na loja.
pub fn store(sheet: &Sheet, id: &str) {
    match gio::AppInfo::launch_default_for_uri(&format!("appstream:{id}"), gio::AppLaunchContext::NONE) {
        Ok(()) => sheet.closer()(),
        Err(e) => {
            eprintln!("windos-windows: loja: {e}");
            sheet.start(&badge("alert"), tr("A loja não abriu"), &[tr("Ela pode não estar instalada neste computador.")]);
            sheet.button(tr("Fechar"), sheet.closer());
        }
    }
}

/// Por que um programa da lista não abriu.
pub enum Why {
    /// Fechou logo depois de abrir.
    Quick,
    NoProton,
    Other(String),
}

/// Um programa do menu que não abriu: diz o motivo e oferece o próximo passo.
pub fn trouble(app: &gtk::Application, p: &Program, why: &Why) {
    let s = Sheet::new(app, &p.name);
    let picture = pictures::of_png(p.icon(), px(47));
    let title = tf!("O {} não abriu", p.name);
    let settings = Settings::load();
    let now = p.proton.unwrap_or(settings.proton);
    match why {
        Why::NoProton => {
            let family = now;
            s.start(&picture, &title, &[tr("Falta baixar o Proton, que faz programas de Windows funcionarem aqui.")]);
            let (sheet, p) = (s.clone(), p.clone());
            s.buttons(tr("Agora não"), tr("Baixar"), s.closer(), move || {
                sheet.start(&badge("download"), tr("Baixando o Proton"), &[&tf!("O {} abre assim que terminar.", p.name)]);
                let (ok, bad, id) = (sheet.clone(), sheet.clone(), p.id.clone());
                download(
                    &sheet,
                    family,
                    None,
                    move || {
                        launch(&id, 0);
                        ok.closer()();
                    },
                    move |why| {
                        bad.start(&badge("alert"), tr("O Proton não baixou"), &[why]);
                        bad.button(tr("Fechar"), bad.closer());
                    },
                );
            });
        }
        Why::Quick => {
            let other = Family::ALL.into_iter().find(|f| *f != now && !proton::installed(*f).is_empty());
            let text = tr("Ele fechou logo depois de começar. Jogos com anti-cheat e programas que instalam driver próprio podem não funcionar.");
            s.start(&picture, &title, &[text]);
            match other {
                Some(f) => {
                    let (p, close) = (p.clone(), s.closer());
                    s.buttons(tr("Fechar"), &tf!("Tentar com o {}", f.name()), s.closer(), move || {
                        p.change(|p| p.proton = Some(f));
                        launch(&p.id, 0);
                        close();
                    });
                }
                None => s.button(tr("Fechar"), s.closer()),
            }
        }
        Why::Other(e) => {
            s.start(&picture, &title, &[e]);
            s.button(tr("Fechar"), s.closer());
        }
    }
    s.window.present();
}

#[cfg(test)]
mod tests {
    #[test]
    fn o_mesmo_programa_em_outra_versao() {
        for (a, b) in [("SuperTuxKart 1.5", "SuperTuxKart 1.6"), ("7-Zip 26.06 (x64 edition)", "7-Zip"), ("Audacity Setup", "Audacity 3.8")] {
            assert_eq!(super::origin(a), super::origin(b));
        }
        assert_ne!(super::origin("Notepad++"), super::origin("Notepad3"));
        assert_eq!(super::origin("Setup 2"), "");
    }
}
