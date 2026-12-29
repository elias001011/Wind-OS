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
    property bool rede: false
    // Cada trava vale só na tela que a pôs: voltar da conta sem senha não prende a do disco.
    readonly property bool travada: trava === "copia" && passo === 5 || trava === "senha" && passo === 4 || trava === "disco" && passo === 3 && !aMao || trava === "novidade" && passo === 1
    // "Particionar à mão" é a tela do Calamares, e o instalador abre de novo só para mostrá-la: sem as três primeiras
    // telas, que já foram respondidas. Assim nada do que se mexeu em uma fica valendo na outra. Quando ele se atualiza,
    // abre inteiro e volta sozinho para a da Internet: a do idioma, já respondida, é quem faz o Calamares ver a rede.
    property string tela: "inicio"
    readonly property bool aMao: tela === "manual"
    readonly property int passo: ViewManager.currentStepIndex + (aMao || tela === "disco" ? 3 : 0)
    function ler() {
        en = Global.value("windos_idioma") === "en"
        trava = Global.value("windos_trava") || ""
        rede = Global.value("windos_rede") === "sim"
    }
    // Depois, e não na hora: o aviso chega com o Global ainda trancado.
    Connections { target: Global; function onChanged() { Qt.callLater(barra.ler) } }
    Component.onCompleted: Ajudante.pedir("/estado", null, function (r) {
        if (!r || !r.tela) return
        tela = r.tela
        if (tela === "internet") passar.start()
        else if (tela !== "inicio") Ajudante.respostas.forEach(function (k) { if (r[k] !== undefined) Global.insert(k, r[k]) })
    })
    // O Calamares confere o computador antes de deixar passar da primeira tela.
    Timer {
        id: passar
        interval: 100
        repeat: true
        onTriggered: if (ViewManager.currentStepIndex > 0) stop(); else if (ViewManager.nextEnabled && Global.value("windos_idioma")) ViewManager.next()
    }
    function avancar() {
        if (passo === 3 && !aMao && Global.value("windos_manual")) Ajudante.reabrir(Global, "manual")
        else ViewManager.next()
    }
    function voltar() {
        if (passo === 3 && (aMao || tela === "disco")) Ajudante.reabrir(Global, aMao ? "disco" : "inicio")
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
            enabled: (ViewManager.backEnabled || barra.passo === 3) && !(barra.trava === "novidade" && barra.passo === 1)
            onClicked: barra.voltar()
        }
        Botao {
            principal: true
            visible: ViewManager.backAndNextVisible && barra.passo < 6
            enabled: ViewManager.nextEnabled && !barra.travada
            text: barra.passo === 5 ? (barra.en ? "Install" : "Instalar")
                : barra.passo === 1 && !barra.rede ? (barra.en ? "Continue without internet" : "Continuar sem internet")
                : (barra.en ? "Continue" : "Continuar")
            onClicked: barra.avancar()
        }
    }
}
