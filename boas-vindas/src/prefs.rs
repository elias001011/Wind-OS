//! As preferências da Wind que as boas-vindas mudam: tema, cor de destaque, clima e fundo. O arquivo é o `wind.conf`, o
//! mesmo das Configurações. Só as chaves escolhidas aqui são tocadas.

use std::process::{Command, Stdio};
use wind_ui::config;

/// Há clima ligado, e em que cidade.
pub fn weather() -> (bool, String) {
    let style = config::text("clima", "estilo").unwrap_or_default();
    (!style.is_empty() && style != "nao", config::text("clima", "cidade").unwrap_or_default())
}

/// Na primeira escolha de cidade fica compacto; quem já escolheu o quadro
/// não perde o estilo ao trocar de cidade.
pub fn weather_style() -> &'static str {
    match config::text("clima", "estilo").as_deref() {
        Some("quadro") => "quadro",
        _ => "compacto",
    }
}

/// Grava e pede à Wind que leia de novo.
pub fn save(all: &[(&str, &str, &str)]) {
    all.iter().for_each(|(group, key, value)| config::save(group, key, value));
    // Sem esperar: se a Wind não estiver aberta, ela lê o arquivo quando abrir.
    if crate::system::has("wind-shell")
        && let Ok(mut c) = Command::new("wind-shell").arg("recarregar").stderr(Stdio::null()).spawn()
    {
        std::thread::spawn(move || c.wait());
    }
}
