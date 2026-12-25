import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick
import "."

Pagina {
    id: p
    readonly property bool falhou: config.failed
    titulo: falhou ? t("A instalação parou", "The installation stopped") : t("O Wind OS está instalado", "Wind OS is installed")
    detalhe: falhou ? config.failureMessage : t("Ao reiniciar, tire o pendrive.", "Remove the drive when the computer restarts.")
    Column {
        width: parent.width
        spacing: 20
        Texto { visible: p.falhou; width: parent.width; text: config.failureDetails; wrapMode: Text.WordWrap; color: Cores.apagado; font.pixelSize: 13; maximumLineCount: 14 }
        Row {
            spacing: 12
            Botao { principal: true; visible: !p.falhou; text: p.t("Reiniciar agora", "Restart now"); onClicked: { config.restartNowWanted = true; ViewManager.quit() } }
            Botao { text: p.t("Continuar no pendrive", "Keep using the drive"); onClicked: { config.restartNowWanted = false; ViewManager.quit() } }
        }
    }
}
