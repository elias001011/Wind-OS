import io.calamares.core 1.0
import QtQuick
import "."
import "ajudante.js" as Ajudante

// Fica acima da barra de progresso enquanto instala.
Rectangle {
    id: p
    color: Cores.fundo
    property bool en: Global.value("windos_idioma") === "en"
    property int agora: 0
    property string passo
    readonly property var frases: [["Nada roda sem você pedir", "Sem procura de atualização, sem registro de uso e sem aviso em segundo plano.", "Nothing runs unless you ask", "No update checks, no usage tracking, no background nagging."],
        ["Um lugar para atualizar", "Configurações, Atualizações: o sistema, a Wind e os aplicativos na mesma lista.", "One place to update", "Settings, Updates: the system, Wind and your apps in one list."],
        ["Feito para jogos", "O computador dá o máximo só enquanto um jogo pede, e volta ao normal depois.", "Made for games", "The computer gives its best only while a game asks for it, then goes back to normal."],
        ["Super abre o menu", "Digite para procurar. Super + Tab mostra as áreas de trabalho.", "Super opens the menu", "Type to search. Super + Tab shows your workspaces."]]
    function onActivate() { p.en = Global.value("windos_idioma") === "en"; tempo.start(); olhar.start() }
    function onLeave() { tempo.stop(); olhar.stop() }
    Timer { id: tempo; interval: 9000; repeat: true; running: true; onTriggered: p.agora = (p.agora + 1) % p.frases.length }
    Timer { id: olhar; interval: 1000; repeat: true; triggeredOnStart: true; onTriggered: Ajudante.pedir("/passo", null, function (r) { if (r) p.passo = r.texto }) }
    Texto { anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 56; rightMargin: 56; bottomMargin: 12 }
        text: p.passo || (p.en ? "Copying the system" : "Copiando o sistema"); color: Cores.apagado; font.weight: Font.Normal }
    Column {
        anchors.centerIn: parent
        width: parent.width - 120
        spacing: 14
        Icone { nome: "download"; width: 44; cor: Cores.apagado; grossura: 1.5; anchors.horizontalCenter: parent.horizontalCenter }
        Texto { text: p.frases[p.agora][p.en ? 2 : 0]; font.pixelSize: 24; forte: true; width: parent.width; horizontalAlignment: Text.AlignHCenter }
        Texto { text: p.frases[p.agora][p.en ? 3 : 1]; color: Cores.apagado; width: parent.width; wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignHCenter; lineHeight: 1.35; font.weight: Font.Normal }
    }
}
