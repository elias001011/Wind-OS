//! Os atalhos como estão agora, para as telas que falam deles: os da Wind, lidos do arquivo dela, com as trocas que a pessoa
//! fez nas Configurações. Aqui nada é gravado.

use gtk::{gdk, glib};
use std::path::PathBuf;
use wind_ui::config;
use wind_ui::i18n::tr;

/// O que as telas mostram: o nome do atalho no `wind.conf` e o comando dele no `rc.xml`.
#[derive(Clone, Copy)]
pub enum Key {
    Panel,
    Settings,
    Files,
    Areas,
    Layouts,
    Capture,
}

impl Key {
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Key::Panel => ("painel", "painel"),
            Key::Settings => ("configuracoes", "configuracoes"),
            Key::Files => ("arquivos", "arquivos"),
            Key::Areas => ("areas", "areas"),
            Key::Layouts => ("layouts", "layouts"),
            Key::Capture => ("area", "captura-area"),
        }
    }
}

pub struct Keys {
    file: glib::KeyFile,
    rc: String,
}

impl Keys {
    pub fn load() -> Self {
        let own: PathBuf = glib::user_config_dir().join("wind/labwc/rc.xml");
        let rc = std::fs::read_to_string(own).or_else(|_| std::fs::read_to_string(config::data_file("labwc/rc.xml")));
        Keys { file: config::read(), rc: rc.unwrap_or_default() }
    }

    /// Como a pessoa lê, "Super + Shift + S", ou nada se ela tirou o atalho.
    pub fn shown(&self, key: Key) -> Option<String> {
        self.combo(key).map(|c| label(&c))
    }

    fn combo(&self, key: Key) -> Option<String> {
        let (id, command) = key.names();
        if let Some(c) = self.text("atalhos", id).filter(|c| valid(c)) {
            return (c != "nenhum").then_some(c);
        }
        // Uma combinação de fábrica que a pessoa deu a outra função deixou de ser desta.
        let keys = self.file.keys("atalhos").unwrap_or_default();
        let moved = keys.iter().filter_map(|k| self.text("atalhos", k));
        let groups = self.file.groups();
        let own = groups.iter().filter(|g| g.starts_with("atalho ")).filter_map(|g| self.text(g, "teclas"));
        let taken: Vec<String> = moved.chain(own).collect();
        let ends = format!("command=\"wind-shell {command}\"");
        let mut all: Vec<&str> = self.rc.lines().filter(|l| l.contains(&ends)).filter_map(combo_of).collect();
        all.retain(|c| !taken.iter().any(|t| same(t, c)));
        // Nem todo teclado tem a tecla Print: com Super vale em todos.
        all.sort_by_key(|c| !c.contains("W-"));
        all.first().map(|c| c.to_string())
    }

    fn text(&self, group: &str, key: &str) -> Option<String> {
        self.file.string(group, key).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }
}

fn valid(combo: &str) -> bool {
    combo.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// A combinação de uma linha `<keybind key="…">`.
fn combo_of(line: &str) -> Option<&str> {
    let (_, rest) = line.trim_start().strip_prefix("<keybind ")?.split_once("key=\"")?;
    Some(rest.split_once('"')?.0)
}

/// "W-S-s" em partes: os modificadores e a tecla.
fn parts(combo: &str) -> (Vec<char>, &str) {
    let (mut mods, mut rest) = (Vec::new(), combo);
    while let Some((m, r)) = rest.split_once('-').filter(|(m, r)| m.len() == 1 && "WCAS".contains(m) && !r.is_empty()) {
        mods.extend(m.chars());
        rest = r;
    }
    mods.sort_unstable();
    (mods, rest)
}

fn same(a: &str, b: &str) -> bool {
    let ((am, ak), (bm, bk)) = (parts(a), parts(b));
    am == bm && ak.eq_ignore_ascii_case(bk)
}

/// O mesmo texto que a página Teclado das Configurações mostra.
fn label(combo: &str) -> String {
    let (mods, key) = parts(combo);
    let named = [('W', "Super"), ('C', "Ctrl"), ('A', "Alt"), ('S', "Shift")];
    let mut out: Vec<String> = named.iter().filter(|(m, _)| mods.contains(m)).map(|(_, n)| n.to_string()).collect();
    out.push(match key {
        "Left" => "←".into(),
        "Right" => "→".into(),
        "Up" => "↑".into(),
        "Down" => "↓".into(),
        "Escape" => "Esc".into(),
        "Return" => "Enter".into(),
        "space" => tr("Espaço").into(),
        "Delete" => "Del".into(),
        _ => match gdk::Key::from_name(key).and_then(|k| k.to_unicode()).filter(|c| !c.is_control() && !c.is_whitespace()) {
            Some(c) => c.to_uppercase().collect(),
            None => key.replace('_', " "),
        },
    });
    out.join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const RC: &str = r#"
    <keybind key="W-i"><action name="Execute" command="wind-shell configuracoes" /></keybind>
    <keybind key="S-Print"><action name="Execute" command="wind-shell captura-area" /></keybind>
    <keybind key="W-S-s"><action name="Execute" command="wind-shell captura-area" /></keybind>
    <keybind key="W-z"><action name="Execute" command="wind-shell layouts" /></keybind>
    <keybind key="W-Tab"><action name="Execute" command="wind-shell areas" /></keybind>"#;

    fn keys(conf: &str) -> Keys {
        let file = glib::KeyFile::new();
        file.load_from_data(conf, glib::KeyFileFlags::NONE).unwrap();
        Keys { file, rc: RC.into() }
    }

    #[test]
    fn default_ones_come_from_the_file_of_wind() {
        let k = keys("");
        assert_eq!(k.shown(Key::Settings).as_deref(), Some("Super + I"));
        assert_eq!(k.shown(Key::Capture).as_deref(), Some("Super + Shift + S"));
        assert_eq!(k.shown(Key::Areas).as_deref(), Some("Super + Tab"));
        assert_eq!(k.shown(Key::Files), None);
    }

    #[test]
    fn follows_what_the_person_changed() {
        let k = keys("[atalhos]\nlayouts=C-A-Up\nareas=nenhum\nterminal=W-I\n[atalho 1]\ncomando=x\nteclas=S-W-S\n");
        assert_eq!(k.shown(Key::Layouts).as_deref(), Some("Ctrl + Alt + ↑"));
        assert_eq!(k.shown(Key::Areas), None);
        assert_eq!(k.shown(Key::Settings), None);
        assert_eq!(k.shown(Key::Capture).as_deref(), Some("Shift + Print"));
        // Uma combinação estragada não vale: fica a de fábrica.
        assert_eq!(keys("[atalhos]\nlayouts=\"><x\n").shown(Key::Layouts).as_deref(), Some("Super + Z"));
    }
}
