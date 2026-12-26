import QtQuick
import QtQuick.Controls.Basic
import "."

// Escolher um item de uma lista comprida.
ComboBox {
    id: caixa
    property string antes
    property string icone
    property var nome: function (x) { return x }
    height: 44
    displayText: currentIndex < 0 ? "" : antes + nome(currentText)
    font.family: Cores.letra
    font.pixelSize: 14
    background: Rectangle { radius: 14; color: Cores.alto; border.width: caixa.activeFocus ? 2 : 0; border.color: Cores.claro }
    contentItem: Item {
        Icone { nome: caixa.icone; visible: caixa.icone; x: 20; width: 20; cor: Cores.apagado; anchors.verticalCenter: parent.verticalCenter }
        Texto { x: caixa.icone ? 56 : 20; width: parent.width - x - 44; text: caixa.displayText; anchors.verticalCenter: parent.verticalCenter }
    }
    indicator: Icone { nome: "chevrons-up-down"; cor: Cores.apagado; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } }
    popup: Popup {
        y: caixa.count > 6 ? -height - 6 : caixa.height + 6
        width: caixa.width
        height: Math.min(300, caixa.count * 36 + 12)
        padding: 6
        background: Rectangle { radius: 14; color: Cores.alto; border.color: Cores.contorno }
        contentItem: ListView { clip: true; model: caixa.popup.visible ? caixa.delegateModel : null; currentIndex: caixa.highlightedIndex; ScrollBar.vertical: ScrollBar {} }
    }
    delegate: ItemDelegate {
        id: d
        required property string modelData
        required property int index
        width: ListView.view ? ListView.view.width : 0
        height: 36
        highlighted: caixa.highlightedIndex === index
        background: Rectangle { radius: 10; color: d.highlighted ? "#2c2c31" : "transparent" }
        contentItem: Texto { text: caixa.nome(d.modelData); verticalAlignment: Text.AlignVCenter; font.pixelSize: 13 }
    }
}
