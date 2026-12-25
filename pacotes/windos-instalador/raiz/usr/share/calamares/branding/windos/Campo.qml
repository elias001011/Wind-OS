import QtQuick
import QtQuick.Controls.Basic
import "."

TextField {
    id: c
    property bool senha: false
    property bool mostrar: false
    height: 44
    leftPadding: 16
    rightPadding: senha ? 46 : 16
    font.family: Cores.letra
    font.pixelSize: 14
    color: Cores.texto
    placeholderTextColor: Cores.contorno
    selectionColor: Cores.claro
    selectedTextColor: Cores.noClaro
    echoMode: senha && !mostrar ? TextInput.Password : TextInput.Normal
    inputMethodHints: senha ? Qt.ImhSensitiveData | Qt.ImhNoPredictiveText : Qt.ImhNone
    background: Rectangle { radius: 14; color: Cores.alto; border.width: c.activeFocus ? 2 : 0; border.color: Cores.claro }
    Icone {
        visible: c.senha
        nome: c.mostrar ? "eye-off" : "eye"
        cor: Cores.apagado
        anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
        MouseArea { anchors.fill: parent; anchors.margins: -8; cursorShape: Qt.PointingHandCursor; onClicked: c.mostrar = !c.mostrar }
    }
}
