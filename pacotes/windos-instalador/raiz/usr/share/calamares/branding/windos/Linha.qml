import QtQuick
import "."

// Uma linha de cartão que se clica ou se escolhe com o teclado.
Item {
    id: l
    property string icone
    property string titulo
    property string detalhe
    property bool um: false
    property bool marcavel: true
    property bool marcado: false
    signal clicado
    height: detalhe ? 62 : 54
    width: parent ? parent.width : 0
    activeFocusOnTab: enabled
    Accessible.role: !marcavel ? Accessible.Button : um ? Accessible.RadioButton : Accessible.CheckBox
    Accessible.name: titulo
    Accessible.description: detalhe
    Accessible.checkable: marcavel
    Accessible.checked: marcavel && marcado
    Accessible.onPressAction: if (enabled) clicado()
    Keys.onSpacePressed: if (enabled) clicado()
    Keys.onReturnPressed: if (enabled) clicado()
    Keys.onEnterPressed: if (enabled) clicado()
    // As setas andam pela lista, como o Tab.
    Keys.onDownPressed: nextItemInFocusChain(true).forceActiveFocus(Qt.TabFocusReason)
    Keys.onUpPressed: nextItemInFocusChain(false).forceActiveFocus(Qt.BacktabFocusReason)
    Rectangle { anchors.fill: parent; anchors.margins: 4; radius: 14; color: Cores.alto; opacity: area.containsMouse ? 0.6 : 0 }
    Foco { id: foco }
    Icone { id: ic; nome: l.icone; visible: l.icone; x: 20; anchors.verticalCenter: parent.verticalCenter; width: 20; cor: Cores.apagado }
    Column {
        x: l.icone ? 56 : 20
        width: parent.width - x - 60
        anchors.verticalCenter: parent.verticalCenter
        spacing: 3
        Texto { text: l.titulo; width: parent.width }
        Texto { text: l.detalhe; visible: text; width: parent.width; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Light }
    }
    Marca { visible: l.marcavel; um: l.um; marcado: l.marcado; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } }
    MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { foco.clicou(); l.clicado() } }
}
