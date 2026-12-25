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
    property var teclados: [["br", "abnt2", "Português (Brasil), ABNT2", "Portuguese (Brazil), ABNT2"], ["us", "intl", "Inglês (EUA), internacional com acentos", "English (US), international with accents"],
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
    function guardar() {
        Global.insert("windos_teclado", teclados[teclado][0] + " " + teclados[teclado][1])
        Global.insert("windos_fuso", fuso)
        Ajudante.pedir("/teclado", { layout: teclados[teclado][0], variant: teclados[teclado][1] }, function () {})
    }
    Component.onCompleted: {
        idioma("pt")
        guardar()
        Ajudante.pedir("/fusos", null, function (r) { if (r) { fusos = r; caixa.currentIndex = r.indexOf(fuso) } })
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
                    Row { required property string negatedText; required property bool mandatory; visible: mandatory; spacing: 14; Icone { nome: "triangle-alert"; cor: Cores.aviso } Texto { text: negatedText; width: impede.width - 40; wrapMode: Text.WordWrap } }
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
                Linha { icone: "languages"; titulo: "Português (Brasil)"; um: true; marcado: !p.en; onClicado: p.idioma("pt"); focus: true }
                Linha { icone: "languages"; titulo: "English"; um: true; marcado: p.en; onClicado: p.idioma("en") }
            }
        }
        Texto { text: p.t("Teclado", "Keyboard"); color: Cores.apagado; forte: true; leftPadding: 4 }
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
            ComboBox {
                id: caixa
                width: (parent.width - 14) / 2
                height: 44
                model: p.fusos
                displayText: currentIndex < 0 ? "" : p.t("Fuso: ", "Time zone: ") + nome(currentText)
                function nome(z) { return z.split("/").slice(1).reverse().join(", ").replace(/_/g, " ") }
                onActivated: { p.fuso = currentText; p.guardar() }
                font.family: Cores.letra
                font.pixelSize: 14
                background: Rectangle { radius: 14; color: Cores.alto; border.width: caixa.activeFocus ? 2 : 0; border.color: Cores.claro }
                contentItem: Texto { leftPadding: 16; text: caixa.displayText; verticalAlignment: Text.AlignVCenter }
                indicator: Icone { nome: "chevrons-up-down"; cor: Cores.apagado; anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter } }
                popup: Popup {
                    y: -height - 6
                    width: caixa.width
                    height: 300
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
        }
    }
}
