import io.calamares.core 1.0
import QtQuick
import QtQuick.Controls.Basic
import "."
import "ajudante.js" as Ajudante

// Fica acima da barra de progresso enquanto instala.
Rectangle {
    id: p
    color: Cores.fundo
    property bool en: Global.value("windos_idioma") !== "pt"
    property int agora: 0
    property string passo
    property bool pode: false
    property bool pulou: false
    property bool comandos: false
    property string registro: ""
    // Mostra as telas da Wind apenas quando ela foi escolhida. Inglês é a primeira versão,
    // português acompanha a escolha do instalador. Só duas imagens da página atual são carregadas.
    property bool outro: !!Global.value("windos_ambiente")
    readonly property var todas: [
        ["Your space, your way", "Dock, menu and system controls in one place.", "Seu espaço, do seu jeito", "Dock, menu e controles do sistema em um só lugar.", "desktop.jpg", "panel.jpg"],
        ["Ready to play", "Choose the graphics card and features for each game.", "Pronto para jogar", "Escolha a placa de vídeo e os recursos de cada jogo.", "games-page.jpg", "games.jpg"],
        ["You choose when to change", "Updates only when you ask, all in one list.", "Você escolhe quando mudar", "Atualizações só quando você pedir, tudo na mesma lista.", "updates.jpg", ""]
    ]
    readonly property var outras: [
        ["Your system, your choice", "Install the desktop and applications you choose.", "Seu sistema, sua escolha", "Instale o ambiente e os aplicativos que você escolher.", "", ""],
        ["A copy before changes", "System copies are available from the startup menu. They do not include personal files.", "Uma cópia antes de mudar", "As cópias do sistema ficam no menu de ligar. Elas não incluem arquivos pessoais.", "", ""]
    ]
    readonly property var frases: outro ? outras : todas
    readonly property var atual: frases[Math.min(agora, frases.length - 1)]
    function foto(nome) {
        return nome && !p.comandos ? Qt.resolvedUrl("destaques/" + (p.en ? "en" : "pt-BR") + "/" + nome) : ""
    }
    function onActivate() { p.en = Global.value("windos_idioma") !== "pt"; p.outro = !!Global.value("windos_ambiente"); p.agora = 0; tempo.start(); olhar.start(); comandos = false; registro = "" }
    function onLeave() { tempo.stop(); olhar.stop(); comandos = false }
    Timer { id: tempo; interval: 9000; repeat: true; onTriggered: if (!p.comandos) p.agora = (p.agora + 1) % p.frases.length }
    Timer { id: olhar; interval: 1000; repeat: true; triggeredOnStart: true; onTriggered: Ajudante.pedir("/passo", null, function (r) { if (!r) return; if (p.passo !== r.texto && !r.pular) p.pulou = false; p.passo = r.texto; p.pode = r.pular }) }
    Texto { anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 12 }
        text: p.passo || (p.en ? "Copying the system" : "Copiando o sistema"); color: Cores.apagado; font.weight: Font.Light }
    // Só enquanto baixa: seguir com o que já está no pendrive.
    Botao {
        visible: p.pode && !p.pulou
        anchors { right: parent.right; bottom: parent.bottom; bottomMargin: 4 }
        implicitHeight: 36
        text: p.en ? "Continue without downloading" : "Seguir sem baixar"
        onClicked: { p.pulou = true; Ajudante.pedir("/pular", { sim: 1 }, function (r) { if (!r || !r.certo) p.pulou = false }) }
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
    // A montagem segue o visual aprovado: título curto, uma captura principal e outra de detalhe.
    // Em telas muito baixas o texto e o progresso têm prioridade sobre as imagens.
    Item {
        id: destaque
        visible: !p.comandos
        anchors { left: parent.left; right: parent.right; leftMargin: 28; rightMargin: 28; top: alternar.bottom; topMargin: 10; bottom: parent.bottom; bottomMargin: 48 }
        Column {
            id: cabecalho
            width: parent.width
            spacing: 5
            Texto { text: "WIND OS"; font.pixelSize: 11; color: Cores.apagado; forte: true }
            Texto { text: p.atual[p.en ? 0 : 2]; font.pixelSize: destaque.height < 350 ? 19 : 24; forte: true; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone }
            Texto { text: p.atual[p.en ? 1 : 3]; color: Cores.apagado; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; font.pixelSize: 14 }
        }
        Row {
            id: pontos
            anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
            spacing: 8
            Repeater {
                model: p.frases.length
                Rectangle { required property int index; width: 7; height: 7; radius: 4; color: index === p.agora ? Cores.texto : Cores.contorno }
            }
        }
        Row {
            id: fotos
            visible: !!p.atual[4] && height >= 90
            anchors { top: cabecalho.bottom; topMargin: 12; bottom: pontos.top; bottomMargin: 12; left: parent.left; right: parent.right }
            spacing: 12
            Repeater {
                model: p.atual[5] ? [p.atual[4], p.atual[5]] : [p.atual[4]]
                Item {
                    required property string modelData
                    required property int index
                    width: p.atual[5] ? (fotos.width - fotos.spacing) * (index === 0 ? 0.65 : 0.35) : fotos.width
                    height: fotos.height
                    Image {
                        id: captura
                        anchors.fill: parent
                        source: fotos.visible ? p.foto(modelData) : ""
                        fillMode: Image.PreserveAspectFit
                        asynchronous: true
                        cache: false
                        sourceSize.width: Math.min(1100, Math.max(300, Math.ceil(width * 1.5)))
                        Accessible.role: Accessible.Graphic
                        Accessible.name: p.en ? "Wind OS screenshot" : "Captura do Wind OS"
                    }
                    // Uma moldura da cor do fundo cobre as pontas da imagem, e a borda acompanha a curva.
                    Rectangle {
                        visible: captura.status === Image.Ready
                        anchors.centerIn: captura
                        width: captura.paintedWidth + 16; height: captura.paintedHeight + 16
                        color: "transparent"; radius: 18; border.color: Cores.fundo; border.width: 8
                        Rectangle { anchors.fill: parent; anchors.margins: 7; color: "transparent"; radius: 11; border.color: Cores.contorno; border.width: 1 }
                    }
                }
            }
        }
    }
}
