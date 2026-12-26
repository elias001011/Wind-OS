import io.calamares.core 1.0
import QtQuick
import QtQuick.Controls.Basic
import "."
import "ajudante.js" as Ajudante

Pagina {
    id: p
    titulo: "Internet"
    detalhe: ligado ? t("Você está conectado.", "You are connected.") : t("Conecte agora para ter a instalação completa.", "Connect now to get the full installation.")
    property bool ligado: Network.hasInternet
    property var redes: []
    property string aberta_: ""
    property string erro: ""
    property bool ocupado: false
    property var pc: ({ ambientes: [] })
    property bool atualizar: true
    property bool nvidia: false
    property string ambiente: ""
    // As outras telas e o instalador leem daqui. Sem internet, nada disto vale.
    function guardar() {
        Global.insert("windos_rede", ligado ? "sim" : "")
        Global.insert("windos_atualizar", ligado && atualizar ? "sim" : "")
        Global.insert("windos_nvidia", ligado && nvidia ? "sim" : "")
        Global.insert("windos_ambiente", ligado ? ambiente : "")
    }
    onLigadoChanged: guardar()
    Component.onCompleted: Ajudante.pedir("/computador", null, function (r) { if (r) pc = r })
    function procurar() {
        Ajudante.pedir("/redes", null, function (r) { if (r) redes = r })
        Network.checkHasInternet()
    }
    onAberta: { procurar(); relogio.start() }
    function onLeave() { relogio.stop(); guardar() }
    Timer { id: relogio; interval: 6000; repeat: true; onTriggered: if (!p.ocupado && !p.aberta_) p.procurar() }
    function conectar(rede, senha) {
        ocupado = true
        erro = ""
        Ajudante.pedir("/conectar", { rede: rede, senha: senha }, function (r) {
            ocupado = false
            if (r && r.certo) { aberta_ = ""; procurar() }
            else erro = t("Não conectou. Confira a senha.", "Could not connect. Check the password.")
        })
    }

    Column {
        anchors.fill: parent
        spacing: 14
        Cartao {
            width: parent.width
            height: Math.min(lista.contentHeight + 8, p.ligado ? 122 : 236)
            visible: p.redes.length > 0
            clip: true
            ListView {
                id: lista
                anchors { fill: parent; topMargin: 4; bottomMargin: 4 }
                model: p.redes
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                delegate: Column {
                    id: r
                    required property var modelData
                    width: lista.width
                    Linha {
                        icone: r.modelData.cabo ? "monitor" : "wifi"
                        titulo: r.modelData.nome || p.t("Cabo de rede", "Wired network")
                        detalhe: r.modelData.usando ? p.t("Conectado", "Connected") : ""
                        marcavel: r.modelData.usando
                        marcado: r.modelData.usando
                        um: true
                        Icone { visible: !r.modelData.usando && r.modelData.trancada; nome: "lock"; width: 16; cor: Cores.apagado; anchors { right: parent.right; rightMargin: 22; verticalCenter: parent.verticalCenter } }
                        onClicado: if (!r.modelData.usando && !r.modelData.cabo) { p.erro = ""; if (r.modelData.trancada && !r.modelData.salva) p.aberta_ = p.aberta_ === r.modelData.nome ? "" : r.modelData.nome; else p.conectar(r.modelData.nome, "") }
                    }
                    Row {
                        visible: p.aberta_ === r.modelData.nome && r.modelData.nome
                        x: 56
                        spacing: 10
                        bottomPadding: 12
                        Campo { id: senha; senha: true; width: 300; placeholderText: p.t("Senha da rede", "Network password"); onAccepted: p.conectar(r.modelData.nome, text); onVisibleChanged: if (visible) forceActiveFocus() }
                        Botao { text: p.ocupado ? p.t("Conectando", "Connecting") : p.t("Conectar", "Connect"); enabled: !p.ocupado && senha.text.length > 7; onClicked: p.conectar(r.modelData.nome, senha.text) }
                    }
                }
            }
        }
        Texto { visible: p.erro; text: p.erro; color: Cores.aviso; leftPadding: 4 }
        Texto { text: p.ligado ? p.t("Com internet, você também escolhe", "With internet, you can also choose") : p.t("Sem internet, a instalação é a básica", "Without internet, you get the basic installation"); color: Cores.apagado; forte: true; leftPadding: 4 }
        Cartao {
            visible: p.ligado
            width: parent.width
            height: escolhas.height + 8
            Column {
                id: escolhas
                y: 4
                width: parent.width
                Linha { icone: "refresh-cw"; titulo: p.t("Atualizar o sistema agora", "Update the system now"); detalhe: p.t("A instalação demora mais, e você já começa em dia", "Installing takes longer, and you start up to date"); marcado: p.atualizar; onClicado: { p.atualizar = !p.atualizar; p.guardar() } }
                Linha {
                    visible: !!p.pc.nvidia
                    icone: "cpu"
                    titulo: p.t("Driver da NVIDIA", "NVIDIA driver")
                    detalhe: p.pc.seguro ? p.t("Precisa do Secure Boot desligado na placa-mãe. Dá para instalar depois", "Needs Secure Boot turned off in the firmware. You can install it later") : p.t("Experimental. Sem ele, a placa usa o driver aberto", "Experimental. Without it, the card uses the open driver")
                    enabled: !p.pc.seguro
                    opacity: enabled ? 1 : 0.6
                    marcado: p.nvidia
                    onClicado: { p.nvidia = !p.nvidia; p.guardar() }
                }
            }
        }
        Lista {
            visible: p.ligado && p.pc.ambientes.length > 0
            width: parent.width
            icone: "layout-dashboard"
            antes: p.t("Ambiente: ", "Desktop: ")
            model: [""].concat(p.pc.ambientes.map(function (a) { return a.id }))
            nome: function (x) { var a = p.pc.ambientes.filter(function (y) { return y.id === x })[0]; return a ? a.nome + p.t(", baixa ", ", downloads ") + Math.round(a.baixa / 1e6) + " MB" : p.t("Wind, já está no pendrive", "Wind, already on this drive") }
            onActivated: { p.ambiente = currentText; p.guardar() }
        }
        Texto { visible: p.ligado; text: p.t("Os programas extras aparecem na próxima tela. Vídeos e músicas já tocam: os codecs vêm no sistema.", "Extra apps are on the next screen. Video and music already play: the codecs come with the system."); width: parent.width; wrapMode: Text.WordWrap; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Normal; leftPadding: 4; lineHeight: 1.3 }
        Cartao {
            visible: !p.ligado
            width: parent.width
            height: c.height + 36
            Column {
                id: c
                x: 20
                y: 18
                width: parent.width - 40
                spacing: 13
                Row { spacing: 14; Icone { nome: "check" } Texto { text: p.t("A Wind e os aplicativos básicos, que já estão no pendrive", "Wind and the basic apps, already on this drive") } }
                Repeater {
                    model: [p.t("Aplicativos extras, como Steam e Discord", "Extra apps, like Steam and Discord"), p.t("Atualizações do sistema", "System updates")]
                    Row { required property string modelData; spacing: 14; Icone { nome: "clock"; cor: Cores.aviso } Texto { text: modelData + p.t(": depois, já no sistema instalado", ": later, on the installed system"); color: Cores.apagado } }
                }
            }
        }
    }
}
