import QtQuick
import "."

// O disco inteiro, na ordem e na proporção. As partições pequenas têm uma largura mínima, e as outras repartem o que sobra.
Row {
    id: m
    property var todos: []
    property var nome: function (x) { return "" }
    property var cor: function (x) { return "#3a3a40" }
    // O começo do pedaço em destaque; -1 é nenhum.
    property real escolhido: -1
    signal pegar(var peca)
    readonly property real inteiro: todos.reduce(function (a, x) { return a + x.tamanho }, 0) || 1
    readonly property real total: todos.reduce(function (a, x) { return mini(x) ? a : a + x.tamanho }, 0) || 1
    readonly property real minimas: todos.filter(mini).length
    function mini(x) { return x.tamanho / inteiro < 0.02 }
    height: 30
    spacing: 3
    Repeater {
        model: m.todos
        Rectangle {
            required property var modelData
            readonly property bool meu: m.escolhido === modelData.inicio || !!modelData.nova
            readonly property bool livre: modelData.tipo === "vazio"
            width: m.mini(modelData) ? 8 : Math.max(8, (m.width - m.spacing * (m.todos.length - 1) - 8 * m.minimas) * modelData.tamanho / m.total)
            height: parent.height
            radius: Math.min(8, width / 2)
            color: meu ? "#f1f1f4" : livre ? "transparent" : m.cor(modelData)
            border.width: livre && !meu ? 1 : 0
            border.color: Cores.contorno
            Texto { x: 10; width: parent.width - 16; visible: parent.width > 60; anchors.verticalCenter: parent.verticalCenter; font.pixelSize: 12; text: m.nome(parent.modelData); color: parent.meu ? Cores.noClaro : parent.livre ? Cores.apagado : "#ffffff" }
            MouseArea { anchors.fill: parent; enabled: parent.modelData.pode; cursorShape: Qt.PointingHandCursor; onClicked: m.pegar(parent.modelData) }
        }
    }
}
