import io.calamares.ui 1.0
import io.calamares.core 1.0
import QtQuick
import "."
import "ajudante.js" as Ajudante

Rectangle {
    id: lado
    color: Cores.fundo
    width: 190
    property bool en: false
    property int pulados: 0
    Component.onCompleted: Ajudante.pedir("/estado", null, function (r) { if (r && r.tela) pulados = ["disco", "manual"].indexOf(r.tela) >= 0 ? 3 : 0 })
    readonly property var passos: [["languages", "Idioma", "Language"], ["wifi", "Internet", "Internet"], ["layout-grid", "Aplicativos", "Apps"], ["hard-drive", "Disco", "Disk"],
        ["user", "Conta", "Account"], ["list-checks", "Resumo", "Summary"], ["download", "Instalação", "Installing"], ["circle-check", "Pronto", "Done"]]
    // O aviso de mudança chega com o Global ainda trancado: ler ali dentro travaria tudo.
    function ler() { en = Global.value("windos_idioma") === "en" }
    Connections { target: Global; function onChanged() { Qt.callLater(lado.ler) } }
    Texto { text: lado.en ? "Install Wind OS" : "Instalar o Wind OS"; x: 24; y: 28; font.pixelSize: 16; forte: true }
    Rectangle { anchors { right: parent.right; top: parent.top; bottom: parent.bottom; topMargin: 20; bottomMargin: 20 } width: 1; color: Cores.claro; opacity: 0.08 }
    Column {
        x: 12
        y: 72
        spacing: 5
        Repeater {
            model: lado.passos
            Rectangle {
                required property var modelData
                required property int index
                readonly property int agora: ViewManager.currentStepIndex + lado.pulados
                width: 164
                height: 42
                radius: 21
                color: index === agora ? Cores.alto : "transparent"
                Icone { x: 15; anchors.verticalCenter: parent.verticalCenter; nome: index < agora ? "check" : modelData[0]; cor: index === agora ? Cores.texto : Cores.apagado }
                Texto { x: 44; anchors.verticalCenter: parent.verticalCenter; text: lado.en ? modelData[2] : modelData[1]; color: index === agora ? Cores.texto : Cores.apagado; forte: index === agora }
            }
        }
    }
}
