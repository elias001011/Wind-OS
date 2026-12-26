import QtQuick
import "."

// Um caminho da tela do disco: cartão com ícone, título, explicação e, se houver, algo a mais embaixo.
Cartao {
    id: o
    property string icone
    property string titulo
    property string texto
    property bool pode: true
    default property alias mais: extra.data
    signal escolher
    width: parent ? parent.width : 0
    height: 72 + (extra.visible && extra.height > 0 ? extra.height + 18 : 0)
    opacity: pode ? 1 : 0.6
    activeFocusOnTab: pode
    Keys.onSpacePressed: escolher()
    border.width: escolhido || activeFocus ? 2 : 0
    border.color: escolhido ? Cores.claro : Cores.apagado
    MouseArea { anchors.fill: parent; enabled: o.pode; cursorShape: Qt.PointingHandCursor; onClicked: o.escolher() }
    Icone { x: 20; y: 26; width: 20; nome: o.icone; cor: Cores.apagado }
    Column {
        x: 56
        y: 16
        width: parent.width - 116
        spacing: 4
        Texto { text: o.titulo; width: parent.width }
        Texto { text: o.texto; width: parent.width; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Normal }
    }
    Marca { visible: o.pode; um: true; marcado: o.escolhido; anchors { right: parent.right; rightMargin: 20 } y: 22 }
    Item { id: extra; visible: o.escolhido; x: 22; y: 72; width: parent.width - 44; height: childrenRect.height }
}
