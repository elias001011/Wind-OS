import io.calamares.core 1.0
import QtQuick
import QtQuick.Controls.Basic
import "."
import "ajudante.js" as Ajudante

// Idioma, teclado e fuso em uma tela só. O que se escolhe aqui vale para o instalador e para o sistema instalado.
Pagina {
    id: p
    titulo: t("Idioma e teclado", "Language and keyboard")
    detalhe: t("Nada muda no computador até você confirmar no resumo.", "Nothing changes on this computer until you confirm at the summary.")
    property var teclados: [["br", "", "Português (Brasil), ABNT2", "Portuguese (Brazil), ABNT2"], ["us", "intl", "Inglês (EUA), internacional com acentos", "English (US), international with accents"],
        ["us", "", "Inglês (EUA)", "English (US)"], ["pt", "", "Português (Portugal)", "Portuguese (Portugal)"], ["es", "", "Espanhol", "Spanish"]]
    property int teclado: 0
    property string fuso: "America/Sao_Paulo"
    property var fusos: []

    function idioma(qual) {
        var m = config.languagesModel
        for (var i = 0; i < m.rowCount(); i++) {
            // Papel 257 é o nome em inglês (EnglishLabelRole).
            var nome = String(m.data(m.index(i, 0), 257))
            if (qual === "en" ? nome === "American English" : nome.indexOf("Portuguese") === 0 && nome.indexOf("Brazil") > 0) { config.localeIndex = i; break }
        }
        Global.insert("windos_idioma", qual)
        en = qual === "en"
    }
    // O pendrive liga em inglês se ninguém escolher. Quem passa para o português leva junto o teclado e o fuso do Brasil,
    // a não ser que já tenha mexido neles; voltando atrás, eles voltam. Quem já ligou em português só troca a língua.
    property bool trouxe: false
    function escolher(qual) {
        if ((qual === "en") === en) return
        var ingles = [2, "America/New_York"], brasil = [0, "America/Sao_Paulo"]
        var de = qual === "pt" ? ingles : brasil, para = qual === "pt" ? brasil : ingles
        if (qual === "pt" || trouxe) {
            if (teclado === de[0]) teclado = para[0]
            if (fuso === de[1]) { fuso = para[1]; caixa.currentIndex = fusos.indexOf(fuso) }
            trouxe = qual === "pt"
        }
        idioma(qual)
        guardar()
    }
    function guardar() {
        Global.insert("windos_teclado", teclados[teclado][0] + " " + teclados[teclado][1])
        Global.insert("windos_teclado_qual", teclado)
        Global.insert("windos_fuso", fuso)
        Ajudante.pedir("/teclado", { layout: teclados[teclado][0], variant: teclados[teclado][1] }, function () {})
    }
    Component.onCompleted: {
        // O que veio do menu de ligar do pendrive.
        idioma(Qt.locale().name.startsWith("pt") ? "pt" : "en")
        if (en) { teclado = 2; fuso = "America/New_York" }
        // Ao voltar de "Particionar à mão", o instalador abre de novo com o que já estava escolhido.
        Ajudante.pedir("/estado", null, function (r) {
            if (r && r.windos_idioma) { idioma(r.windos_idioma); teclado = r.windos_teclado_qual; fuso = r.windos_fuso }
            guardar()
            Ajudante.pedir("/fusos", null, function (r) { if (r) { fusos = r; caixa.currentIndex = r.indexOf(fuso) } })
        })
    }

    Column {
        anchors.fill: parent
        spacing: 14
        // O que impede de instalar neste computador, com a explicação do Calamares.
        Cartao {
            visible: !config.requirementsModel.satisfiedMandatory && faltas.count > 0
            width: parent.width
            height: visible ? impede.height + 28 : 0
            Column {
                id: impede
                x: 20
                y: 14
                width: parent.width - 40
                spacing: 8
                Repeater {
                    id: faltas
                    model: config.unsatisfiedRequirements
                    Row { required property string negatedText; required property bool mandatory; visible: mandatory; spacing: 16; Icone { nome: "triangle-alert"; width: 20; cor: Cores.aviso } Texto { text: negatedText; width: impede.width - 40; wrapMode: Text.WordWrap } }
                }
            }
        }
        Cartao {
            width: parent.width
            height: l1.height + 8
            Column {
                id: l1
                y: 4
                width: parent.width
                Linha { icone: "languages"; titulo: "English"; um: true; marcado: p.en; onClicado: p.escolher("en"); focus: true }
                Linha { icone: "languages"; titulo: "Português (Brasil)"; um: true; marcado: !p.en; onClicado: p.escolher("pt") }
            }
        }
        Texto { text: p.t("Teclado", "Keyboard"); color: Cores.apagado; forte: true }
        Cartao {
            width: parent.width
            height: l2.height + 8
            Column {
                id: l2
                y: 4
                width: parent.width
                Repeater {
                    model: p.teclados
                    Linha {
                        required property var modelData
                        required property int index
                        height: 42
                        titulo: p.en ? modelData[3] : modelData[2]
                        um: true
                        marcado: p.teclado === index
                        onClicado: { p.teclado = index; p.guardar() }
                    }
                }
            }
        }
        Row {
            width: parent.width
            spacing: 14
            Campo { width: (parent.width - 14) / 2; placeholderText: p.t("Teste o teclado aqui: ç, ã, é, ?", "Try the keyboard here") }
            Lista {
                id: caixa
                width: (parent.width - 14) / 2
                model: p.fusos
                antes: p.t("Fuso: ", "Time zone: ")
                nome: function (z) { var n = z.split("/").slice(1).reverse().join(", ").replace(/_/g, " "); return ({ "Sao Paulo": "São Paulo", "Belem": "Belém", "Cuiaba": "Cuiabá", "Maceio": "Maceió", "Santarem": "Santarém", "Eirunepe": "Eirunepé", "Araguaina": "Araguaína" })[n] || n }
                onActivated: { p.fuso = currentText; p.guardar() }
            }
        }
    }
}
