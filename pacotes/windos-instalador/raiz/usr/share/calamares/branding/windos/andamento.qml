import io.calamares.core 1.0
import QtQuick
import QtQuick.Controls.Basic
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
    property bool comandos: false
    property string registro: ""
    // Com outro ambiente no lugar da Wind, as frases que falam das telas dela ficam de fora.
    property bool outro: !!Global.value("windos_ambiente")
    readonly property var frases: todas.filter(function (f) { return !outro || !f[4] })
    readonly property var todas: [["Nada roda sem você pedir", "Sem procura de atualização, sem registro de uso e sem aviso em segundo plano.", "Nothing runs unless you ask", "No update checks, no usage tracking, no background nagging."],
        ["Um lugar para atualizar", "Configurações, Atualizações: o sistema, a Wind e os aplicativos na mesma lista.", "One place to update", "Settings, Updates: the system, Wind and your apps in one list.", "wind"],
        ["Feito para jogos", "O computador dá o máximo só enquanto um jogo pede, e volta ao normal depois.", "Made for games", "The computer gives its best only while a game asks for it, then goes back to normal."],
        ["Super abre o menu", "Digite para procurar. Super + Tab mostra as áreas de trabalho.", "Super opens the menu", "Type to search. Super + Tab shows your workspaces.", "wind"],
        ["Uma cópia antes de mudar", "O sistema guarda uma antes de cada atualização. Ela aparece no menu de ligar.", "A copy before changes", "The system keeps one before each update. It shows up in the startup menu."]]
    function onActivate() { p.en = Global.value("windos_idioma") === "en"; p.outro = !!Global.value("windos_ambiente"); tempo.start(); olhar.start(); comandos = false; registro = "" }
    function onLeave() { tempo.stop(); olhar.stop(); comandos = false }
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
    Botao {
        id: alternar
        anchors { right: parent.right; top: parent.top; topMargin: 8 }
        implicitHeight: 34
        text: p.comandos ? (p.en ? "Hide commands" : "Ocultar comandos") : (p.en ? "Show commands" : "Ver comandos")
        onClicked: p.comandos = !p.comandos
    }
    Timer {
        interval: 1000
        repeat: true
        running: p.comandos
        triggeredOnStart: true
        onTriggered: Ajudante.pedir("/comandos", null, function (r) {
            if (r && p.registro !== r.texto) {
                var fim = painel.ScrollBar.vertical.position + painel.ScrollBar.vertical.size >= 0.98
                p.registro = r.texto
                if (fim) Qt.callLater(function () { painel.ScrollBar.vertical.position = 1 - painel.ScrollBar.vertical.size })
            }
        })
    }
    ScrollView {
        id: painel
        visible: p.comandos
        anchors { left: parent.left; right: parent.right; top: alternar.bottom; topMargin: 8; bottom: parent.bottom; bottomMargin: 54 }
        clip: true
        background: Rectangle { color: Cores.cartao; radius: 12 }
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
        TextArea {
            readOnly: true
            selectByMouse: true
            textFormat: TextEdit.PlainText
            wrapMode: TextEdit.WrapAnywhere
            font.family: "monospace"
            font.pixelSize: 12
            color: Cores.texto
            padding: 12
            text: p.registro || (p.en ? "Waiting for the next Wind OS installation command..." : "Aguardando o próximo comando de instalação do Wind OS...")
            Accessible.name: p.en ? "Installation commands" : "Comandos de instalação"
        }
    }
    Column {
        visible: !p.comandos
        anchors.centerIn: parent
        width: parent.width - 120
        spacing: 14
        Icone { nome: "download"; width: 44; cor: Cores.apagado; grossura: 1.5; anchors.horizontalCenter: parent.horizontalCenter }
        Texto { text: p.frases[p.agora][p.en ? 2 : 0]; font.pixelSize: 24; forte: true; width: parent.width; horizontalAlignment: Text.AlignHCenter }
        Texto { text: p.frases[p.agora][p.en ? 3 : 1]; color: Cores.apagado; width: parent.width; wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignHCenter; lineHeight: 1.35; font.weight: Font.Light }
    }
}
