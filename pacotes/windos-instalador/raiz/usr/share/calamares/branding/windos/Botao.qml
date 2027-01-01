import QtQuick
import QtQuick.Controls.Basic
import "."

Button {
    id: b
    property bool principal: false
    property color fundo: Cores.alto
    implicitHeight: 42
    leftPadding: 24
    rightPadding: 24
    background: Rectangle {
        radius: height / 2
        color: b.principal ? Cores.claro : b.fundo
        opacity: !b.enabled ? 0.35 : b.down ? 0.75 : b.hovered ? 0.9 : 1
        border.width: b.visualFocus ? 2 : 0
        border.color: b.principal ? Cores.apagado : Cores.claro
    }
    contentItem: Texto {
        text: b.text
        forte: b.principal
        color: b.principal ? Cores.noClaro : Cores.texto
        opacity: b.enabled ? 1 : 0.5
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
}
