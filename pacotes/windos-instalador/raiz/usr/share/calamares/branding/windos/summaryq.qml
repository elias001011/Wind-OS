import io.calamares.core 1.0
import QtQuick
import QtQuick.Controls.Basic
import "."

Pagina {
    id: p
    titulo: t("Resumo", "Summary")
    detalhe: t("Até aqui, nada mudou no computador.", "Nothing has changed on this computer so far.")
    property bool copia: false
    property bool aberto: false
    property var disco: null
    property string tecnico: ""
    property string conta: ""
    property string quantos: ""
    property string ambiente: "Wind"
    property string rede: ""
    property int swapManual: 0
    readonly property bool perde: !!disco && (disco.modo === "apagar" || !!disco.apaga)
    function onLeave() { Global.insert("windos_trava", "") }
    // O módulo do Calamares não avisa a página ao abrir e não lê configuração (por isso o nome
    // deste arquivo é o do módulo). Quem avisa é a lista de mudanças, refeita a cada entrada.
    Connections { target: config.summaryModel; function onModelReset() { Qt.callLater(p.juntar) } }
    function gb(n) { return Math.round(n / 1e9) + " GB" }
    function juntar() {
        en = Global.value("windos_idioma") === "en"
        copia = false
        aberto = false
        Global.insert("windos_trava", "copia")
        var e = Global.value("windos_disco")
        disco = e ? JSON.parse(e) : null
        swapManual = !disco ? Number(Global.value("windos_swap_manual") || 0) : 0
        if (disco) {
            tecnico = disco.modo === "montar" ? montada(disco) : disco.modo === "apagar" ? t("Nova tabela em ", "New table on ") + disco.disco + t(", partição EFI de 512 MB e Btrfs no resto.", ", 512 MB EFI partition and Btrfs on the rest.")
                : (disco.novo ? disco.particao + t(" passa de ", " goes from ") + Math.round(disco.antes / 1048576) + t(" para ", " to ") + Math.round(disco.novo / 1048576) + " MiB. " : disco.particao ? disco.particao + t(" sai, e o lugar dela é usado. ", " is removed, and its place is used. ") : "")
                  + t("Nova partição Btrfs de ", "New Btrfs partition of ") + Math.round(disco.fica / 1048576 - (disco.efi ? 0 : 512)) + " MiB, "
                  + (disco.efi ? t("com a partida na partição EFI que já existe, ", "using the existing EFI partition, ") + disco.efi : t("com uma partição EFI própria de 512 MiB, sem mexer nas outras", "with its own 512 MiB EFI partition, leaving the others alone")) + "."
        } else {
            // Partições escolhidas à mão: o texto é o do Calamares. O papel 256 é o texto de cada linha.
            var m = config.summaryModel
            tecnico = ""
            for (var i = 0; i < m.rowCount(); i++) {
                var s = String(m.data(m.index(i, 0), 256) || "")
                if (/dev\/|<strong>/.test(s) && s.length > tecnico.length) tecnico = s
            }
            aberto = true
        }
        conta = Global.value("username") + "@" + (Global.value("hostname") || "windos")
        var n = (Global.value("windos_quantos") || "0 0").split(" ")
        quantos = t(n[0] + " básicos", n[0] + " basic") + (n[1] > 0 ? t(", " + n[1] + " a mais", ", " + n[1] + " more") : "") + (n[2] > 0 ? t(", " + n[2] + " da internet", ", " + n[2] + " from the internet") : "")
        ambiente = ({ kde: "KDE Plasma", cinnamon: "Cinnamon", xfce: "Xfce", gnome: "GNOME" })[Global.value("windos_ambiente")] || "Wind"
        rede = [Global.value("windos_atualizar") ? t("versões mais recentes", "latest versions") : "", Global.value("windos_nvidia") ? t("driver da NVIDIA", "NVIDIA driver") : ""].filter(function (x) { return x }).join(t(" e ", " and "))
    }
    function montada(e) {
        var usos = { "/": "/", "/home": "/home", "swap": "swap" }
        return (e.zerar ? t("Nova tabela em ", "New table on ") + e.disco + ". " : "")
            + e.diminuir.map(function (x) { return x.dev + t(" passa para ", " goes to ") + Math.round(x.novo / 1048576) + " MiB. " }).join("")
            + e.apagar.map(function (x) { return x + t(" sai. ", " is removed. ") }).join("")
            + e.criar.map(function (x) { return t("Nova partição ", "New partition ") + usos[x.uso] + ": " + x.fs + ", " + Math.round(x.tamanho / 1048576 - (x.uso === "/" && !e.efi ? 512 : 0)) + " MiB. " }).join("")
            + e.usar.map(function (x) { return x.dev + t(" vira ", " becomes ") + usos[x.uso] + t(", sem formatar. ", ", without formatting. ") }).join("")
            + (e.efi ? t("Partida na partição EFI que já existe, ", "Startup on the existing EFI partition, ") + e.efi + "." : t("Partição EFI nova de 512 MiB.", "New 512 MiB EFI partition."))
    }
    component Dado: Item {
        property string icone
        property string rotulo
        property string valor
        property bool alerta: false
        width: parent ? parent.width : 0
        height: 39
        Icone { x: 20; width: 20; nome: parent.icone; cor: parent.alerta ? Cores.aviso : Cores.apagado; anchors.verticalCenter: parent.verticalCenter }
        Texto { id: rot; x: 56; text: parent.rotulo; anchors.verticalCenter: parent.verticalCenter }
        Texto { text: parent.valor; color: parent.alerta ? Cores.aviso : Cores.apagado; width: parent.width - rot.x - rot.implicitWidth - 40; horizontalAlignment: Text.AlignRight; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } }
    }
    Flickable {
        anchors { top: parent.top; left: parent.left; right: parent.right; bottom: pronto.top; bottomMargin: 14 }
        contentHeight: tudo.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        Column {
            id: tudo
            width: parent.width
            spacing: 14
            Cartao {
                width: parent.width
                height: escolhas.height + 8
                Column {
                    id: escolhas
                    y: 4
                    width: parent.width
                    Dado { icone: "layout-dashboard"; rotulo: p.t("Ambiente", "Desktop"); valor: p.ambiente }
                    Dado { icone: "layout-grid"; rotulo: p.t("Aplicativos", "Apps"); valor: p.quantos }
                    Dado { visible: !!p.rede; icone: "refresh-cw"; rotulo: p.t("Da internet", "From the internet"); valor: p.rede }
                    Dado { icone: "user"; rotulo: p.t("Conta", "Account"); valor: p.conta }
                }
            }
            Texto { text: p.t("O que muda no disco", "What changes on the disk"); color: Cores.apagado; forte: true }
            Cartao {
                width: parent.width
                height: mudancas.height + 8
                Column {
                    id: mudancas
                    y: 4
                    width: parent.width
                    Dado { visible: !!p.disco; icone: "hard-drive"; rotulo: p.t("Disco", "Disk"); valor: p.disco ? p.disco.nome : "" }
                    Dado { visible: p.perde || !!p.disco && !p.disco.novo; alerta: p.perde; icone: "trash-2"; rotulo: p.t("Será apagado", "Will be erased"); valor: !p.perde ? p.t("Nada", "Nothing") : p.disco && p.disco.apaga ? p.disco.apaga : p.disco && p.disco.windows ? p.t("O Windows e todos os arquivos deste disco", "Windows and every file on this disk") : p.t("Tudo o que está neste disco", "Everything on this disk") }
                    Dado { visible: !!p.disco && !!p.disco.novo; icone: "minimize-2"; rotulo: p.disco ? (p.disco.dono || "") + p.t(" fica menor", " gets smaller") : ""; valor: p.disco && p.disco.novo ? p.t("De " + p.gb(p.disco.antes) + " para " + p.gb(p.disco.novo), "From " + p.gb(p.disco.antes) + " to " + p.gb(p.disco.novo)) : "" }
                    Repeater {
                        model: p.disco && p.disco.linhas || []
                        Dado { required property var modelData; icone: modelData.icone; rotulo: modelData.rotulo; valor: modelData.valor }
                    }
                    Dado { visible: !!p.disco && !p.disco.linhas; icone: "plus"; rotulo: p.t("Espaço do Wind OS", "Room for Wind OS"); valor: p.disco ? p.gb(p.disco.modo === "apagar" ? p.disco.tamanho : p.disco.fica) : "" }
                    Dado { visible: !!p.disco && p.disco.sobra > 0; icone: "shield-check"; rotulo: p.t("Continua livre", "Remains unallocated"); valor: p.disco ? p.gb(p.disco.sobra) : "" }
                    Dado { visible: p.swapManual > 0; icone: "memory-stick"; rotulo: p.t("Arquivo de swap", "Swap file"); valor: p.swapManual + " GB" }
                    Dado { visible: !!p.disco && p.disco.swap > 0; icone: "memory-stick"; rotulo: p.t("Swap no disco", "Swap on the disk"); valor: p.disco ? p.disco.swap + " GB" : "" }
                    Dado { visible: !!p.disco && !!p.disco.ficam; icone: "shield-check"; rotulo: p.t("Continua como está", "Stays as it is"); valor: p.disco ? p.disco.ficam || "" : "" }
                    Item {
                        width: parent.width
                        height: 38
                        visible: !!p.disco
                        activeFocusOnTab: true
                        Keys.onSpacePressed: p.aberto = !p.aberto
                        Keys.onReturnPressed: p.aberto = !p.aberto
                        Keys.onEnterPressed: p.aberto = !p.aberto
                        Texto { id: det; x: 56; text: p.t("Detalhes técnicos", "Technical details"); color: parent.activeFocus ? Cores.texto : Cores.apagado; font.pixelSize: 13; anchors.verticalCenter: parent.verticalCenter }
                        Icone { nome: "chevron-down"; rotation: p.aberto ? 180 : 0; width: 16; cor: Cores.apagado; anchors { left: det.right; leftMargin: 6; verticalCenter: parent.verticalCenter } }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: p.aberto = !p.aberto }
                    }
                    Text { visible: p.aberto; x: p.disco ? 56 : 20; width: parent.width - x - 20; text: p.tecnico; textFormat: Text.StyledText; wrapMode: Text.WordWrap; color: Cores.apagado; font.family: Cores.letra; font.pixelSize: 13; lineHeight: 1.35; bottomPadding: 14; topPadding: p.disco ? 0 : 12 }
                }
            }
        }
    }
    Cartao {
        id: pronto
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 6 }
        height: 62
        Linha { height: 62; icone: "shield-check"; titulo: p.t("Tenho cópia dos meus arquivos importantes", "I have a backup of my important files"); marcado: p.copia; onClicado: { p.copia = !p.copia; Global.insert("windos_trava", p.copia ? "" : "copia") } }
    }
}
