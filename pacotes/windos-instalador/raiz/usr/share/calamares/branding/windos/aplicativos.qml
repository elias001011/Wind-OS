import io.calamares.core 1.0
import QtQuick
import QtQuick.Controls.Basic
import "."
import "ajudante.js" as Ajudante

Pagina {
    id: p
    titulo: t("Aplicativos da Wind", "Wind apps")
    detalhe: t("Desmarque o que não quiser. O ponto colorido diz de onde cada um vem.", "Untick what you do not want. The dot shows where each app comes from.")
    property var apps: []
    property var fora: []
    readonly property var desenho: ({ navegador: ["globe", "#e8663d"], arquivos: ["folder", "#e8a23d"], compactados: ["archive", "#8d6a5c"], fotos: ["image", "#4aa579"], videos: ["play", "#8a63d2"],
        pdf: ["file-text", "#d5484d"], texto: ["pencil-line", "#4a86e8"], calculadora: ["calculator", "#6c707c"], terminal: ["terminal", "#3d4150"], loja: ["shopping-bag", "#3f7be0"], monitor: ["activity", "#2fa3a8"] })
    function deIdioma(x) { return typeof x === "string" ? x : en ? x.en : x.pt }
    function trocar(nome) {
        var f = fora.slice()
        var i = f.indexOf(nome)
        if (i < 0) f.push(nome); else f.splice(i, 1)
        fora = f
        Global.insert("windos_fora", f.join(" ")) // texto: uma lista do QML não chega ao Python nem às outras telas
    }
    Component.onCompleted: {
        Global.insert("windos_fora", "")
        Ajudante.pedir("/aplicativos", null, function (r) { if (r) { apps = r; Global.insert("windos_quantos", r.length) } })
        Ajudante.pedir("/estado", null, function (r) { if (r && r.windos_fora) { fora = r.windos_fora.split(" "); Global.insert("windos_fora", r.windos_fora) } })
    }
    Grid {
        id: grade
        width: parent.width
        columns: 2
        columnSpacing: 14
        rowSpacing: 10
        Repeater {
            model: p.apps
            Cartao {
                id: a
                required property var modelData
                readonly property bool dentro: p.fora.indexOf(modelData.id) < 0
                readonly property var d: p.desenho[modelData.id] || ["package", "#5c5f6b"]
                width: (grade.width - 14) / 2
                height: 64
                activeFocusOnTab: true
                Keys.onSpacePressed: p.trocar(modelData.id)
                border.width: activeFocus ? 2 : 0
                border.color: Cores.apagado
                Rectangle { x: 14; anchors.verticalCenter: parent.verticalCenter; width: 38; height: 38; radius: 10; color: a.d[1]; opacity: a.dentro ? 1 : 0.4; Icone { anchors.centerIn: parent; width: 21; nome: a.d[0]; cor: "#ffffff"; grossura: 1.9 } }
                Column {
                    x: 66
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3
                    Texto { text: p.deIdioma(a.modelData.nome); width: a.width - 110; opacity: a.dentro ? 1 : 0.55 }
                    Row {
                        spacing: 6
                        Texto { text: p.deIdioma(a.modelData.funcao); color: Cores.apagado; font.pixelSize: 12; font.weight: Font.Normal; rightPadding: 6 }
                        Rectangle { width: 8; height: 8; radius: 4; color: Cores.doSelo(a.modelData.origem.tipo); anchors.verticalCenter: parent.verticalCenter }
                        Texto { text: a.modelData.origem.tipo === "site" ? p.t("Site oficial", "Official site") : a.modelData.origem.selo; font.pixelSize: 12 }
                    }
                }
                Marca { marcado: a.dentro; anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter } }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: p.trocar(a.modelData.id) }
            }
        }
    }
    Texto {
        anchors { top: grade.bottom; topMargin: 14; left: parent.left; leftMargin: 4 }
        text: p.t((p.apps.length - p.fora.length) + " de " + p.apps.length + " marcados", (p.apps.length - p.fora.length) + " of " + p.apps.length + " selected")
        color: Cores.apagado
        font.pixelSize: 13
    }
}
