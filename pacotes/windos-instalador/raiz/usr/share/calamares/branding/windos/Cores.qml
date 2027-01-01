pragma Singleton
import QtQuick

// As cores da Wind no tema padrão.
QtObject {
    readonly property color fundo: "#000000"
    readonly property color cartao: "#0f0f11"
    readonly property color alto: "#1b1b1e"
    readonly property color botao: "#2c2c31"  // em cima do "alto"
    readonly property color texto: "#f1f1f4"
    readonly property color apagado: "#a3a4ad"
    readonly property color claro: "#ffffff"
    readonly property color noClaro: "#111111"
    readonly property color contorno: "#55565e"
    readonly property color aviso: "#ffb224"
    readonly property string letra: "Inter"
    function doSelo(tipo) { return tipo === "debian" ? "#e58a9a" : tipo === "flathub" ? "#8ab4f8" : "#e8b26a" }
}
