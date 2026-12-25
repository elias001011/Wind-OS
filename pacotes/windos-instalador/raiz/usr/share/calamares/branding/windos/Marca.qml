import QtQuick
import "."

// Quadradinho de marcar, ou bolinha quando só um vale.
Rectangle {
    property bool marcado: false
    property bool um: false
    width: um ? 20 : 22
    height: width
    radius: um ? width / 2 : 7
    color: marcado ? Cores.claro : "transparent"
    border.width: marcado ? 0 : 2
    border.color: Cores.contorno
    Icone { visible: parent.marcado; anchors.centerIn: parent; width: 13; nome: "check"; cor: Cores.noClaro; grossura: 3 }
}
