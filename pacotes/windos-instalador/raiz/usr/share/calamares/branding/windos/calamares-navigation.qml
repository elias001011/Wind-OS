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
    property string aviso: ""
    // Cada trava vale só na tela que a pôs: voltar da conta sem senha não prende a do disco.
    readonly property bool travada: trava === "copia" && passo === 5 || trava === "senha" && passo === 4
    readonly property int passo: ViewManager.currentStepIndex
    readonly property bool disco: passo === 3
    function ler() {
        en = Global.value("windos_idioma") === "en"
        trava = Global.value("windos_trava") || ""
    }
    // Depois, e não na hora: o aviso chega com o Global ainda trancado.
    Connections { target: Global; function onChanged() { Qt.callLater(barra.ler) } }
    // Na tela do disco, que é a do Calamares, os cuidados com o Windows ficam aqui embaixo.
    onDiscoChanged: if (disco) Ajudante.pedir("/maquina", null, function (m) {
        if (!m || !m.windows) { barra.aviso = ""; return }
        barra.aviso = m.bitlocker ? (barra.en ? "This Windows is locked with BitLocker. Turn it off in Windows to install side by side."
                                              : "Este Windows está trancado com BitLocker. Desligue o BitLocker no Windows para instalar ao lado.")
            : m.hibernado ? (barra.en ? "Windows was not fully shut down. Start it, hold Shift and choose Shut down, then come back."
                                      : "O Windows não foi desligado por completo. Entre nele, segure Shift ao clicar em Desligar e volte aqui.")
            : (barra.en ? "Before going on, back up what matters and shut Windows down completely." : "Antes de seguir, faça uma cópia do que importa e desligue o Windows por completo.")
    })
    RowLayout {
        anchors { fill: parent; leftMargin: 56; rightMargin: 56; bottomMargin: 20; topMargin: 2 }
        spacing: 12
        Icone { visible: aviso.visible; Layout.preferredWidth: 18; Layout.preferredHeight: 18; nome: "triangle-alert"; cor: Cores.aviso }
        Texto { id: aviso; visible: barra.disco && text; text: barra.aviso; Layout.fillWidth: true; wrapMode: Text.WordWrap; font.pixelSize: 13; maximumLineCount: 3 }
        Item { visible: !aviso.visible; Layout.fillWidth: true }
        Botao {
            text: barra.en ? "Back" : "Voltar"
            visible: ViewManager.backAndNextVisible && barra.passo > 0 && barra.passo < 6
            enabled: ViewManager.backEnabled
            onClicked: ViewManager.back()
        }
        Botao {
            principal: true
            visible: ViewManager.backAndNextVisible && barra.passo < 6
            enabled: ViewManager.nextEnabled && !barra.travada
            text: barra.passo === 5 ? (barra.en ? "Install" : "Instalar")
                : barra.passo === 1 && !Network.hasInternet ? (barra.en ? "Continue without internet" : "Continuar sem internet")
                : (barra.en ? "Continue" : "Continuar")
            onClicked: ViewManager.next()
        }
    }
}
