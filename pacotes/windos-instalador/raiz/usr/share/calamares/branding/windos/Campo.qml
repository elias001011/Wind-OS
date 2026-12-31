import QtQuick
import QtQuick.Controls.Basic
import "."

TextField {
    id: c
    property bool senha: false
    property bool mostrar: false
    height: 44
    leftPadding: 20
    rightPadding: senha ? 50 : 20
    font.family: Cores.letra
    font.pixelSize: 14
    color: Cores.texto
    placeholderTextColor: Cores.contorno
    selectionColor: Cores.claro
    selectedTextColor: Cores.noClaro
    echoMode: senha && !mostrar ? TextInput.Password : TextInput.Normal
    inputMethodHints: senha ? Qt.ImhSensitiveData | Qt.ImhNoPredictiveText : Qt.ImhNone
    background: Rectangle { radius: 14; color: Cores.alto; border.width: c.activeFocus ? 2 : 0; border.color: Cores.claro }
    Rectangle {
        id: alternar
        visible: c.senha
        width: 30; height: 30; radius: 8
        color: "transparent"
        border.width: activeFocus ? 2 : 0
        border.color: Cores.claro
        activeFocusOnTab: c.senha
        Accessible.role: Accessible.Button
        Accessible.name: c.mostrar ? (Qt.locale().name.indexOf("pt") === 0 ? "Ocultar senha" : "Hide password") : (Qt.locale().name.indexOf("pt") === 0 ? "Mostrar senha" : "Show password")
        Accessible.onPressAction: c.mostrar = !c.mostrar
        Keys.onSpacePressed: c.mostrar = !c.mostrar
        Keys.onReturnPressed: c.mostrar = !c.mostrar
        Keys.onEnterPressed: c.mostrar = !c.mostrar
        anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
        Icone { anchors.centerIn: parent; nome: c.mostrar ? "eye-off" : "eye"; cor: Cores.apagado }
        MouseArea { anchors.fill: parent; anchors.margins: -8; cursorShape: Qt.PointingHandCursor; onClicked: c.mostrar = !c.mostrar }
    }
}
