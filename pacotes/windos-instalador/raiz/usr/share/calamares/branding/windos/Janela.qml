import QtQuick
import QtQuick.Window
import "."

// Uma janela nossa com barra de título, sombra e os quatro cantos redondos, com as medidas das Configurações da Wind.
// A do instalador, que é do Calamares, ganha a mesma moldura pelo pacote windos-janela.
Window {
    id: w
    property int largura
    property int altura
    property bool fixa: false
    default property alias conteudo: miolo.data
    readonly property bool solta: visibility !== Window.FullScreen && visibility !== Window.Maximized
    readonly property int barra: visibility === Window.FullScreen ? 0 : 38
    width: largura + 40
    height: altura + 78
    minimumWidth: fixa ? largura + 40 : 0
    minimumHeight: fixa ? altura + 78 : 0
    maximumWidth: fixa ? largura + 40 : 16777215
    maximumHeight: fixa ? altura + 78 : 16777215
    flags: Qt.Window | Qt.FramelessWindowHint
    color: "transparent"

    component Controle: Rectangle {
        property alias icone: desenho.nome
        signal clicado
        width: 28
        height: 28
        radius: 14
        color: area.containsMouse ? "#26262a" : "transparent"
        Icone { id: desenho; anchors.centerIn: parent; width: nome === "square" ? 12 : 16 }
        MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; onClicked: parent.clicado() }
    }
    function aumentar() { if (!fixa) visibility = visibility === Window.Maximized ? Window.Windowed : Window.Maximized }

    Repeater {
        model: w.solta ? 16 : 0
        Rectangle {
            required property int index
            readonly property int longe: 16 - index
            anchors { fill: fundo; margins: -longe; topMargin: 4 - longe; bottomMargin: -4 - longe }
            radius: 24 + longe
            color: Qt.rgba(0, 0, 0, Math.floor(1 + 2.6 * Math.pow(1 - longe / 16, 2)) / 255)
        }
    }
    Rectangle {
        id: fundo
        anchors { fill: parent; leftMargin: w.solta ? 20 : 0; rightMargin: w.solta ? 20 : 0; topMargin: w.solta ? 14 : 0; bottomMargin: w.solta ? 26 : 0 }
        radius: w.solta ? 24 : 0
        color: Cores.fundo
        border.width: w.solta ? 1 : 0
        border.color: Qt.rgba(1, 1, 1, 0.14)
        Item {
            visible: w.barra > 0
            width: parent.width
            height: w.barra
            MouseArea { anchors.fill: parent; onPressed: w.startSystemMove(); onDoubleClicked: w.aumentar() }
            Texto { anchors.centerIn: parent; text: w.title }
            Row {
                anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                spacing: 4
                Controle { icone: "minus"; onClicado: w.showMinimized() }
                Controle { visible: !w.fixa; icone: "square"; onClicado: w.aumentar() }
                Controle { icone: "x"; onClicado: w.close() }
            }
        }
        Item { id: miolo; anchors { fill: parent; topMargin: w.barra } }
    }
}
