//! Ícones próprios da Wind, desenhados como traços direto no GTK.
//! Assim não dependem do tema instalado e seguem a cor do texto (CSS `color`).

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk};
use std::cell::{Cell, RefCell};

/// Desenho em uma grade de 24x24. `stroke` vira linha, `fill` vira área cheia.
#[derive(Clone, Default)]
pub struct Shape {
    pub stroke: String,
    pub fill: String,
    /// Linhas apagadas, para mostrar o que falta (sinal do Wi-Fi).
    pub faint: String,
    /// Partes com cor própria, de trás para a frente. Com elas, o resto não é usado.
    pub paint: Vec<Paint>,
}

/// Uma parte colorida: a cor no tema escuro, no claro, e o caminho.
#[derive(Clone)]
pub struct Paint {
    dark: u32,
    light: u32,
    path: String,
    line: bool,
}

fn shape(stroke: &str, fill: &str) -> Shape {
    Shape { stroke: stroke.into(), fill: fill.into(), ..Default::default() }
}

const SPEAKER: &str = "M4 9.5 H7.2 L11.5 6 V18 L7.2 14.5 H4 Z";
const MIC: &str = "M12 3.5 A2.75 2.75 0 0 1 14.75 6.25 V11 A2.75 2.75 0 0 1 9.25 11 V6.25 A2.75 2.75 0 0 1 12 3.5 Z M6 11 A6 6 0 0 0 18 11 M12 17 V20.5 M9 20.5 H15";
const WIFI: &str = "M3 9.5 A12.7 12.7 0 0 1 21 9.5 M6.1 12.9 A8.3 8.3 0 0 1 17.9 12.9 M9.2 16.1 A4 4 0 0 1 14.8 16.1";
const WIFI_DOT: &str = "M13.4 19.2 A1.4 1.4 0 1 1 10.6 19.2 A1.4 1.4 0 1 1 13.4 19.2 Z";
const BELL: &str =
    "M6.2 10 A5.8 5.8 0 0 1 17.8 10 C17.8 14.2 19.8 15.6 19.8 17 H4.2 C4.2 15.6 6.2 14.2 6.2 10 Z M10 20 A2.2 2.2 0 0 0 14 20";

pub fn named(name: &str) -> Shape {
    match name {
        // Marca provisória: três rajadas de vento que se enrolam na ponta.
        "wind" => shape(
            "M2.5 8.6 H9.2 A2.7 2.7 0 1 0 6.99 4.35 M2.5 12.4 H18 A3.2 3.2 0 1 0 15.38 7.36 M5.5 16.2 H13.2 A2.7 2.7 0 1 1 10.99 20.45",
            "",
        ),
        "search" => shape("M17 10.75 A6.25 6.25 0 1 1 4.5 10.75 A6.25 6.25 0 1 1 17 10.75 Z M15.3 15.3 L20 20", ""),
        "wifi" => shape(WIFI, WIFI_DOT),
        "wired" => shape("M9 4 H15 V9 H9 Z M4 15.5 H10 V20.5 H4 Z M14 15.5 H20 V20.5 H14 Z M12 9 V12.25 M7 15.5 V12.25 H17 V15.5", ""),
        "offline" => shape("M20.5 12 A8.5 8.5 0 1 1 3.5 12 A8.5 8.5 0 1 1 20.5 12 Z M6 6 L18 18", ""),
        "volume" => shape(&format!("{SPEAKER} M14.8 9.2 A4 4 0 0 1 14.8 14.8 M17.4 6.6 A7.6 7.6 0 0 1 17.4 17.4"), SPEAKER),
        "volume-low" => shape(&format!("{SPEAKER} M14.8 9.2 A4 4 0 0 1 14.8 14.8"), SPEAKER),
        "volume-mute" => shape(&format!("{SPEAKER} M15.5 9.5 L20.5 14.5 M20.5 9.5 L15.5 14.5"), SPEAKER),
        "sun" => shape(
            "M15.75 12 A3.75 3.75 0 1 1 8.25 12 A3.75 3.75 0 1 1 15.75 12 Z M12 3 V5 M12 19 V21 M3 12 H5 M19 12 H21 M5.64 5.64 L7.05 7.05 M16.95 16.95 L18.36 18.36 M5.64 18.36 L7.05 16.95 M16.95 7.05 L18.36 5.64",
            "",
        ),
        "bluetooth" => shape("M7 7.5 L17 16.5 L12 21 V3 L17 7.5 L7 16.5", ""),
        "energy" => shape("M13 3 L5.5 13.5 H11.5 L11 21 L18.5 10.5 H12.5 Z", ""),
        "mic" => shape(MIC, ""),
        "mic-off" => shape(&format!("{MIC} M4 4 L20 20"), ""),
        "capture" => shape(
            "M4 8.5 V6 A2 2 0 0 1 6 4 H8.5 M15.5 4 H18 A2 2 0 0 1 20 6 V8.5 M20 15.5 V18 A2 2 0 0 1 18 20 H15.5 M8.5 20 H6 A2 2 0 0 1 4 18 V15.5",
            "M14.5 12 A2.5 2.5 0 1 1 9.5 12 A2.5 2.5 0 1 1 14.5 12 Z",
        ),
        "plane" => shape(
            "M10.4 5 A1.6 1.6 0 0 1 13.6 5 V9.4 L20.5 13.6 V15.6 L13.6 13.5 V17.8 L15.8 19.4 V21 L12 20 L8.2 21 V19.4 L10.4 17.8 V13.5 L3.5 15.6 V13.6 L10.4 9.4 Z",
            "",
        ),
        "down" => shape("M5.5 9.5 L12 16 L18.5 9.5", ""),
        "up" => shape("M5.5 15 L12 8.5 L18.5 15", ""),
        "bell" => shape(BELL, ""),
        "bell-off" => shape(&format!("{BELL} M4 4 L20 20"), ""),
        "window" => shape(
            "M5.5 4.5 H18.5 Q20.5 4.5 20.5 6.5 V17.5 Q20.5 19.5 18.5 19.5 H5.5 Q3.5 19.5 3.5 17.5 V6.5 Q3.5 4.5 5.5 4.5 Z M3.5 9 H20.5",
            "",
        ),
        "split" => shape("M5.5 4 H18.5 Q20 4 20 5.5 V18.5 Q20 20 18.5 20 H5.5 Q4 20 4 18.5 V5.5 Q4 4 5.5 4 Z M12 4 V20", ""),
        "expand" => shape(
            "M4.5 9 V6 Q4.5 4.5 6 4.5 H9 M15 4.5 H18 Q19.5 4.5 19.5 6 V9 M19.5 15 V18 Q19.5 19.5 18 19.5 H15 M9 19.5 H6 Q4.5 19.5 4.5 18 V15",
            "",
        ),
        "gap" => {
            shape("M9 4.5 V19.5 M15 4.5 V19.5 M2.5 12 H6.5 M17.5 12 H21.5 M4.5 9.5 L2.5 12 L4.5 14.5 M19.5 9.5 L21.5 12 L19.5 14.5", "")
        }
        "access" => shape("M12 3 a1.6 1.6 0 1 0 0.01 0 Z M4.5 8.5 Q12 11 19.5 8.5 M12 9.8 V14.5 M12 14.5 L8.5 21 M12 14.5 L15.5 21", ""),
        "text" => shape("M3 18.5 L8 5.5 L13 18.5 M4.8 14 H11.2 M15 18.5 L18 10.5 L21 18.5 M16 16 H20", ""),
        "font" => shape("M5 7 V5 H19 V7 M12 5 V19 M9.5 19 H14.5", ""),
        "music" => shape(
            "M9 17.5 V6 L19 4 V15.5 M9 17.5 a2.6 2.6 0 1 1 -5.2 0 a2.6 2.6 0 1 1 5.2 0 M19 15.5 a2.6 2.6 0 1 1 -5.2 0 a2.6 2.6 0 1 1 5.2 0",
            "",
        ),
        "hash" => shape("M5 9 H20 M4 15 H19 M10 4 L8 20 M16 4 L14 20", ""),
        "close" => shape("M6.5 6.5 L17.5 17.5 M17.5 6.5 L6.5 17.5", ""),
        "battery-low" => shape(
            "M4.5 7.5 H18 A1.5 1.5 0 0 1 19.5 9 V15 A1.5 1.5 0 0 1 18 16.5 H4.5 A1.5 1.5 0 0 1 3 15 V9 A1.5 1.5 0 0 1 4.5 7.5 Z M22 10.8 V13.2 M11.25 9.6 V12.2 M11.25 14.3 V14.4",
            "",
        ),
        "palette" => shape(
            "M12 3.5 A8.5 8.5 0 0 0 12 20.5 C13.2 20.5 13.9 19.7 13.9 18.7 C13.9 17.6 13 17.4 13 16.4 C13 15.4 13.8 14.8 14.8 14.8 H16.8 C19 14.8 20.5 13.3 20.5 11 C20.5 6.7 16.6 3.5 12 3.5 Z",
            "M8.8 12.6 A1.2 1.2 0 1 1 6.4 12.6 A1.2 1.2 0 1 1 8.8 12.6 Z M10.4 8.3 A1.2 1.2 0 1 1 8 8.3 A1.2 1.2 0 1 1 10.4 8.3 Z M14.9 7.1 A1.2 1.2 0 1 1 12.5 7.1 A1.2 1.2 0 1 1 14.9 7.1 Z M18.2 10.1 A1.2 1.2 0 1 1 15.8 10.1 A1.2 1.2 0 1 1 18.2 10.1 Z",
        ),
        "monitor" => shape(
            "M5 4.5 H19 A1.7 1.7 0 0 1 20.7 6.2 V14.3 A1.7 1.7 0 0 1 19 16 H5 A1.7 1.7 0 0 1 3.3 14.3 V6.2 A1.7 1.7 0 0 1 5 4.5 Z M12 16 V20 M8.5 20 H15.5",
            "",
        ),
        "play" => shape("M8.5 5.5 L18 12 L8.5 18.5 Z", "M8.5 5.5 L18 12 L8.5 18.5 Z"),
        "pause" => shape("M8.5 6 V18 M15.5 6 V18", "M7.6 6 H9.4 V18 H7.6 Z M14.6 6 H16.4 V18 H14.6 Z"),
        "skip" => shape("M6 6 L14.5 12 L6 18 Z M18 6 V18", "M6 6 L14.5 12 L6 18 Z"),
        "skip-back" => shape("M18 6 L9.5 12 L18 18 Z M6 6 V18", "M18 6 L9.5 12 L18 18 Z"),
        "usb" => shape("M7 10.5 H17 V18.5 A2 2 0 0 1 15 20.5 H9 A2 2 0 0 1 7 18.5 Z M9 10.5 V3.5 H15 V10.5 M11 6.8 V6.9 M13 6.8 V6.9", ""),
        "eject" => shape("M5.5 13.5 L12 5.5 L18.5 13.5 Z M5.5 18.5 H18.5", ""),
        "mail" => shape(
            "M5.5 5.5 H18.5 A1.5 1.5 0 0 1 20 7 V17 A1.5 1.5 0 0 1 18.5 18.5 H5.5 A1.5 1.5 0 0 1 4 17 V7 A1.5 1.5 0 0 1 5.5 5.5 Z M4.4 7.2 L12 13 L19.6 7.2",
            "",
        ),
        "image" => shape(
            "M5.5 5 H18.5 A1.5 1.5 0 0 1 20 6.5 V17.5 A1.5 1.5 0 0 1 18.5 19 H5.5 A1.5 1.5 0 0 1 4 17.5 V6.5 A1.5 1.5 0 0 1 5.5 5 Z M4.4 17.8 L9.6 12.2 L13 15.8 L15.6 13.2 L19.8 17.4 M15.6 8.6 a1.1 1.1 0 1 0 0.01 0 Z",
            "",
        ),
        "file" => shape(
            "M7.5 3.5 H13.5 L18.5 8.5 V19 A1.5 1.5 0 0 1 17 20.5 H7.5 A1.5 1.5 0 0 1 6 19 V5 A1.5 1.5 0 0 1 7.5 3.5 Z M13.5 3.5 V8.5 H18.5",
            "",
        ),
        "alert" => shape("M12 4 L20.8 19.5 H3.2 Z M12 9.8 V14 M12 16.7 V16.8", ""),
        "disk" => {
            shape("M6.5 5.5 H17.5 L20.5 13 V17.5 A1.5 1.5 0 0 1 19 19 H5 A1.5 1.5 0 0 1 3.5 17.5 V13 Z M3.5 13 H20.5 M16.8 16 V16.1", "")
        }
        "history" => shape("M4.5 12 A7.5 7.5 0 1 0 6.7 6.7 L4.5 8.9 M4.5 4.5 V8.9 H8.9 M12 7.8 V12 L15 13.8", ""),
        "trash" => shape("M4.5 7 H19.5 M9.5 7 V4.5 H14.5 V7 M6.3 7 L7.3 19.8 H16.7 L17.7 7 M10.2 10.8 V16 M13.8 10.8 V16", ""),
        "startup" => shape("M9 5.5 L18.5 12 L9 18.5 Z M5 5.5 V18.5", ""),
        "dock" => shape(
            "M5.5 4.5 H18.5 A1.5 1.5 0 0 1 20 6 V18 A1.5 1.5 0 0 1 18.5 19.5 H5.5 A1.5 1.5 0 0 1 4 18 V6 A1.5 1.5 0 0 1 5.5 4.5 Z M4 14.8 H20",
            "",
        ),
        "layers" => shape("M12 3.8 L20 8.2 L12 12.6 L4 8.2 Z M4.5 12.4 L12 16.5 L19.5 12.4 M4.5 16.2 L12 20.3 L19.5 16.2", ""),
        "hide" => shape(
            "M9.9 5.6 A9 9 0 0 1 12 5.4 C17 5.4 20 9.6 20.8 12 A11 11 0 0 1 18.6 15.2 M14.3 14.5 A3.2 3.2 0 0 1 9.6 9.8 M6.6 7.2 A12 12 0 0 0 3.2 12 C4 14.4 7 18.6 12 18.6 A9 9 0 0 0 16.6 17.3 M4.5 4.5 L19.5 19.5",
            "",
        ),
        "star" => shape("M12 3.8 L14.5 9.1 L20.3 9.8 L16 13.8 L17.1 19.6 L12 16.7 L6.9 19.6 L8 13.8 L3.7 9.8 L9.5 9.1 Z", ""),
        "thermometer" => shape(
            "M14.5 14.2 V6 A2.5 2.5 0 0 0 9.5 6 V14.2 A4 4 0 1 0 14.5 14.2 Z M12 9.5 V16.6",
            "M13.6 17.2 A1.6 1.6 0 1 1 10.4 17.2 A1.6 1.6 0 1 1 13.6 17.2 Z",
        ),
        "cloud" => shape("M7.2 18.5 H17 A3.7 3.7 0 0 0 17.6 11.15 A5.6 5.6 0 0 0 6.9 10.4 A4.1 4.1 0 0 0 7.2 18.5 Z", ""),
        "cloud-sun" => shape(
            "M9.4 19.5 H17.4 A3.2 3.2 0 0 0 17.9 13.15 A4.8 4.8 0 0 0 8.8 12.6 A3.5 3.5 0 0 0 9.4 19.5 Z M5.2 11.4 A4 4 0 1 1 11.6 6.9 M8.6 1.8 V3 M3.2 4 L4 4.8 M1.4 9.3 H2.6 M14 4 L13.2 4.8",
            "",
        ),
        "rain" => shape(
            "M7.2 14.8 H17 A3.5 3.5 0 0 0 17.6 7.85 A5.6 5.6 0 0 0 6.9 7.1 A3.9 3.9 0 0 0 7.2 14.8 Z M8.5 17.8 L7.5 20.6 M12.4 17.8 L11.4 20.6 M16.3 17.8 L15.3 20.6",
            "",
        ),
        "storm" => shape(
            "M7.2 14.8 H17 A3.5 3.5 0 0 0 17.6 7.85 A5.6 5.6 0 0 0 6.9 7.1 A3.9 3.9 0 0 0 7.2 14.8 Z M12.8 12.2 L10.4 16.6 H13.6 L11.2 21",
            "",
        ),
        "snow" => shape(
            "M7.2 14.8 H17 A3.5 3.5 0 0 0 17.6 7.85 A5.6 5.6 0 0 0 6.9 7.1 A3.9 3.9 0 0 0 7.2 14.8 Z",
            "M8.6 17.4 a1.1 1.1 0 1 0 0.01 0 Z M12.2 19.4 a1.1 1.1 0 1 0 0.01 0 Z M15.8 17.4 a1.1 1.1 0 1 0 0.01 0 Z",
        ),
        "fog" => shape("M7.4 13 A3.6 3.6 0 0 1 6.9 6.6 A5.4 5.4 0 0 1 17.3 7.4 A3.2 3.2 0 0 1 17.8 13 M4 16.4 H20 M7 19.8 H17", ""),
        "clock" => shape("M20.5 12 A8.5 8.5 0 1 1 3.5 12 A8.5 8.5 0 1 1 20.5 12 Z M12 7 V12 L15.3 14", ""),
        "grid" => shape("M5 5 H10 V10 H5 Z M14 5 H19 V10 H14 Z M5 14 H10 V19 H5 Z M14 14 H19 V19 H14 Z", ""),
        "sort" => shape("M7 5 V19 M4 16 L7 19 L10 16 M14 10 L16.5 4.5 L19 10 M14.8 8.3 H18.2 M14 14 H19 L14 19.5 H19", ""),
        "folder" => shape(
            "M3.5 7 A1.5 1.5 0 0 1 5 5.5 H9.2 L11.4 8 H19 A1.5 1.5 0 0 1 20.5 9.5 V17 A1.5 1.5 0 0 1 19 18.5 H5 A1.5 1.5 0 0 1 3.5 17 Z",
            "",
        ),
        "super" => shape(
            "M9 9 V6.7 A2.3 2.3 0 1 0 6.7 9 H17.3 A2.3 2.3 0 1 0 15 6.7 V17.3 A2.3 2.3 0 1 0 17.3 15 H6.7 A2.3 2.3 0 1 0 9 17.3 Z",
            "",
        ),
        "pin" => shape(
            "M12 21 C12 21 18.5 14.8 18.5 10 A6.5 6.5 0 0 0 5.5 10 C5.5 14.8 12 21 12 21 Z M14.3 10 A2.3 2.3 0 1 1 9.7 10 A2.3 2.3 0 1 1 14.3 10 Z",
            "",
        ),
        "info" => shape("M20.5 12 A8.5 8.5 0 1 1 3.5 12 A8.5 8.5 0 1 1 20.5 12 Z M12 11 V16.2 M12 7.8 V7.9", ""),
        "settings" => shape(
            "M4 7 H13 M17.6 7 H20 M4 17 H6.4 M11 17 H20 M17.6 7 A2.3 2.3 0 1 1 13 7 A2.3 2.3 0 1 1 17.6 7 Z M11 17 A2.3 2.3 0 1 1 6.4 17 A2.3 2.3 0 1 1 11 17 Z",
            "",
        ),
        "minus" => shape("M5.5 12 H18.5", ""),
        "square" => shape(
            "M7.5 6 H16.5 A1.5 1.5 0 0 1 18 7.5 V16.5 A1.5 1.5 0 0 1 16.5 18 H7.5 A1.5 1.5 0 0 1 6 16.5 V7.5 A1.5 1.5 0 0 1 7.5 6 Z",
            "",
        ),
        "plus" => shape("M12 5 V19 M5 12 H19", ""),
        "up-down" => shape("M7.5 9.5 L12 5 L16.5 9.5 M7.5 14.5 L12 19 L16.5 14.5", ""),
        "battery" => shape(
            "M4.5 7.5 H18 A1.5 1.5 0 0 1 19.5 9 V15 A1.5 1.5 0 0 1 18 16.5 H4.5 A1.5 1.5 0 0 1 3 15 V9 A1.5 1.5 0 0 1 4.5 7.5 Z M22 10.8 V13.2 M7 10.2 V13.8 M10.8 10.2 V13.8",
            "",
        ),
        "plug" => shape("M9 3.5 V8 M15 3.5 V8 M6.8 8 H17.2 V11.5 A4.2 4.2 0 0 1 13 15.7 H11 A4.2 4.2 0 0 1 6.8 11.5 Z M12 15.7 V20.5", ""),
        "laptop" => shape("M6.5 5.5 H17.5 A1.5 1.5 0 0 1 19 7 V15 H5 V7 A1.5 1.5 0 0 1 6.5 5.5 Z M3 18.5 H21 L19 15 H5 Z", ""),
        "leaf" => shape("M5 19 C5 19 6.5 13.5 12.5 11 M6.4 16 C4.3 11 7.5 5 19 4.5 C19.6 13.5 14.5 19.5 6.4 16 Z", ""),
        "gauge" => shape("M5.6 18 A8.7 8.7 0 1 1 18.4 18 M12 13 L15.6 8.8", ""),
        "scale" => shape("M4.5 10 V4.5 H10 M4.5 4.5 L10.5 10.5 M19.5 14 V19.5 H14 M19.5 19.5 L13.5 13.5", ""),
        "chip" => shape(
            "M7.5 6 H16.5 A1.5 1.5 0 0 1 18 7.5 V16.5 A1.5 1.5 0 0 1 16.5 18 H7.5 A1.5 1.5 0 0 1 6 16.5 V7.5 A1.5 1.5 0 0 1 7.5 6 Z M9.8 9.8 H14.2 V14.2 H9.8 Z M9.5 3 V6 M14.5 3 V6 M9.5 18 V21 M14.5 18 V21 M3 9.5 H6 M3 14.5 H6 M18 9.5 H21 M18 14.5 H21",
            "",
        ),
        "package" => shape("M12 3.3 L19.8 7.5 V16.5 L12 20.7 L4.2 16.5 V7.5 Z M4.4 7.6 L12 11.8 L19.6 7.6 M12 11.8 V20.5", ""),
        "app" => shape(
            "M6 4.5 H18 A1.5 1.5 0 0 1 19.5 6 V18 A1.5 1.5 0 0 1 18 19.5 H6 A1.5 1.5 0 0 1 4.5 18 V6 A1.5 1.5 0 0 1 6 4.5 Z M4.5 9 H19.5 M7.3 6.8 H7.4 M9.8 6.8 H9.9",
            "",
        ),
        "headset" => shape(
            "M4 15 V12 A8 8 0 0 1 20 12 V15 M4 14 H7 V20 H5.5 A1.5 1.5 0 0 1 4 18.5 Z M20 14 H17 V20 H18.5 A1.5 1.5 0 0 0 20 18.5 Z",
            "",
        ),
        "gamepad" => shape(
            "M8 7.5 H16 A5 5 0 0 1 20.9 11.6 L21.4 15 A2.6 2.6 0 0 1 17 17 L15.2 15 H8.8 L7 17 A2.6 2.6 0 0 1 2.6 15 L3.1 11.6 A5 5 0 0 1 8 7.5 Z M8.5 9.8 V12.6 M7.1 11.2 H9.9 M15.8 11.2 H15.9",
            "",
        ),
        "contrast" => shape("M12 3.8 A8.2 8.2 0 1 1 11.99 3.8 Z", "M12 3.8 A8.2 8.2 0 0 1 12 20.2 Z"),
        "glow" => shape(
            "M4.5 11.5 H19.5 A1.5 1.5 0 0 1 21 13 V18.5 A1.5 1.5 0 0 1 19.5 20 H4.5 A1.5 1.5 0 0 1 3 18.5 V13 A1.5 1.5 0 0 1 4.5 11.5 Z M8.5 16 H15.5 M12 3.8 V7.8 M6.2 5.2 L7.8 8.4 M17.8 5.2 L16.2 8.4",
            "",
        ),
        "keyboard" => shape(
            "M4.5 6.5 H19.5 A1.5 1.5 0 0 1 21 8 V16 A1.5 1.5 0 0 1 19.5 17.5 H4.5 A1.5 1.5 0 0 1 3 16 V8 A1.5 1.5 0 0 1 4.5 6.5 Z M6.8 10 H6.9 M10.2 10 H10.3 M13.7 10 H13.8 M17.1 10 H17.2 M8 14 H16",
            "",
        ),
        "mouse" => shape("M12 3.5 A5.5 5.5 0 0 1 17.5 9 V15 A5.5 5.5 0 0 1 6.5 15 V9 A5.5 5.5 0 0 1 12 3.5 Z M12 7.5 V10.5", ""),
        "phone" => shape(
            "M8.5 3.5 H15.5 A1.5 1.5 0 0 1 17 5 V19 A1.5 1.5 0 0 1 15.5 20.5 H8.5 A1.5 1.5 0 0 1 7 19 V5 A1.5 1.5 0 0 1 8.5 3.5 Z M11 17.5 H13",
            "",
        ),
        "wifi-1" => Shape { faint: WIFI.into(), ..shape("", WIFI_DOT) },
        "wifi-2" => Shape { faint: WIFI.into(), ..shape("M9.2 16.1 A4 4 0 0 1 14.8 16.1", WIFI_DOT) },
        "wifi-3" => Shape { faint: WIFI.into(), ..shape("M6.1 12.9 A8.3 8.3 0 0 1 17.9 12.9 M9.2 16.1 A4 4 0 0 1 14.8 16.1", WIFI_DOT) },
        "next" => shape("M9.5 5.5 L16 12 L9.5 18.5", ""),
        "back" => shape("M14.5 5.5 L8 12 L14.5 18.5", ""),
        "check" => shape("M5 12.5 L10 17.5 L19 7", ""),
        "lock" => shape("M6 11 H18 V20 H6 Z M8.5 11 V8 A3.5 3.5 0 0 1 15.5 8 V11", ""),
        "restart" => shape("M19.5 12 A7.5 7.5 0 1 1 17.3 6.7 L19.5 8.9 M19.5 4.5 V8.9 H15.1", ""),
        "power" => shape("M12 3.5 V11.5 M7.05 6.8 A7.6 7.6 0 1 0 16.95 6.8", ""),
        "moon" => shape("M20 14.2 A8.3 8.3 0 1 1 9.8 4 A6.6 6.6 0 0 0 20 14.2 Z", ""),
        "exit" => shape("M10 4 H6 A2 2 0 0 0 4 6 V18 A2 2 0 0 0 6 20 H10 M9.5 12 H20 M15.8 7.8 L20 12 L15.8 16.2", ""),
        "globe" => shape(
            "M20.5 12 A8.5 8.5 0 1 1 3.5 12 A8.5 8.5 0 1 1 20.5 12 Z M3.5 12 H20.5 M12 3.5 C15 6.5 15 17.5 12 20.5 C9 17.5 9 6.5 12 3.5",
            "",
        ),
        "download" => {
            shape("M12 4 V15 M7.5 10.5 L12 15 L16.5 10.5 M4.5 16.5 V18 A1.5 1.5 0 0 0 6 19.5 H18 A1.5 1.5 0 0 0 19.5 18 V16.5", "")
        }
        "users" => shape("M15.5 8 A3.5 3.5 0 1 1 8.5 8 A3.5 3.5 0 1 1 15.5 8 Z M5 20 A7 6.5 0 0 1 19 20", ""),
        "film" => shape(
            "M5.5 5 H18.5 A1.5 1.5 0 0 1 20 6.5 V17.5 A1.5 1.5 0 0 1 18.5 19 H5.5 A1.5 1.5 0 0 1 4 17.5 V6.5 A1.5 1.5 0 0 1 5.5 5 Z M8 5 V19 M16 5 V19 M4 9.7 H8 M4 14.3 H8 M16 9.7 H20 M16 14.3 H20",
            "",
        ),
        "books" => shape("M5 5 V19 M9.5 5 V19 M14 5.5 L18.5 18.7", ""),
        "swords" => shape(
            "M4.5 4.5 H8 L18 14.5 M4.5 4.5 V8 L14.5 18 M13 19.5 L19.5 13 M16 16 L20 20 M19.5 4.5 H16 L12.6 7.9 M19.5 4.5 V8 L16.1 11.4 M9.4 14.6 L6 18 M4.5 13 L11 19.5 M8 16 L4 20",
            "",
        ),
        "chat" => shape("M12 4 A8 7.5 0 1 1 8 18.2 L4 19.8 L5.3 16 A7.5 7.5 0 0 1 12 4 Z", ""),
        "tools" => shape(
            "M14.5 6.5 A4 4 0 0 1 19.6 5.2 L17 7.8 L17.4 9.2 L18.8 9.6 L20.6 7.4 A4.2 4.2 0 0 1 14.9 11.9 L8.2 18.8 A2 2 0 0 1 5.2 15.8 L12 9.1 A4.2 4.2 0 0 1 14.5 6.5 Z",
            "",
        ),
        _ => Shape::default(),
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Icon {
        pub stroke: RefCell<Option<gsk::Path>>,
        pub fill: RefCell<Option<gsk::Path>>,
        pub faint: RefCell<Option<gsk::Path>>,
        pub paint: RefCell<Vec<(super::Paint, gsk::Path)>>,
        pub size: Cell<i32>,
        pub width: Cell<f32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Icon {
        const NAME: &'static str = "BoasVindasIcone";
        type Type = super::Icon;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Icon {}

    impl WidgetImpl for Icon {
        fn measure(&self, _o: gtk::Orientation, _for: i32) -> (i32, i32, i32, i32) {
            (self.size.get(), self.size.get(), -1, -1)
        }

        fn snapshot(&self, s: &gtk::Snapshot) {
            let obj = self.obj();
            let size = self.size.get() as f32;
            let k = size / 24.0;
            let (dx, dy) = ((obj.width() as f32 - size) / 2.0, (obj.height() as f32 - size) / 2.0);
            let color = obj.color();
            s.save();
            s.translate(&graphene::Point::new(dx.round(), dy.round()));
            s.scale(k, k);
            if let Some(p) = &*self.fill.borrow() {
                s.append_fill(p, gsk::FillRule::Winding, &color);
            }
            let st = gsk::Stroke::new(self.width.get());
            st.set_line_cap(gsk::LineCap::Round);
            st.set_line_join(gsk::LineJoin::Round);
            // A cor do texto diz se o fundo é claro.
            let light = color.red() + color.green() + color.blue() < 1.5;
            for (c, path) in &*self.paint.borrow() {
                let rgb = if light { c.light } else { c.dark };
                let part = |shift: u32| (rgb >> shift & 0xff) as f32 / 255.0;
                let ink = gtk::gdk::RGBA::new(part(16), part(8), part(0), color.alpha());
                if c.line {
                    s.append_stroke(path, &st, &ink);
                } else {
                    s.append_fill(path, gsk::FillRule::Winding, &ink);
                }
            }
            if let Some(p) = &*self.faint.borrow() {
                s.append_stroke(p, &st, &color.with_alpha(color.alpha() * 0.28));
            }
            if let Some(p) = &*self.stroke.borrow() {
                s.append_stroke(p, &st, &color);
            }
            s.restore();
        }
    }
}

glib::wrapper! {
    pub struct Icon(ObjectSubclass<imp::Icon>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Icon {
    pub fn new(name: &str, size: i32) -> Self {
        let o: Self = glib::Object::builder()
            .property("can-target", false)
            .property("valign", gtk::Align::Center)
            .property("halign", gtk::Align::Center)
            .build();
        o.imp().size.set(size);
        o.imp().width.set(1.8);
        o.set(name);
        o
    }

    pub fn resize(&self, size: i32) {
        self.imp().size.set(size);
        self.queue_resize();
    }

    pub fn set(&self, name: &str) {
        self.set_shape(&named(name));
    }

    pub fn set_shape(&self, shape: &Shape) {
        let parse = |d: &str| (!d.is_empty()).then(|| gsk::Path::parse(d).ok()).flatten();
        *self.imp().stroke.borrow_mut() = parse(&shape.stroke);
        *self.imp().fill.borrow_mut() = parse(&shape.fill);
        *self.imp().faint.borrow_mut() = parse(&shape.faint);
        *self.imp().paint.borrow_mut() = shape.paint.iter().filter_map(|p| Some((p.clone(), parse(&p.path)?))).collect();
        self.queue_draw();
    }
}
