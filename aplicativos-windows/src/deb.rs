//! Pacotes .deb baixados: mostra o que vai ser instalado antes de pedir a senha, e recusa o que estragaria o sistema.
//!
//! Aqui só se lê e se faz a conta. Quem instala é o ajudante da Wind (`wind-sistema arquivo`), que confere tudo de novo
//! numa cópia dele: entre a pergunta e a senha, o arquivo da pessoa pode ter mudado.

use crate::menu::{self, Temp};
use crate::pe::plain;
use crate::sheet::{self, Sheet, badge};
use crate::ui::{self, px};
use crate::{equal, open, pictures};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use wind_ui::i18n::tr;
use wind_ui::tf;

const HELPER: &str = "/usr/lib/wind/wind-sistema";
const LOG: &str = "/var/log/wind-sistema.log";

#[derive(Clone, Debug, Default, PartialEq)]
struct Package {
    package: String,
    /// O nome do aplicativo, quando ele tem um atalho; senão, o do pacote.
    name: String,
    version: String,
    maker: String,
    bytes: u64,
    icon: Option<PathBuf>,
    /// Traz um endereço de atualizações próprio.
    source: bool,
    sha256: String,
    /// Versão que já está no computador.
    have: Option<String>,
    /// Versão que o Debian, ou outro endereço já cadastrado, oferece.
    offered: Option<String>,
}

/// O que mudaria no computador, pela conta do próprio apt.
#[derive(Clone, Debug, Default, PartialEq)]
struct Plan {
    /// Outros pacotes que entram junto.
    more: Vec<String>,
    out: Vec<String>,
    download: u64,
}

fn output(program: &str, args: &[&str]) -> (String, String) {
    let out = Command::new(program).args(args).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).output();
    out.map(|o| (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())).unwrap_or_default()
}

/// Um campo do arquivo de controle, na primeira linha dele.
fn field(control: &str, name: &str) -> String {
    let line = control.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':'));
    plain(line.unwrap_or_default().trim())
}

/// O que dá para saber sem instalar. O erro é a frase para a pessoa.
fn read(file: &Path, temp: &Path) -> Result<Package, String> {
    let bad = || tr("O arquivo está incompleto ou com defeito. Baixe de novo.").to_string();
    let (control, files) = (temp.join("controle"), temp.join("arquivos"));
    fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    if !menu::boxed(file, temp, &["dpkg-deb", "--control", "/programa", "/sai/controle"]) {
        return Err(bad());
    }
    let text = menu::real(&control.join("control"), temp).and_then(|f| fs::read(f).ok()).ok_or_else(bad)?;
    let text = String::from_utf8_lossy(&text);
    let package = field(&text, "Package");
    let valid = |p: &str| p.len() > 1 && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ".+-".contains(c)) && !p.starts_with(['.', '-', '+']);
    if !valid(&package) {
        return Err(bad());
    }
    let arch = field(&text, "Architecture");
    let (own, foreign) = (output("dpkg", &["--print-architecture"]).0, output("dpkg", &["--print-foreign-architectures"]).0);
    if arch != "all" && !own.lines().chain(foreign.lines()).any(|a| a.trim() == arch) {
        return Err(tf!("Ele foi feito para computadores {}, e o seu é {}. Baixe a versão certa.", arch, own.trim()));
    }
    // Só o que mostra: atalhos e ícones. O resto do pacote nem é aberto.
    let take = "dpkg-deb --fsys-tarfile /programa | tar -x -C /sai/arquivos --no-same-owner --wildcards \
                '*.desktop' '*/hicolor/*/apps/*.png' '*/hicolor/*/apps/*.svg' '*/pixmaps/*.png' '*/sources.list.d/*' 2>/dev/null; true";
    menu::boxed(file, temp, &["sh", "-c", take]);
    let mut all = Vec::new();
    walk(&files, &mut all);
    let shown = |p: &&PathBuf| p.extension().is_some_and(|e| e == "desktop") && p.to_string_lossy().contains("/share/applications/");
    let mut desktops: Vec<&PathBuf> = all.iter().filter(shown).filter(|p| !hidden(p)).collect();
    // Entre vários atalhos, o do nome do pacote, e depois o de nome mais curto.
    desktops.sort_by_key(|p| (!p.to_string_lossy().contains(&package), p.as_os_str().len()));
    let face = desktops.first().and_then(|d| menu::described(d));
    let icon_name = desktops.first().and_then(|d| {
        let k = glib::KeyFile::new();
        k.load_from_file(d, glib::KeyFileFlags::NONE).ok()?;
        k.string("Desktop Entry", "Icon").ok().map(|i| i.to_string())
    });
    let size = |p: &PathBuf| p.to_string_lossy().split('/').find_map(|s| s.split_once('x')?.0.parse::<u32>().ok()).unwrap_or(64);
    let icon = icon_name.and_then(|n| {
        let same = |p: &&PathBuf| p.file_stem().is_some_and(|s| s == n.as_str()) || p.to_string_lossy().ends_with(&n);
        all.iter().filter(same).filter(|p| p.extension().is_some_and(|e| e == "png" || e == "svg")).max_by_key(|p| size(p).min(256)).cloned()
    });
    let scripts = ["preinst", "postinst", "config"].iter().filter_map(|s| menu::real(&control.join(s), temp)).filter_map(|f| fs::read(f).ok());
    let source = all.iter().any(|p| p.to_string_lossy().contains("/sources.list.d/"))
        || scripts.into_iter().any(|t| String::from_utf8_lossy(&t).contains("sources.list"));
    let sum = output("sha256sum", &["--", &file.to_string_lossy()]).0;
    let maker = field(&text, "Maintainer");
    let have = output("dpkg-query", &["-W", "-f", "${db:Status-Abbrev}\t${Version}", &package]).0;
    let policy = output("apt-cache", &["policy", &package]).0;
    Ok(Package {
        name: face.map(|f| f.name).filter(|n| !n.is_empty()).unwrap_or(package.clone()),
        version: field(&text, "Version"),
        maker: maker.split('<').next().unwrap_or_default().trim().into(),
        bytes: field(&text, "Installed-Size").parse::<u64>().unwrap_or(0) * 1024,
        icon,
        source,
        sha256: sum.trim_start_matches('\\').split(' ').next().unwrap_or_default().into(),
        have: have.split_once('\t').filter(|(s, _)| s.starts_with("ii")).map(|(_, v)| v.into()),
        offered: offered(&policy),
        package,
    })
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for d in fs::read_dir(dir).into_iter().flatten().flatten() {
        match d.file_type() {
            Ok(t) if t.is_dir() => walk(&d.path(), out),
            // Um atalho para fora do pacote não entra.
            Ok(t) if t.is_file() && out.len() < 5000 => out.push(d.path()),
            _ => {}
        }
    }
}

fn hidden(desktop: &Path) -> bool {
    let k = glib::KeyFile::new();
    k.load_from_file(desktop, glib::KeyFileFlags::NONE).is_err() || k.boolean("Desktop Entry", "NoDisplay").unwrap_or(false)
}

/// A versão que os endereços cadastrados têm, e não a que só está instalada.
fn offered(policy: &str) -> Option<String> {
    let candidate = policy.lines().find_map(|l| l.trim().strip_prefix("Candidate: "))?;
    let online = policy.lines().any(|l| l.contains("http") && l.trim_start().starts_with(|c: char| c.is_ascii_digit()));
    (online && candidate != "(none)").then(|| candidate.to_string())
}

/// Pacotes sem os quais o sistema ou a interface não funciona.
fn vital(package: &str) -> bool {
    package == "wind" || package.starts_with("windos-") || package.starts_with("wind-")
}

/// Lê a conta do apt. `text` é a simulação e `errors` o que ele reclamou.
fn plan(text: &str, errors: &str, own: &str) -> Result<Plan, String> {
    let names = |start: &str| -> Vec<String> {
        let found = text.lines().filter_map(|l| l.strip_prefix(start)?.split_whitespace().next());
        found.map(|p| p.split(':').next().unwrap_or(p).to_string()).collect()
    };
    let (new, out) = (names("Inst "), names("Remv "));
    if errors.lines().chain(text.lines()).any(|l| l.contains("essential packages will be removed") || l.contains("Essential packages were removed"))
        || out.iter().any(|p| vital(p))
    {
        return Err(tr("Ele tiraria peças de que o sistema precisa para funcionar.").into());
    }
    if errors.contains("lock") && errors.contains("Could not get") {
        return Err(tr("Outro programa está instalando pacotes. Tente de novo quando ele terminar.").into());
    }
    if !new.iter().any(|p| p == own) {
        let missing = |l: &str| Some(l.split_once("Depends: ")?.1.split(' ').next()?.to_string()).filter(|_| l.contains("not installable") || l.contains("not going to be installed"));
        let list: Vec<String> = text.lines().chain(errors.lines()).filter_map(missing).map(|p| plain(&p)).take(3).collect();
        return Err(if list.is_empty() {
            tr("O sistema não aceitou este pacote. Ele pode ser de outra versão do Debian ou do Ubuntu.").into()
        } else {
            tf!("Ele precisa de peças que não existem para este sistema: {}. Ele deve ser de outra versão do Debian ou do Ubuntu.", list.join(", "))
        });
    }
    Ok(Plan { more: new.into_iter().filter(|p| p != own).collect(), out, download: 0 })
}

fn calculate(file: &Path, own: &str) -> Result<Plan, String> {
    let path = file.to_string_lossy();
    // O apt só entende um arquivo pelo caminho completo.
    let (text, errors) = output("apt-get", &["-s", "-q", "install", "--reinstall", &path]);
    let mut p = plan(&text, &errors, own)?;
    if !p.more.is_empty() {
        let list = output("apt-get", &["-y", "-q", "--print-uris", "install", &path]).0;
        // 'https://…' nome tamanho soma
        p.download = list.lines().filter(|l| l.starts_with("'http")).filter_map(|l| l.split(' ').nth(2)?.parse::<u64>().ok()).sum();
    }
    Ok(p)
}

fn older(a: &str, b: &str) -> bool {
    Command::new("dpkg").args(["--compare-versions", a, "lt", b]).status().is_ok_and(|s| s.success())
}

struct Deb {
    sheet: Sheet,
    file: PathBuf,
    _temp: Option<Temp>,
}

/// É um .deb? Pelo começo do arquivo, e não pelo nome.
pub fn is(file: &Path) -> bool {
    use std::io::Read;
    let mut d = [0u8; 21];
    fs::File::open(file).and_then(|mut f| f.read_exact(&mut d)).is_ok() && &d == b"!<arch>\ndebian-binary"
}

pub fn show(app: &gtk::Application, file: &Path) {
    let s = Sheet::new(app, tr("Instalar pacote"));
    let name = sheet::name_from(&file.file_name().unwrap_or_default().to_string_lossy());
    s.start(&badge("package"), &name, &[tr("Vendo o que ele instala.")]);
    let bar = gtk::ProgressBar::builder().css_classes(["set-progress"]).margin_top(px(24)).pulse_step(0.08).build();
    s.add(&bar);
    let beat = open::pulse(&bar);
    s.window.present();
    let temp = Temp::new().ok();
    let to = temp.as_ref().map(|t| t.0.clone()).unwrap_or_default();
    let me = Rc::new(Deb { sheet: s, file: file.into(), _temp: temp });
    glib::spawn_future_local(async move {
        let file = me.file.clone();
        let found = gio::spawn_blocking(move || {
            let p = read(&file, &to)?;
            let plan = calculate(&file, &p.package);
            Ok::<_, String>((p, plan))
        });
        let found = found.await;
        beat.remove();
        match found {
            Ok(Ok((p, plan))) => me.ask(p, plan, true),
            Ok(Err(why)) => me.failed(&name, &why),
            Err(_) => me.failed(&name, tr("Algo parou no meio.")),
        }
    });
}

impl Deb {
    fn picture(&self, p: &Package) -> gtk::Widget {
        pictures::of_png(p.icon.clone(), px(52))
    }

    fn ask(self: &Rc<Self>, p: Package, plan: Result<Plan, String>, suggest: bool) {
        let s = &self.sheet;
        // Já ter o programa responde à sugestão: a pessoa escolheu este.
        if suggest
            && p.have.is_none()
            && let Some(e) = equal::find(&[&p.name, &p.package]).filter(|e| e.same)
        {
            s.start(&self.picture(&p), &tf!("O {} também está na loja", e.name), &[tr("Por lá ele se atualiza junto com o sistema.")]);
            let (me, close) = (self.clone(), s.closer());
            return s.buttons(
                tr("Instalar mesmo assim"),
                tr("Abrir a loja"),
                move || me.ask(p.clone(), plan.clone(), false),
                move || {
                    open::store(e.id);
                    close();
                },
            );
        }
        let plan = match plan {
            Ok(plan) => plan,
            Err(why) => return self.failed(&p.name, &why),
        };
        if let Some(have) = p.have.as_ref().filter(|h| older(&p.version, h)) {
            s.start(&self.picture(&p), &tf!("O {} que você tem é mais novo", p.name), &[&tf!("Você tem a versão {}, e este arquivo traz a {}.", have, p.version)]);
            return s.button(tr("Fechar"), s.closer());
        }
        let again = p.have.as_deref() == Some(p.version.as_str());
        let title = match &p.have {
            None => tf!("Instalar o {}?", p.name),
            Some(_) if again => tf!("O {} já está instalado", p.name),
            Some(_) => tf!("Atualizar o {}?", p.name),
        };
        let mut lines = vec![match &p.have {
            Some(have) if !again => tf!("Da versão {} para a {}", have, p.version),
            _ => tf!("Versão {}", p.version),
        }];
        if p.bytes > 0 {
            lines.push(tf!("{} no disco", ui::size(p.bytes)));
        }
        s.start(&self.picture(&p), &title, &lines.iter().map(String::as_str).collect::<Vec<_>>());
        let card = s.card();
        let trust = tr("É o que o arquivo diz. Ao instalar, ele pode mudar o sistema inteiro: só siga se confiar de onde veio.");
        let maker = if p.maker.is_empty() { tr("Não diz quem fez").into() } else { tf!("Feito por {}", p.maker) };
        card.add(&ui::row(Some(&ui::dim_icon("shield")), &maker, trust, None));
        if !plan.more.is_empty() {
            let title = if plan.more.len() == 1 { tr("Instala mais 1 pacote").into() } else { tf!("Instala mais {} pacotes", plan.more.len()) };
            let mut detail = plan.more.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
            if plan.more.len() > 4 {
                detail = tf!("{} e outros", detail);
            }
            if plan.download > 0 {
                detail = tf!("{}. Baixa {}.", detail, ui::size(plan.download));
            }
            card.add(&ui::row(Some(&ui::dim_icon("package")), &title, &detail, None));
        }
        if !plan.out.is_empty() {
            card.add(&ui::row(Some(&ui::dim_icon("trash")), tr("Tira do computador"), &plan.out.join(", "), None));
        }
        let (title, detail) = match &p.offered {
            _ if p.source => (tr("Atualiza junto com o sistema").to_string(), tr("Ele cadastra o endereço de atualizações de quem o fez.")),
            Some(v) => (tf!("O Debian também tem, na versão {}", v), tr("A de lá se atualiza junto com o sistema.")),
            None => (tr("Não se atualiza sozinho").to_string(), tr("Para atualizar, baixe a versão nova e abra aqui.")),
        };
        card.add(&ui::row(Some(&ui::dim_icon("restart")), &title, detail, None));
        let yes = match &p.have {
            None => tr("Instalar"),
            Some(_) if again => tr("Reinstalar"),
            Some(_) => tr("Atualizar"),
        };
        let me = self.clone();
        s.buttons(tr("Cancelar"), yes, s.closer(), move || me.clone().install(p.clone(), plan.clone()));
    }

    fn install(self: Rc<Self>, p: Package, plan: Plan) {
        let s = &self.sheet;
        s.start(&self.picture(&p), &tf!("Instalando o {}", p.name), &[tr("O sistema pede a sua senha antes de começar.")]);
        let bar = gtk::ProgressBar::builder().css_classes(["set-progress"]).margin_top(px(24)).pulse_step(0.08).build();
        s.add(&bar);
        let beat = open::pulse(&bar);
        glib::spawn_future_local(async move {
            let (file, sum) = (self.file.clone(), p.sha256.clone());
            let end = gio::spawn_blocking(move || {
                let mut c = Command::new("pkexec");
                c.arg(HELPER).arg("arquivo").arg(file).arg(sum).stdin(Stdio::null());
                c.status().ok().and_then(|s| s.code())
            });
            let end = end.await;
            beat.remove();
            match end {
                Ok(Some(0)) => self.done(&p),
                // Cancelar a senha volta para a pergunta.
                Ok(Some(126)) => self.ask(p, Ok(plan), false),
                Ok(Some(127)) => self.failed(&p.name, tr("A senha de administrador não foi confirmada.")),
                _ => self.failed(&p.name, &reason(&fs::read_to_string(LOG).unwrap_or_default())),
            }
        });
    }

    fn done(&self, p: &Package) {
        let s = &self.sheet;
        // O atalho de verdade, já instalado.
        let files = output("dpkg", &["-L", &p.package]).0;
        let apps = files.lines().filter(|l| l.contains("/share/applications/") && l.ends_with(".desktop") && !hidden(Path::new(l)));
        let app = apps.filter_map(gio_unix::DesktopAppInfo::from_filename).min_by_key(|a| a.name() != p.name.as_str());
        let Some(app) = app else {
            s.start(&self.picture(p), &tf!("O {} está instalado", p.name), &[tr("Ele não tem janela: é para usar no terminal.")]);
            return s.button(tr("Fechar"), s.closer());
        };
        s.start(&self.picture(p), &tf!("O {} está pronto", p.name), &[tr("Ele está no seu menu.")]);
        let close = s.closer();
        s.buttons(tr("Fechar"), tr("Abrir"), s.closer(), move || {
            if let Err(e) = app.launch(&[], gio::AppLaunchContext::NONE) {
                eprintln!("windos-windows: {e}");
            }
            close();
        });
    }

    fn failed(&self, name: &str, why: &str) {
        let s = &self.sheet;
        s.start(&badge("alert"), &tf!("Não dá para instalar o {}", name), &[why]);
        s.button(tr("Fechar"), s.closer());
    }
}

/// O que o ajudante escreveu antes de parar.
fn reason(log: &str) -> String {
    let line = log.lines().rev().find_map(|l| l.strip_prefix("E: ")).unwrap_or_default();
    if line.to_lowercase().contains("lock") {
        return tr("Outro programa está instalando pacotes. Tente de novo quando ele terminar.").into();
    }
    if line.contains("Failed to fetch") || line.contains("Unable to fetch") {
        return tr("Não consegui baixar o que ele precisa. Confira a internet.").into();
    }
    if line.is_empty() { tr("A instalação parou no meio.").into() } else { tf!("A instalação parou: {}.", plain(line.trim_end_matches('.'))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_a_conta_do_apt() {
        let ok = plan("Inst libx (1.0 Debian:testing [amd64])\nInst heroic (2.22.4 local-deb [amd64])\nConf libx (1.0)\n", "", "heroic").unwrap();
        assert_eq!((ok.more, ok.out), (vec!["libx".to_string()], vec![]));
        let bad = "The following packages have unmet dependencies:\n heroic : Depends: libssl1.1 (>= 1.1.0) but it is not installable\n";
        assert!(plan(bad, "E: Unable to correct problems, you have held broken packages.", "heroic").unwrap_err().contains("libssl1.1"));
        assert!(plan("Remv windos-base [1]\nInst x (1 local-deb [all])\n", "", "x").is_err());
        assert!(plan("Remv wind [0.7]\nInst x (1 local-deb [all])\n", "", "x").is_err());
    }

    #[test]
    fn sabe_se_o_debian_tem() {
        let online = "bat:\n  Installed: (none)\n  Candidate: 0.26.1-1\n  Version table:\n     0.26.1-1 500\n        500 https://deb.debian.org/debian testing/main amd64 Packages\n";
        assert_eq!(offered(online).as_deref(), Some("0.26.1-1"));
        let local = "x:\n  Installed: 1.0\n  Candidate: 1.0\n  Version table:\n *** 1.0 100\n        100 /var/lib/dpkg/status\n";
        assert_eq!(offered(local), None);
    }
}
