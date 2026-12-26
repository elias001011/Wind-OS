import io.calamares.ui 1.0
import io.calamares.core 1.0
import QtQuick
import QtQuick.Layouts
import "."
import "ajudante.js" as Ajudante

Rectangle {
    id: barra
    color: Cores.fundo
    height: 64
    property bool en: false
    property string trava: ""
    // Cada trava vale só na tela que a pôs: voltar da conta sem senha não prende a do disco.
    readonly property bool travada: trava === "copia" && passo === 5 || trava === "senha" && passo === 4 || trava === "disco" && passo === 3 && !aMao
    // "Escolher as partições" é a tela do Calamares, e o instalador abre de novo só para mostrá-la: sem as três primeiras
    // telas, que já foram respondidas. Assim nada do que se mexeu em uma fica valendo na outra.
    property string tela: "inicio"
    readonly property bool aMao: tela === "manual"
    readonly property int passo: ViewManager.currentStepIndex + (tela === "inicio" ? 0 : 3)
    function ler() {
        en = Global.value("windos_idioma") === "en"
        trava = Global.value("windos_trava") || ""
    }
    // Depois, e não na hora: o aviso chega com o Global ainda trancado.
    Connections { target: Global; function onChanged() { Qt.callLater(barra.ler) } }
    readonly property var respostas: ["windos_idioma", "windos_teclado", "windos_teclado_qual", "windos_fuso", "windos_fora", "windos_mais", "windos_quantos", "windos_rede", "windos_atualizar", "windos_nvidia", "windos_ambiente", "windos_online"]
    Component.onCompleted: Ajudante.pedir("/estado", null, function (r) {
        if (!r || !r.tela) return
        tela = r.tela
        if (tela !== "inicio") respostas.forEach(function (k) { Global.insert(k, r[k]) })
    })
    function reabrir(para) {
        var e = { tela: para }
        respostas.forEach(function (k) { e[k] = Global.value(k) })
        Ajudante.pedir("/reabrir", e, function () {})
    }
    function avancar() {
        if (passo === 3 && !aMao && Global.value("windos_manual")) reabrir("manual")
        else ViewManager.next()
    }
    function voltar() {
        if (passo === 3 && tela !== "inicio") reabrir(aMao ? "disco" : "inicio")
        else ViewManager.back()
    }
    // As páginas ficam 9 px para dentro da janela, e os botões terminam junto com os cartões delas.
    RowLayout {
        anchors { fill: parent; leftMargin: 65; rightMargin: 65; bottomMargin: 20; topMargin: 2 }
        spacing: 12
        Item { Layout.fillWidth: true }
        Botao {
            text: barra.en ? "Back" : "Voltar"
            visible: ViewManager.backAndNextVisible && barra.passo > 0 && barra.passo < 6
            enabled: ViewManager.backEnabled || barra.passo === 3
            onClicked: barra.voltar()
        }
        Botao {
            principal: true
            visible: ViewManager.backAndNextVisible && barra.passo < 6
            enabled: ViewManager.nextEnabled && !barra.travada
            text: barra.passo === 5 ? (barra.en ? "Install" : "Instalar")
                : barra.passo === 1 && !Network.hasInternet ? (barra.en ? "Continue without internet" : "Continuar sem internet")
                : (barra.en ? "Continue" : "Continuar")
            onClicked: barra.avancar()
        }
    }
}
