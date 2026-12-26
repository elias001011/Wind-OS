import QtQuick
import io.calamares.core 1.0
import "."

// O que toda tela tem: fundo, título, explicação e o idioma escolhido na primeira.
Rectangle {
    id: p
    property string titulo
    property string detalhe
    property bool en: false
    default property alias conteudo: corpo.data
    readonly property alias corpo: corpo
    signal aberta
    color: Cores.fundo
    function t(pt, ingles) { return en ? ingles : pt }
    function onActivate() { en = Global.value("windos_idioma") === "en"; aberta() }
    function onLeave() {}
    Component.onCompleted: en = Global.value("windos_idioma") === "en"
    Texto { id: tit; text: p.titulo; x: 56; y: 26; font.pixelSize: 21; forte: true }
    Texto { id: det; text: p.detalhe; x: 56; anchors.top: tit.bottom; anchors.topMargin: 8; width: parent.width - 112; wrapMode: Text.WordWrap; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Normal; lineHeight: 1.3 }
    Item { id: corpo; anchors { left: parent.left; right: parent.right; top: det.text ? det.bottom : tit.bottom; bottom: parent.bottom; leftMargin: 56; rightMargin: 56; topMargin: 20 } }
}
