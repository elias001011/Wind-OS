import io.calamares.core 1.0
import QtQuick
import "."
import "ajudante.js" as Ajudante

// Onde instalar. Esta tela só escolhe: quem mexe no disco é o módulo windos-disco, depois do resumo.
Pagina {
    id: p
    property var discos: []
    property bool lendo: true
    property int qual: 0
    property string modo: ""
    property real novo: 0
    // Swap no disco, em GB. Zero é o padrão: só a memória comprimida.
    property int swap: 0
    readonly property real espaco: !d ? 0 : modo === "apagar" ? d.tamanho : modo !== "lado" ? 0 : lado.vazio ? lado.espaco : lado.espaco - novo
    readonly property var cabem: [2, 4, 8, 16, 32].filter(function (n) { return n * 1073741824 + ocupa + Math.max(5e9, Math.min(20e9, espaco / 10)) <= espaco })
    // O sistema com tudo marcado e a Recuperação. O resto é a folga que a Wind exige no disco.
    readonly property real ocupa: 16e9
    onCabemChanged: if (swap && cabem.indexOf(swap) < 0) { swap = cabem.length ? cabem[cabem.length - 1] : 0; guardar() }
    readonly property var d: discos.length ? discos[qual] : null
    readonly property var lado: d ? d.lado : ({})
    readonly property bool mostraLado: !!d && d.cabe && (lado.pode || !!lado.motivo && lado.motivo !== "outro")
    titulo: t("Disco", "Disk")
    detalhe: lendo ? t("Olhando os discos deste computador...", "Looking at the disks in this computer...")
        : !d ? t("Nenhum disco com espaço para o Wind OS foi encontrado.", "No disk with room for Wind OS was found.")
        : (discos.length > 1 ? "" : nome(d) + ". ") + (d.vazio ? t("Está vazio.", "It is empty.") : d.windows ? t("O Windows está neste disco.", "Windows is on this disk.") : d.linux ? t("Há um Linux neste disco.", "There is a Linux on this disk.") : t("Há arquivos neste disco.", "There are files on this disk."))

    function gb(n) { return Math.round(n / 1e9) + " GB" }
    function nome(x) { return (x.modelo || t("Disco", "Disk")) + ", " + gb(x.tamanho) + (x.removivel ? t(" (externo)", " (external)") : "") }
    function trocar(i) {
        qual = i
        modo = d.lado.pode ? "lado" : d.vazio && d.cabe ? "apagar" : ""
        // Começa repartindo meio a meio o que está livre no Windows.
        novo = d.lado.pode && !d.lado.vazio ? Math.round((d.lado.menor + d.lado.maior) / 2) : 0
        guardar()
    }
    function guardar() {
        var e = ""
        if (d && modo && modo !== "manual") {
            e = { modo: modo, disco: d.dev, marca: d.marca, nome: nome(d), tamanho: d.tamanho, windows: d.windows, linux: d.linux, vazio: d.vazio }
            if (modo === "lado" && lado.vazio) { e.inicio = lado.inicio; e.fica = lado.espaco }
            else if (modo === "lado") { e.particao = lado.particao; e.novo = Math.floor(novo / 1048576) * 1048576; e.antes = lado.espaco; e.fica = lado.espaco - e.novo }
            e.swap = swap
            e = JSON.stringify(e)
        }
        Global.insert("windos_disco", e)
        Global.insert("windos_manual", modo === "manual")
        Global.insert("windos_trava", modo ? "" : "disco")
    }
    onAberta: {
        guardar()
        if (lendo) Ajudante.pedir("/discos", null, function (r) { lendo = false; discos = r || []; if (discos.length) trocar(0); else guardar() })
    }

    Column {
        width: parent.width
        spacing: 14
        Lista {
            visible: p.discos.length > 1
            width: parent.width
            icone: "hard-drive"
            model: p.discos.map(function (x) { return p.nome(x) })
            onActivated: function (i) { p.trocar(i) }
        }
        Opcao {
            visible: p.mostraLado
            icone: "columns-2"
            pode: !!p.lado.pode
            escolhido: p.modo === "lado"
            titulo: p.d && p.d.windows ? p.t("Instalar ao lado do Windows", "Install alongside Windows") : p.t("Usar o espaço livre", "Use the free space")
            texto: p.lado.motivo === "bitlocker" ? p.t("Ele está trancado com BitLocker. Desligue o BitLocker no Windows antes.", "It is locked with BitLocker. Turn BitLocker off in Windows first.")
                : p.lado.motivo === "hibernado" ? p.t("Ele não foi desligado por completo. Entre nele, segure Shift ao desligar e volte.", "It was not fully shut down. Start it, hold Shift while shutting down and come back.")
                : p.lado.motivo === "cheio" ? p.t("O Windows ocupa quase todo o disco. Libere pelo menos 40 GB nele antes.", "Windows takes up almost the whole disk. Free at least 40 GB in it first.")
                : p.lado.motivo === "modo" ? p.t("O pendrive ligou no modo antigo. Reinicie e, no menu da placa-mãe, escolha o pendrive com UEFI no nome.", "The USB drive started in legacy mode. Restart and, in the boot menu, choose the USB drive with UEFI in its name.")
                : p.lado.motivo === "antigo" ? p.t("O formato deste disco é antigo: use Escolher as partições.", "This disk uses an old format: use Choose the partitions.")
                : p.t("O que já está no disco fica. Você escolhe o sistema ao ligar.", "What is already on the disk stays. You pick the system at startup.")
            onEscolher: { p.modo = "lado"; p.guardar() }
            Column {
                width: parent.width
                spacing: 14
                Rectangle {
                    id: barra
                    readonly property bool parte: !!p.lado.pode && !p.lado.vazio
                    readonly property real corte: parte ? width * p.novo / p.lado.espaco : 0
                    function por(x) { p.novo = Math.max(p.lado.menor, Math.min(p.lado.maior, x / width * p.lado.espaco)); p.guardar() }
                    visible: parte
                    width: parent.width
                    height: 42
                    radius: 12
                    color: "#f1f1f4"
                    activeFocusOnTab: true
                    Keys.onLeftPressed: por(corte - width * 1e9 / p.lado.espaco)
                    Keys.onRightPressed: por(corte + width * 1e9 / p.lado.espaco)
                    border.width: activeFocus ? 2 : 0
                    border.color: Cores.apagado
                    Rectangle { width: barra.corte; height: parent.height; radius: 12; topRightRadius: 0; bottomRightRadius: 0; color: "#3f7be0"
                        Texto { x: 16; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter; text: "Windows, " + p.gb(p.novo); forte: true; font.pixelSize: 13; color: "#ffffff" } }
                    Texto { x: barra.corte + 18; width: barra.width - x - 8; anchors.verticalCenter: parent.verticalCenter; text: "Wind OS, " + p.gb((p.lado.espaco || 0) - p.novo); forte: true; font.pixelSize: 13; color: Cores.noClaro }
                    Rectangle { x: barra.corte - 3; y: -6; width: 6; height: 54; radius: 3; color: "#8f909a" }
                    MouseArea { anchors.fill: parent; anchors.margins: -6; cursorShape: Qt.SplitHCursor; onPressed: function (m) { barra.por(m.x - 6) } onPositionChanged: function (m) { barra.por(m.x - 6) } }
                }
                Row {
                    spacing: 16
                    Icone { nome: "triangle-alert"; width: 20; cor: Cores.aviso }
                    Texto { width: barra.width - 36; wrapMode: Text.WordWrap; font.pixelSize: 13; lineHeight: 1.3
                        text: p.t("Antes: faça uma cópia do que importa e desligue o Windows por completo.", "First: back up what matters and shut Windows down completely.") }
                }
            }
        }
        Opcao {
            visible: !!p.d
            pode: !!p.d && p.d.cabe
            icone: "eraser"
            escolhido: p.modo === "apagar"
            titulo: p.d && p.d.vazio ? p.t("Usar o disco inteiro", "Use the whole disk") : p.t("Apagar tudo e instalar", "Erase everything and install")
            texto: !p.d ? "" : !p.d.cabe ? p.t("O Wind OS precisa de um disco de pelo menos 25 GB.", "Wind OS needs a disk of at least 25 GB.")
                : p.d.vazio ? p.t("Nada é perdido: este disco está vazio.", "Nothing is lost: this disk is empty.")
                : p.d.windows ? p.t("Apaga o Windows e todos os arquivos deste disco.", "Erases Windows and every file on this disk.") : p.t("Apaga todos os arquivos deste disco.", "Erases every file on this disk.")
            onEscolher: { p.modo = "apagar"; p.guardar() }
            Row {
                visible: !!p.d && p.d.cabe && !p.d.vazio
                width: parent.width
                spacing: 16
                Icone { nome: "triangle-alert"; width: 20; cor: Cores.aviso }
                Texto { width: parent.width - 36; wrapMode: Text.WordWrap; font.pixelSize: 13; lineHeight: 1.3
                    text: p.t("O Trazer arquivos só funciona com o disco antigo intacto. Depois de apagar, só dá para recuperar de uma cópia sua em outro lugar.", "Bring files over only works with the old disk intact. After erasing, you can only recover from a copy you kept somewhere else.") }
            }
        }
        Opcao {
            visible: !p.lendo
            icone: "sliders-horizontal"
            escolhido: p.modo === "manual"
            titulo: p.t("Escolher as partições", "Choose the partitions")
            texto: p.t("Para quem já sabe o que vai fazer.", "For people who already know what they are doing.")
            onEscolher: { p.modo = "manual"; p.guardar() }
        }
        Cartao {
            visible: p.cabem.length > 0
            width: parent.width
            height: reservar.height + (p.swap ? tamanhos.height + 18 : 0)
            Linha {
                id: reservar
                height: 72
                icone: "memory-stick"
                titulo: p.t("Reservar swap no disco", "Reserve swap on the disk")
                detalhe: p.t("Ajuda quando a memória enche.", "Helps when memory fills up.") + (Global.value("windos_ambiente") ? "" : p.t(" Dá para mudar depois nas configurações.", " You can change it later in the settings."))
                marcado: p.swap > 0
                onClicado: { p.swap = p.swap ? 0 : p.cabem.indexOf(8) < 0 ? p.cabem[p.cabem.length - 1] : 8; p.guardar() }
            }
            Row {
                id: tamanhos
                visible: p.swap > 0
                x: 56
                y: reservar.height
                spacing: 8
                Repeater {
                    model: p.cabem
                    Botao { required property int modelData; implicitHeight: 34; leftPadding: 16; rightPadding: 16; text: modelData + " GB"; principal: p.swap === modelData; onClicked: { p.swap = modelData; p.guardar() } }
                }
            }
        }
    }
}
