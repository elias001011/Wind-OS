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
    property bool pode: false
    property bool pulou: false
    // Com outro ambiente no lugar da Wind, as frases que falam das telas dela ficam de fora.
    property bool outro: !!Global.value("windos_ambiente")
    readonly property var frases: todas.filter(function (f) { return !outro || !f[4] })
    readonly property var todas: [["Nada roda sem você pedir", "Sem procura de atualização, sem registro de uso e sem aviso em segundo plano.", "Nothing runs unless you ask", "No update checks, no usage tracking, no background nagging."],
        ["Um lugar para atualizar", "Configurações, Atualizações: o sistema, a Wind e os aplicativos na mesma lista.", "One place to update", "Settings, Updates: the system, Wind and your apps in one list.", "wind"],
        ["Feito para jogos", "O computador dá o máximo só enquanto um jogo pede, e volta ao normal depois.", "Made for games", "The computer gives its best only while a game asks for it, then goes back to normal."],
        ["Super abre o menu", "Digite para procurar. Super + Tab mostra as áreas de trabalho.", "Super opens the menu", "Type to search. Super + Tab shows your workspaces.", "wind"],
        ["Uma cópia antes de mudar", "O sistema guarda uma antes de cada atualização. Ela aparece no menu de ligar.", "A copy before changes", "The system keeps one before each update. It shows up in the startup menu."]]
    function onActivate() { p.en = Global.value("windos_idioma") === "en"; p.outro = !!Global.value("windos_ambiente"); tempo.start(); olhar.start() }
    function onLeave() { tempo.stop(); olhar.stop() }
    Timer { id: tempo; interval: 9000; repeat: true; running: true; onTriggered: p.agora = (p.agora + 1) % p.frases.length }
    Timer { id: olhar; interval: 1000; repeat: true; triggeredOnStart: true; onTriggered: Ajudante.pedir("/passo", null, function (r) { if (!r) return; if (p.passo !== r.texto && !r.pular) p.pulou = false; p.passo = r.texto; p.pode = r.pular }) }
    Texto { anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 12 }
        text: p.passo || (p.en ? "Copying the system" : "Copiando o sistema"); color: Cores.apagado; font.weight: Font.Light }
    // Só enquanto baixa: seguir com o que já está no pendrive.
    Botao {
        visible: p.pode && !p.pulou
        anchors { right: parent.right; bottom: parent.bottom; bottomMargin: 4 }
        implicitHeight: 36
        text: p.en ? "Continue without downloading" : "Seguir sem baixar"
        onClicked: { p.pulou = true; Ajudante.pedir("/pular", { sim: 1 }, function () {}) }
    }
    Column {
        anchors.centerIn: parent
        width: parent.width - 120
        spacing: 14
        Icone { nome: "download"; width: 44; cor: Cores.apagado; grossura: 1.5; anchors.horizontalCenter: parent.horizontalCenter }
        Texto { text: p.frases[p.agora][p.en ? 2 : 0]; font.pixelSize: 24; forte: true; width: parent.width; horizontalAlignment: Text.AlignHCenter }
        Texto { text: p.frases[p.agora][p.en ? 3 : 1]; color: Cores.apagado; width: parent.width; wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignHCenter; lineHeight: 1.35; font.weight: Font.Light }
    }
}
