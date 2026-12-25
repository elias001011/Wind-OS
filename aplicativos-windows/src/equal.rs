//! Procura, na nossa lista, a versão para Linux de um programa. Nada sai do computador.

const LIST: &str = include_str!("../dados/equivalentes.txt");

#[derive(Clone, Debug, PartialEq)]
pub struct Equal {
    /// O mesmo programa, e não um parecido.
    pub same: bool,
    pub name: &'static str,
    pub id: &'static str,
    /// Outros códigos com que o aplicativo pode já estar instalado.
    pub others: Vec<&'static str>,
}

/// Minúsculas e só letras e números, separados por um espaço: "VLC-3.0_win64" vira "vlc 3 0 win 64".
fn words(text: &str) -> String {
    let mut out = String::from(" ");
    let mut last = ' ';
    for c in text.to_lowercase().chars() {
        let c = if c.is_alphanumeric() || c == '+' { c } else { ' ' };
        // "notepad8" e "win64": o número é outra palavra.
        if last.is_alphabetic() && c.is_numeric() && c != ' ' {
            out.push(' ');
        }
        if c != ' ' || last != ' ' {
            out.push(c);
        }
        last = c;
    }
    if last != ' ' {
        out.push(' ');
    }
    out
}

/// `names` são o nome do arquivo, o do produto e o original.
pub fn find(names: &[&str]) -> Option<Equal> {
    let texts: Vec<String> = names.iter().map(|n| words(n.trim_end_matches(".exe").trim_end_matches(".msi"))).collect();
    let lines = LIST.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    let hits = lines.filter_map(|l| {
        let p: Vec<&'static str> = l.split('|').map(str::trim).collect();
        let hit = p[0].split(',').map(words).filter(|n| texts.iter().any(|t| t.contains(n.as_str()))).map(|n| n.len()).max()?;
        let others = p.get(4).map(|o| o.split_whitespace().collect()).unwrap_or_default();
        Some((hit, Equal { same: p[1] == "igual", name: p[2], id: p[3], others }))
    });
    hits.max_by_key(|h| h.0).map(|h| h.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(names: &[&str]) -> &'static str {
        find(names).map_or("", |e| e.name)
    }

    #[test]
    fn acha_pelos_nomes_de_verdade() {
        assert_eq!(name(&["vlc-3.0.23-win64.exe"]), "VLC");
        assert_eq!(name(&["7z2606-x64.exe", "7-Zip"]), "File Roller");
        assert_eq!(name(&["npp.8.9.9.1.Installer.x64.exe", "Notepad++"]), "Notepad Next");
        assert_eq!(name(&["SteamSetup.exe"]), "Steam");
        assert_eq!(name(&["Firefox Installer.exe"]), "Firefox");
        assert_eq!(name(&["ChromeSetup.exe"]), "Google Chrome");
        assert_eq!(name(&["Photoshop_Set-Up.exe"]), "GIMP");
        assert_eq!(name(&["x.exe", "Microsoft Visual Studio Code"]), "Visual Studio Code");
    }

    #[test]
    fn nao_confunde() {
        // "obsidian" não é "obs", nem "steamworld" é a Steam.
        assert_eq!(name(&["Obsidian-1.9.exe"]), "Obsidian");
        assert_eq!(name(&["SteamWorldDig.exe"]), "");
        assert_eq!(name(&["setup.exe"]), "");
        assert_eq!(name(&["jogo.exe", "Meu Jogo"]), "");
    }
}
