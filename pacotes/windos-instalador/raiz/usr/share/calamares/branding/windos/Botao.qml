import QtQuick
import QtQuick.Controls.Basic
import "."

Button {
    id: b
    property bool principal: false
    property color fundo: Cores.alto
    readonly property bool teclado: activeFocus && focusReason !== Qt.MouseFocusReason
    // O Qt só aperta o botão com a barra de espaço.
    Keys.onReturnPressed: click()
    Keys.onEnterPressed: click()
    implicitHeight: 42
    leftPadding: 24
    rightPadding: 24
    background: Rectangle {
        radius: height / 2
        color: b.principal ? Cores.claro : b.fundo
        opacity: !b.enabled ? 0.35 : b.down ? 0.75 : b.hovered ? 0.9 : 1
        border.width: b.teclado && !b.principal ? 2 : 0
        border.color: Cores.claro
        // No botão claro, o contorno fica por dentro e escuro: na borda ele se confundia com o botão.
        Rectangle { visible: b.teclado && b.principal; anchors { fill: parent; margins: 4 } radius: height / 2; color: "transparent"; border.width: 2; border.color: Cores.noClaro }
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
