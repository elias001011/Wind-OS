import QtQuick
import "."

Rectangle {
    property bool escolhido: false
    color: Cores.cartao
    radius: 18
    border.width: escolhido ? 2 : 0
    border.color: Cores.claro
}
