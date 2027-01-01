import QtQuick
import QtQuick.Controls.Basic
import "."

// Escolhe apenas quanto ocupar dentro do espaço que já está livre.
Column {
    id: c
    property bool en: false
    property real total: 0
    property real valor: 0
    readonly property real mib: 1048576
    property real minimo: Math.ceil(25e9 / mib) * mib
    property string rotulo: en ? "Room for Wind OS: " : "Espaço do Wind OS: "
    property string sobra: en ? "Remains unallocated: " : "Continua livre: "
    signal mudou(real n)
    function gb(n) { var d = Math.round(n / 1e8); return (d / 10).toLocaleString(Qt.locale(en ? "en_US" : "pt_BR"), "f", d % 10 ? 1 : 0) + " GB" }
    function escolher(n) { mudou(Math.min(total, Math.max(minimo, Math.round(n / mib) * mib))) }
    spacing: 6
    Texto {
        width: parent.width
        text: c.rotulo + c.gb(c.valor)
        forte: true
    }
    Slider {
        id: barra
        width: parent.width
        height: 32
        from: Math.min(c.minimo, c.total)
        to: Math.max(from, c.total)
        value: c.valor
        stepSize: c.mib
        enabled: to > from
        Accessible.name: c.rotulo.replace(/: $/, "")
        onMoved: c.escolher(value)
        background: Rectangle {
            x: barra.leftPadding
            y: barra.topPadding + (barra.availableHeight - height) / 2
            width: barra.availableWidth
            height: 8
            radius: 4
            color: Cores.contorno
            Rectangle { width: parent.width * barra.visualPosition; height: parent.height; radius: 4; color: Cores.claro }
        }
        handle: Rectangle {
            x: barra.leftPadding + barra.visualPosition * (barra.availableWidth - width)
            y: barra.topPadding + (barra.availableHeight - height) / 2
            width: 20; height: 20; radius: 10
            color: Cores.claro
            border.width: barra.visualFocus ? 3 : 0
            border.color: Cores.apagado
        }
        Keys.onLeftPressed: c.escolher(c.valor - 1e9)
        Keys.onRightPressed: c.escolher(c.valor + 1e9)
    }
    Row {
        spacing: 8
        Botao { fundo: Cores.botao; implicitHeight: 34; leftPadding: 12; rightPadding: 12; text: "− 1 GB"; enabled: c.valor > c.minimo; onClicked: c.escolher(c.valor - 1e9) }
        Botao { fundo: Cores.botao; implicitHeight: 34; leftPadding: 12; rightPadding: 12; text: "+ 1 GB"; enabled: c.valor < c.total; onClicked: c.escolher(c.valor + 1e9) }
        Botao { fundo: Cores.botao; implicitHeight: 34; leftPadding: 12; rightPadding: 12; text: c.en ? "All" : "Tudo"; enabled: c.valor < c.total; onClicked: c.escolher(c.total) }
    }
    Texto {
        width: parent.width
        font.pixelSize: 13
        color: Cores.apagado
        text: c.sobra + c.gb(Math.max(0, c.total - c.valor))
    }
}
