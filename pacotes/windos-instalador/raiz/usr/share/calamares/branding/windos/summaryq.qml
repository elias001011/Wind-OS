import io.calamares.core 1.0
import QtQuick
import QtQuick.Controls.Basic
import "."

Pagina {
    id: p
    titulo: t("Resumo", "Summary")
    detalhe: t("Até aqui, nada mudou no computador.", "Nothing has changed on this computer so far.")
    property bool copia: false
    property string disco: ""
    property string conta: ""
    property string quantos: ""
    function onLeave() { Global.insert("windos_trava", "") }
    // O módulo do Calamares não avisa a página ao abrir e não lê configuração (por isso o nome
    // deste arquivo é o do módulo). Quem avisa é a lista de mudanças, refeita a cada entrada.
    Connections { target: config.summaryModel; function onModelReset() { Qt.callLater(p.juntar) } }
    function juntar() {
        en = Global.value("windos_idioma") === "en"
        copia = false
        Global.insert("windos_trava", "copia")
        var m = config.summaryModel
        // A segunda linha do resumo do Calamares é a do disco; o papel 256 é o texto dela.
        var achado = ""
        for (var i = 0; i < m.rowCount(); i++) {
            var s = String(m.data(m.index(i, 0), 256) || "")
            if (/dev\/|<strong>/.test(s) && s.length > achado.length) achado = s
        }
        disco = achado
        conta = Global.value("username") + "@" + (Global.value("hostname") || "windos")
        var todos = Global.value("windos_quantos") || 0
        var ficam = todos - (Global.value("windos_fora") || "").split(" ").filter(Boolean).length
        quantos = t(ficam + " de " + todos + " básicos", ficam + " of " + todos + " basic apps")
    }
    component Item2: Item {
        property string icone
        property string rotulo
        property string valor
        width: parent.width
        height: 50
        Icone { x: 20; nome: parent.icone; cor: Cores.apagado; anchors.verticalCenter: parent.verticalCenter }
        Texto { x: 54; text: parent.rotulo; anchors.verticalCenter: parent.verticalCenter }
        Texto { text: parent.valor; color: Cores.apagado; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } }
    }
    Column {
        width: parent.width
        spacing: 14
        Cartao {
            width: parent.width
            height: 158
            Column {
                y: 4
                width: parent.width
                Item2 { icone: "layout-dashboard"; rotulo: p.t("Ambiente", "Desktop"); valor: "Wind" }
                Item2 { icone: "layout-grid"; rotulo: p.t("Aplicativos", "Apps"); valor: p.quantos }
                Item2 { icone: "user"; rotulo: p.t("Conta", "Account"); valor: p.conta }
            }
        }
        Texto { text: p.t("O que muda no disco", "What changes on the disk"); color: Cores.apagado; forte: true; leftPadding: 4 }
        Cartao {
            width: parent.width
            height: Math.min(texto.implicitHeight + 36, 190)
            clip: true
            Flickable {
                anchors { fill: parent; margins: 18 }
                contentHeight: texto.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                Text { id: texto; width: parent.width; text: p.disco; textFormat: Text.StyledText; wrapMode: Text.WordWrap; color: Cores.texto; font.family: Cores.letra; font.pixelSize: 13; lineHeight: 1.35 }
            }
        }
        Cartao { width: parent.width; height: 62; Linha { height: 62; icone: "hard-drive"; titulo: p.t("Tenho cópia dos meus arquivos importantes", "I have a backup of my important files"); marcado: p.copia; onClicado: { p.copia = !p.copia; Global.insert("windos_trava", p.copia ? "" : "copia") } } }
    }
}
