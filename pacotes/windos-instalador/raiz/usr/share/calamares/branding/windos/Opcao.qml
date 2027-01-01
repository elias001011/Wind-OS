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
    readonly property real cabeca: 72 + expl.height - uma.height
    // O childrenRect conta também o que está escondido.
    readonly property bool temMais: extra.children.length > 0 && extra.children[0].visible
    height: cabeca + (temMais ? extra.height + 18 : 0)
    opacity: pode ? 1 : 0.6
    activeFocusOnTab: pode
    Accessible.role: Accessible.RadioButton
    Accessible.name: titulo
    Accessible.description: texto
    Accessible.checkable: true
    Accessible.checked: escolhido
    Accessible.onPressAction: if (pode) escolher()
    Keys.onSpacePressed: if (pode) escolher()
    Keys.onReturnPressed: if (pode) escolher()
    Keys.onEnterPressed: if (pode) escolher()
    // As setas andam pela lista, como o Tab.
    Keys.onDownPressed: nextItemInFocusChain(true).forceActiveFocus(Qt.TabFocusReason)
    Keys.onUpPressed: nextItemInFocusChain(false).forceActiveFocus(Qt.BacktabFocusReason)
    MouseArea { anchors.fill: parent; enabled: o.pode; cursorShape: Qt.PointingHandCursor; onClicked: { foco.clicou(); o.escolher() } }
    Foco { id: foco }
    Icone { x: 20; y: 26; width: 20; nome: o.icone; cor: Cores.apagado }
    Column {
        x: 56
        y: 16
        width: parent.width - 116
        spacing: 4
        Texto { text: o.titulo; width: parent.width }
        Texto { id: expl; text: o.texto; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Light }
    }
    Marca { visible: o.pode; um: true; marcado: o.escolhido; anchors { right: parent.right; rightMargin: 20 } y: 22 }
    Texto { id: uma; visible: false; text: "A"; font: expl.font }
    Item { id: extra; visible: o.escolhido; x: 20; y: o.cabeca; width: parent.width - 40; height: childrenRect.height }
}
