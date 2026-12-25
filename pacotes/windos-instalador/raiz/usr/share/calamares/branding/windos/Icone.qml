import QtQuick
import "icones.js" as Icones
import "."

Image {
    property string nome
    property color cor: Cores.texto
    property real grossura: 2
    width: 18
    height: width
    sourceSize: Qt.size(width * 2, height * 2)
    smooth: true
    source: nome ? Icones.svg(nome, cor.toString(), grossura) : ""
}
