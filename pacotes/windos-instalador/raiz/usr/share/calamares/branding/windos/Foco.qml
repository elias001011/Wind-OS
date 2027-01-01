import QtQuick
import "."

// O contorno de quem está com o teclado. Um clique também leva o teclado, mas sem o contorno.
Rectangle {
    id: f
    property bool clique: false
    function clicou() { clique = true; parent.forceActiveFocus(Qt.MouseFocusReason) }
    anchors { fill: parent; margins: 4 }
    radius: 14
    color: "transparent"
    border.width: parent.activeFocus && !clique ? 2 : 0
    border.color: Cores.apagado
    Connections { target: f.parent; function onActiveFocusChanged() { if (!f.parent.activeFocus) f.clique = false } }
}
