//! Idioma da interface. O código é escrito em português, que é também a chave da tradução.
//! Em qualquer outro idioma aparece o inglês, de `idiomas/en.po`.

use std::collections::HashMap;
use std::sync::OnceLock;

const ENGLISH: &str = include_str!("../../idiomas/en.po");

type Table = HashMap<&'static str, &'static str>;

/// Vazio quando a pessoa usa português: nada é lido nem guardado.
fn table() -> Option<&'static Table> {
    static TABLE: OnceLock<Option<Table>> = OnceLock::new();
    TABLE.get_or_init(|| (!portuguese()).then(|| read(ENGLISH))).as_ref()
}

/// Segue o idioma da sessão. Nos testes automáticos é sempre português.
pub fn portuguese() -> bool {
    static PT: OnceLock<bool> = OnceLock::new();
    *PT.get_or_init(|| cfg!(test) || speaks(|k| std::env::var(k).ok()))
}

fn speaks(var: impl Fn(&str) -> Option<String>) -> bool {
    let get = |k| var(k).filter(|v| !v.is_empty());
    let Some(locale) = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(get) else { return false };
    // Como no gettext: LANGUAGE manda, menos quando não há idioma nenhum.
    let plain = locale == "C" || locale.starts_with("C.") || locale == "POSIX";
    let first = get("LANGUAGE").filter(|_| !plain).unwrap_or(locale);
    first.split(':').next().is_some_and(|l| l == "pt" || l.starts_with("pt_") || l.starts_with("pt."))
}

/// O texto no idioma da pessoa.
pub fn tr(text: &'static str) -> &'static str {
    table().and_then(|t| t.get(text).copied()).unwrap_or(text)
}

/// O mesmo para um texto que chegou pronto, como o motivo que o ajudante de administrador dá.
pub fn known(text: &str) -> &str {
    table().and_then(|t| t.get(text).copied()).unwrap_or(text)
}

/// Troca cada "{}" pelo próximo valor, ou "{1}", "{2}" pelo valor daquela posição.
pub fn fill(text: &str, values: &[String]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let (mut rest, mut next) = (text, 0);
    while let Some((before, after)) = rest.split_once('{') {
        let Some((at, end)) = after.split_once('}') else { break };
        out.push_str(before);
        let i = at.parse().map_or(next, |n: usize| n.saturating_sub(1));
        out.push_str(values.get(i).map_or("", |v| v));
        next += 1;
        rest = end;
    }
    out + rest
}

/// Como `format!`, com o texto traduzido antes. Só aceita "{}".
macro_rules! tf {
    ($text:literal $(, $value:expr)* $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($text), &[$($value.to_string()),*])
    };
}

/// Lê pares de `msgid` e `msgstr` de uma linha só, que é como o arquivo é escrito.
fn read(po: &'static str) -> Table {
    let mut out = Table::new();
    let mut id = "";
    for line in po.lines() {
        let quoted = |l: &'static str| l.trim().strip_prefix('"').and_then(|l| l.strip_suffix('"'));
        if let Some(t) = line.strip_prefix("msgid ").and_then(quoted) {
            id = clean(t);
        } else if let Some(t) = line.strip_prefix("msgstr ").and_then(quoted)
            && !id.is_empty()
            && !t.is_empty()
        {
            out.insert(id, clean(t));
        }
    }
    out
}

/// Desfaz os sinais de escape. Quase nenhum texto tem, e esses poucos ficam guardados à parte.
fn clean(t: &'static str) -> &'static str {
    if t.contains('\\') { Box::leak(t.replace("\\n", "\n").replace("\\\"", "\"").replace("\\\\", "\\").into_boxed_str()) } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_session_language() {
        let with = |vars: &[(&str, &str)]| speaks(|k| vars.iter().find(|v| v.0 == k).map(|v| v.1.to_string()));
        assert!(
            with(&[("LANG", "pt_BR.UTF-8")])
                && with(&[("LANG", "pt_PT.UTF-8")])
                && with(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "pt_BR:en")])
        );
        assert!(!with(&[]) && !with(&[("LANG", "C.UTF-8"), ("LANGUAGE", "pt")]) && !with(&[("LANG", "es_ES.UTF-8")]));
        assert!(
            with(&[("LANG", "en_US.UTF-8"), ("LC_ALL", "pt_BR.UTF-8")]) && !with(&[("LANG", "pt_BR.UTF-8"), ("LC_ALL", "en_US.UTF-8")])
        );
    }

    #[test]
    fn fills_in_any_order() {
        let v = ["a".to_string(), "b".to_string()];
        assert_eq!(fill("{} de {}", &v), "a de b");
        assert_eq!(fill("{2}: {1}!", &v), "b: a!");
        assert_eq!(tf!("Versão {}", 3), "Versão 3");
    }

    /// Todo texto marcado no código precisa ter tradução, com os mesmos espaços para valores.
    #[test]
    fn everything_is_translated() {
        let table = read(ENGLISH);
        for (pt, en) in &table {
            assert_eq!(pt.matches('{').count(), en.matches('{').count(), "{pt}");
        }
        let mut missing = Vec::new();
        let mut dirs = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(d) = dirs.pop() {
            for f in std::fs::read_dir(d).unwrap().flatten().map(|f| f.path()).filter(|f| !f.ends_with("example.rs")) {
                if f.is_dir() {
                    dirs.push(f);
                    continue;
                }
                let code = std::fs::read_to_string(&f).unwrap();
                let code = code.split("#[cfg(test)]\nmod tests").next().unwrap();
                for start in ["tr(", "tf!(", "title: ", "detail: "] {
                    for (at, _) in code.match_indices(start) {
                        // "str(" e parecidos não são a nossa.
                        if code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                            continue;
                        }
                        // O texto pode estar na linha de baixo.
                        let Some(rest) = code[at + start.len()..].trim_start().strip_prefix('"') else { continue };
                        let text = rest.split('"').next().unwrap().replace("\\n", "\n");
                        if !table.contains_key(text.as_str()) && !text.is_empty() {
                            missing.push(text);
                        }
                    }
                }
            }
        }
        // Os nomes das cores ficam em uma tabela.
        missing.extend(super::super::colors::ACCENTS.iter().map(|a| a.name.to_string()).filter(|n| !table.contains_key(n.as_str())));
        assert!(missing.is_empty(), "sem tradução: {missing:#?}");
    }
}
