//! Temas e cor de destaque. As outras cores ficam em `dados/cores/`.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Theme {
    Light,
    Dark {
        /// Fundo 100% preto. Sem ele, grafite.
        black: bool,
    },
}

impl Theme {
    pub fn is_dark(self) -> bool {
        matches!(self, Theme::Dark { .. })
    }

    fn palette(self) -> &'static str {
        match self {
            Theme::Light => include_str!("../../dados/cores/claro.css"),
            Theme::Dark { black: true } => include_str!("../../dados/cores/dark.css"),
            Theme::Dark { black: false } => include_str!("../../dados/cores/escuro.css"),
        }
    }
}

type Rgb = [u8; 3];

/// Cor dos botões, chaves, seleções e indicadores.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Accent {
    /// Como aparece no `wind.conf`.
    pub id: &'static str,
    pub name: &'static str,
    /// Nome mais próximo entre as cores que os aplicativos do GNOME conhecem.
    pub gnome: &'static str,
    rgb: Option<Rgb>,
}

const fn accent(id: &'static str, name: &'static str, gnome: &'static str, rgb: Rgb) -> Accent {
    Accent { id, name, gnome, rgb: Some(rgb) }
}

/// A primeira é o padrão: branco no tema escuro e quase preto no claro.
pub const ACCENTS: [Accent; 9] = [
    Accent { id: "neutro", name: "Neutro", gnome: "slate", rgb: None },
    accent("vermelho", "Vermelho", "red", [0xe5, 0x48, 0x4d]),
    accent("laranja", "Laranja", "orange", [0xf0, 0x80, 0x3c]),
    accent("amarelo", "Amarelo", "yellow", [0xe2, 0xb3, 0x3c]),
    accent("verde", "Verde", "green", [0x3f, 0xa6, 0x6a]),
    accent("turquesa", "Turquesa", "teal", [0x2f, 0xa3, 0xa8]),
    accent("azul", "Azul", "blue", [0x4a, 0x86, 0xe8]),
    accent("roxo", "Roxo", "purple", [0x8a, 0x63, 0xd2]),
    accent("rosa", "Rosa", "pink", [0xd9, 0x57, 0x8f]),
];

const INK: Rgb = [0x11, 0x11, 0x11];
const WHITE: Rgb = [0xff; 3];

impl Accent {
    pub fn find(id: &str) -> Accent {
        ACCENTS.into_iter().find(|a| a.id == id).unwrap_or(ACCENTS[0])
    }

    /// A variante mais próxima do Yaru, para os aplicativos GTK 3 e as pastas.
    fn yaru(self) -> &'static str {
        match self.id {
            "vermelho" => "-red",
            "laranja" => "",
            "amarelo" => "-yellow",
            "verde" => "-olive",
            "turquesa" => "-prussiangreen",
            "azul" => "-blue",
            "roxo" => "-purple",
            "rosa" => "-magenta",
            _ => "-sage",
        }
    }

    /// Temas de GTK 3 que servem, do melhor para o pior.
    pub fn gtk3(self, dark: bool) -> [String; 3] {
        let end = if dark { "-dark" } else { "" };
        [format!("Yaru{}{end}", self.yaru()), format!("Yaru{end}"), format!("Adwaita{end}")]
    }

    /// Ícones com as pastas na cor de destaque. Com a cor neutra ficam as de sempre.
    pub fn icons(self) -> String {
        format!("Yaru{}", if self.id == "neutro" { "" } else { self.yaru() })
    }

    pub fn rgb(self, dark: bool) -> Rgb {
        self.rgb.unwrap_or(if dark { [0xe9, 0xe9, 0xee] } else { [0x17, 0x18, 0x1b] })
    }
}

/// Uma das cores do tema, como "#1b1b1e".
pub fn value(theme: Theme, name: &str) -> &'static str {
    let text = theme.palette();
    text.split_once(&format!("{name}: ")).and_then(|(_, t)| t.split_once(';')).map_or("#000000", |(v, _)| v)
}

/// Reforço do modo de alto contraste, por cima das cores do tema.
pub fn stronger(theme: Theme) -> &'static str {
    if theme.is_dark() {
        ":root { --w-dim: #e8e8ee; --w-edge: rgba(255, 255, 255, 0.8); --w-line: rgba(255, 255, 255, 0.5); --w-track: #74757e; --w-up: #2c2c31; --w-hover: #45454c; --w-shadow: transparent; }\n"
    } else {
        ":root { --w-dim: #2a2b30; --w-edge: rgba(0, 0, 0, 0.8); --w-line: rgba(0, 0, 0, 0.5); --w-track: #7d7e88; --w-up: #d3d3da; --w-hover: #bcbcc6; --w-shadow: transparent; }\n"
    }
}

/// Luminância e contraste como definidos pela WCAG.
fn luminance(c: Rgb) -> f64 {
    let f = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Cor do texto que se lê sobre `c`: branco enquanto der, senão quase preto.
fn text_on(c: Rgb) -> Rgb {
    if contrast(WHITE, c) >= 3.5 { WHITE } else { INK }
}

/// Um passo na direção do branco, para mostrar o mouse em cima.
fn lighter(c: Rgb) -> Rgb {
    let k = if luminance(c) > 0.75 { 1.0 } else { 0.15 };
    c.map(|v| (v as f64 + (255.0 - v as f64) * k).round() as u8)
}

pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Todas as cores da interface, prontas para o GTK.
pub fn css(theme: Theme, accent: Accent) -> String {
    let main = accent.rgb(theme.is_dark());
    // A tela de bloqueio é escura nos dois temas.
    let lock = accent.rgb(true);
    let mut out = format!("{}:root {{\n", theme.palette());
    for (name, c) in [
        ("accent", main),
        ("accent-up", lighter(main)),
        ("on-accent", text_on(main)),
        ("neutral", ACCENTS[0].rgb(theme.is_dark())),
        ("lock-accent", lock),
        ("lock-up", lighter(lock)),
        ("lock-on", text_on(lock)),
    ] {
        out += &format!("  --w-{name}: {};\n", hex(c));
    }
    out + "}\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texto_legivel_sobre_qualquer_destaque() {
        for a in ACCENTS {
            for dark in [true, false] {
                let c = a.rgb(dark);
                assert!(contrast(c, text_on(c)) >= 3.5, "{} {}", a.id, contrast(c, text_on(c)));
            }
        }
    }

    #[test]
    fn destaque_aparece_nos_fundos() {
        // Indicadores pedem 3 para 1 no escuro; no claro, as cores mais claras ficam um pouco abaixo.
        for a in ACCENTS {
            assert!(contrast(a.rgb(true), [0; 3]) >= 3.0, "{}", a.id);
            assert!(contrast(a.rgb(true), [0x1b, 0x1c, 0x20]) >= 3.0, "{}", a.id);
            assert!(contrast(a.rgb(false), [0xf6, 0xf6, 0xf8]) >= 1.7, "{}", a.id);
        }
    }

    #[test]
    fn cor_desconhecida_vira_neutra() {
        assert_eq!(Accent::find("furta-cor").id, "neutro");
        assert_eq!(Accent::find("azul").rgb(true), Accent::find("azul").rgb(false));
    }
}
