import QtQuick
import "."

// Uma partição dividida em duas: o que fica com quem já está nela e o que vai para o Wind OS.
Rectangle {
    id: b
    property string dono
    property string outro: "Wind OS"
    property color cor: "#3f7be0"
    property real espaco: 1
    property real menor
    property real maior
    property real novo
    readonly property real corte: width * novo / espaco
    signal mudou(real quanto)
    function gb(n) { return Math.round(n / 1e9) + " GB" }
    function por(x) { mudou(Math.max(menor, Math.min(maior, x / width * espaco))) }
    height: 42
    radius: 12
    color: "#f1f1f4"
    activeFocusOnTab: true
    Keys.onLeftPressed: por(corte - width * 1e9 / espaco)
    Keys.onRightPressed: por(corte + width * 1e9 / espaco)
    border.width: activeFocus ? 2 : 0
    border.color: Cores.apagado
    Rectangle { width: b.corte; height: parent.height; radius: 12; topRightRadius: 0; bottomRightRadius: 0; color: b.cor
        Texto { x: 16; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter; text: b.dono + ", " + b.gb(b.novo); forte: true; font.pixelSize: 13; color: "#ffffff" } }
    Texto { x: b.corte + 18; width: b.width - x - 8; anchors.verticalCenter: parent.verticalCenter; text: b.outro + ", " + b.gb(b.espaco - b.novo); forte: true; font.pixelSize: 13; color: Cores.noClaro }
    Rectangle { x: b.corte - 3; y: -6; width: 6; height: 54; radius: 3; color: "#8f909a" }
    MouseArea { anchors.fill: parent; anchors.margins: -6; cursorShape: Qt.SplitHCursor; preventStealing: true; onPressed: function (m) { b.por(m.x - 6) } onPositionChanged: function (m) { b.por(m.x - 6) } }
}
