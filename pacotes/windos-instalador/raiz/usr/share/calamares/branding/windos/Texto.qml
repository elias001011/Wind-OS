import QtQuick
import "."

Text {
    property bool forte: false
    color: Cores.texto
    font.family: Cores.letra
    font.pixelSize: 14
    font.weight: forte ? Font.DemiBold : Font.Medium
    elide: Text.ElideRight
}
