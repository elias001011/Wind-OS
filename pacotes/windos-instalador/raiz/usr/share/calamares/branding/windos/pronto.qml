import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick
import "."

Pagina {
    id: p
    readonly property bool falhou: config.failed
    property string faltou: ""
    property bool semSwap: false
    property bool semNovas: false
    onAberta: { faltou = Global.value("windos_faltou") || ""; semSwap = !!Global.value("windos_sem_swap"); semNovas = !!Global.value("windos_sem_novas") }
    titulo: falhou ? t("A instalação parou", "The installation stopped") : t("O Wind OS está instalado", "Wind OS is installed")
    detalhe: falhou ? config.failureMessage : t("Ao reiniciar, tire o pendrive.", "Remove the drive when the computer restarts.")
    Column {
        width: parent.width
        spacing: 20
        Texto { visible: p.falhou; width: parent.width; text: config.failureDetails; wrapMode: Text.WordWrap; color: Cores.apagado; font.pixelSize: 13; maximumLineCount: 14 }
        Texto { visible: !p.falhou && !!p.faltou; width: parent.width; text: p.t("Estes não entraram, e dá para instalar depois, já no sistema: ", "These could not be added; you can add them later, from the system itself: ") + p.faltou; wrapMode: Text.WordWrap; color: Cores.aviso; font.pixelSize: 13 }
        Texto { visible: !p.falhou && p.semNovas; width: parent.width; text: p.t("O sistema entrou com as versões do pendrive. Depois é só atualizar, já nele.", "The system was installed with the versions on this drive. You can update later, from the system itself."); wrapMode: Text.WordWrap; color: Cores.aviso; font.pixelSize: 13 }
        Texto { visible: !p.falhou && p.semSwap; width: parent.width; text: p.t("O swap no disco não foi criado. O sistema funciona sem ele.", "The swap on the disk was not created. The system works without it."); wrapMode: Text.WordWrap; color: Cores.aviso; font.pixelSize: 13 }
        Row {
            spacing: 12
            Botao { principal: true; visible: !p.falhou; text: p.t("Reiniciar agora", "Restart now"); onClicked: { config.restartNowWanted = true; ViewManager.quit() } }
            Botao { text: p.t("Continuar no pendrive", "Keep using the drive"); onClicked: { config.restartNowWanted = false; ViewManager.quit() } }
        }
    }
}
