import io.calamares.core 1.0
import QtQuick
import QtQuick.Controls.Basic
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
    property real livre: 0
    // Swap no disco, em GB. Zero é o padrão: só a memória comprimida.
    property int swap: 0
    property int swapManual: 0
    // O pedaço do disco escolhido em "Escolher onde instalar", e se quem está nele fica ou sai.
    property var lugar: null
    property bool divide: false
    readonly property real espaco: !d ? 0 : modo === "apagar" ? d.tamanho : modo === "lugar" ? (lugar ? (lugar.dev ? lugar.tamanho - (divide ? novo : 0) : livre) : 0) : modo !== "lado" ? 0 : lado.vazio ? livre : lado.espaco - novo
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
        : (discos.length > 1 ? "" : nome(d) + ". ") + (d.vazio ? t("Está vazio.", "It is empty.") : donos(d) ? t("Neste disco: ", "On this disk: ") + donos(d) + "." : d.windows ? t("O Windows está neste disco.", "Windows is on this disk.") : d.linux ? t("Há um Linux neste disco.", "There is a Linux on this disk.") : t("Há arquivos neste disco.", "There are files on this disk."))

    function gb(n) { return Math.round(n / 1e9) + " GB" }
    function nome(x) { return (x.modelo || t("Disco", "Disk")) + ", " + gb(x.tamanho) + (x.removivel ? t(" (externo)", " (external)") : "") }
    // Os sistemas que estão no disco, para não confundir dois discos do mesmo modelo.
    function donos(x) { return x.lugares.filter(function (l) { return l.tipo === "windows" || l.tipo === "linux" }).map(chamar).join(", ") }
    function trocar(i) {
        qual = i
        lugar = null
        montagem.limpar()
        escolher(d.lado.pode ? "lado" : "")
    }
    function escolher(m) {
        // Sem UEFI, só o particionador completo sabe o que fazer.
        if (m === "montar" && !(d && d.uefi)) m = "manual"
        modo = m
        // Em um disco vazio não há o que aproveitar.
        if (m === "montar" && d.vazio && !montagem.zerar) { montagem.zerar = true; montagem.aberto = montagem.mib }
        // Começa repartindo meio a meio o que está livre.
        if (m === "lado" && lado.pode && lado.vazio) livre = lado.espaco
        if (m === "lugar" && lugar && !lugar.dev) livre = lugar.tamanho
        if (m === "lado" && lado.pode && !lado.vazio) novo = Math.round((lado.menor + lado.maior) / 2)
        if (m === "lugar" && lugar && lugar.encolhe) novo = Math.round((lugar.encolhe.menor + lugar.encolhe.maior) / 2)
        guardar()
    }
    function pegar(x) { lugar = x; divide = !!x.encolhe; escolher("lugar") }
    function chamar(x) {
        return x.tipo === "windows" ? "Windows" : x.tipo === "linux" ? x.sistema : x.tipo === "vazio" ? t("Espaço livre", "Free space")
            : x.tipo === "efi" ? t("Partida (EFI)", "Startup (EFI)") : x.tipo === "recuperacao" ? t("Recuperação do Windows", "Windows recovery") : x.tipo === "reservada" ? t("Reservada do Windows", "Reserved by Windows")
            : x.tipo === "trancada" ? x.nome || t("Partição trancada", "Locked partition") : x.tipo === "conjunto" ? t("Parte de um conjunto de discos", "Part of a disk set") : x.tipo === "swap" ? "Swap"
            : x.nome || (x.tipo === "arquivos" ? t("Arquivos", "Files") : t("Partição sem formato", "Unformatted partition"))
    }
    function pintar(tipo) { return tipo === "windows" ? "#3f7be0" : tipo === "linux" ? "#d9803a" : "#3a3a40" }
    function curto(x) { return x.dev.replace("/dev/", "") }
    function guardar() {
        var e = ""
        if (d && modo && modo !== "manual" && (modo !== "lugar" || lugar) && (modo !== "montar" || montagem.pronto)) {
            e = { modo: modo, disco: d.dev, marca: d.marca, nome: nome(d), tamanho: d.tamanho, windows: d.windows, linux: d.linux, vazio: d.vazio, efi: d.efi }
            var mib = Math.floor(novo / 1048576) * 1048576
            if (modo === "montar") Object.assign(e, montagem.plano())
            else if (modo === "lado") {
                e.inicio = lado.inicio
                e.fica = lado.vazio ? livre : lado.espaco
                if (lado.vazio) { e.livre = livre; e.sobra = lado.espaco - livre }
                if (!lado.vazio) { e.particao = lado.particao; e.novo = mib; e.antes = lado.espaco; e.fica = lado.espaco - mib; e.dono = lado.dono }
            } else if (modo === "lugar") {
                e.inicio = lugar.inicio
                e.fica = lugar.dev ? lugar.tamanho : livre
                if (!lugar.dev) { e.livre = livre; e.sobra = lugar.tamanho - livre }
                if (lugar.dev) { e.particao = lugar.dev; e.dono = chamar(lugar); e.antes = lugar.tamanho }
                if (divide) { e.novo = mib; e.fica = lugar.tamanho - mib }
                else if (lugar.dev) { e.efi = lugar.efi_sai; e.apaga = chamar(lugar) + ", " + gb(lugar.tamanho) + " (" + curto(lugar) + ")" }
            }
            // O resumo diz pelo nome o que continua. As que só o computador usa ficam na conta.
            if (modo !== "apagar" && !e.zerar) {
                var fica = d.lugares.filter(function (x) { return x.tipo !== "vazio" && x.dev !== e.particao && !(modo === "montar" && (montagem.saem[x.dev] || montagem.usos[x.dev] || montagem.menores[x.dev])) })
                var com = fica.filter(function (x) { return ["windows", "linux", "arquivos", "trancada"].indexOf(x.tipo) >= 0 }).map(function (x) { return chamar(x) })
                var n = fica.length - com.length
                e.ficam = com.join(", ") + (n > 0 ? (com.length ? t(" e mais ", " and ") : "") + n + (n > 1 ? t(" pequenas", " small ones") : t(" pequena", " small one")) : "")
            }
            e.swap = modo === "montar" ? 0 : swap
            e = JSON.stringify(e)
        }
        Global.insert("windos_swap_manual", modo === "manual" ? swapManual : 0)
        Global.insert("windos_disco", e)
        Global.insert("windos_manual", modo === "manual")
        Global.insert("windos_trava", modo === "manual" || e ? "" : "disco")
    }
    onAberta: {
        guardar()
        if (lendo) Ajudante.pedir("/discos", null, function (r) { lendo = false; discos = r || []; if (discos.length) trocar(0); else guardar() })
    }

    Flickable {
        id: rolo
        anchors.fill: parent
        contentHeight: tudo.height + 8
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { x: rolo.width + 16 }
        // Leva à vista o que acabou de abrir, sem esconder o começo.
        function mostrar(item) { espera.item = item; espera.restart() }
        Timer {
            id: espera
            property Item item
            // Dá tempo de o que abriu ganhar a altura certa.
            interval: 60
            onTriggered: {
                tudo.forceLayout()
                var y = item.mapToItem(tudo, 0, 0).y, sobra = y + item.height + 14 - rolo.height
                if (sobra > rolo.contentY) { desce.to = Math.min(sobra, y - 14, rolo.contentHeight - rolo.height); desce.start() }
            }
        }
        NumberAnimation { id: desce; target: rolo; property: "contentY"; duration: 160; easing.type: Easing.OutCubic }
    Column {
        id: tudo
        width: rolo.width
        spacing: 14
        Lista {
            visible: p.discos.length > 1
            width: parent.width
            icone: "hard-drive"
            model: p.discos.map(function (x) { return p.nome(x) + (p.donos(x) ? ", " + p.donos(x) : "") })
            onActivated: function (i) { p.trocar(i) }
        }
        Opcao {
            visible: p.mostraLado
            icone: "columns-2"
            pode: !!p.lado.pode
            escolhido: p.modo === "lado"
            titulo: p.lado.dono ? p.t("Instalar ao lado do ", "Install alongside ") + p.lado.dono : p.lado.pode && !p.d.windows ? p.t("Usar o espaço livre", "Use the free space") : p.d && p.d.windows ? p.t("Instalar ao lado do Windows", "Install alongside Windows") : p.t("Instalar ao lado do que já está aqui", "Install alongside what is here")
            texto: p.lado.motivo === "bitlocker" ? p.t("Ele está trancado com BitLocker. Desligue o BitLocker no Windows antes.", "It is locked with BitLocker. Turn BitLocker off in Windows first.")
                : p.lado.motivo === "hibernado" ? p.t("Ele não foi desligado por completo. Entre nele, segure Shift ao desligar e volte.", "It was not fully shut down. Start it, hold Shift while shutting down and come back.")
                : p.lado.motivo === "cheio" ? p.t("O disco está quase cheio. Libere pelo menos 40 GB nele antes.", "The disk is almost full. Free at least 40 GB in it first.")
                : p.lado.motivo === "modo" ? p.t("O pendrive ligou no modo antigo. Reinicie e, no menu da placa-mãe, escolha o pendrive com UEFI no nome.", "The USB drive started in legacy mode. Restart and, in the boot menu, choose the USB drive with UEFI in its name.")
                : p.lado.motivo === "antigo" ? p.t("O formato deste disco é antigo: use Particionar à mão.", "This disk uses an old format: use Partition by hand.")
                : p.t("O que já está no disco fica. Você escolhe o sistema ao ligar.", "What is already on the disk stays. You pick the system at startup.")
            onEscolher: if (p.modo !== "lado") p.escolher("lado")
            Column {
                width: parent.width
                spacing: 14
                Divisor { visible: !!p.lado.pode && !p.lado.vazio; width: parent.width; dono: p.lado.dono || ""; cor: p.pintar(p.lado.dono === "Windows" ? "windows" : "linux"); espaco: p.lado.espaco || 1; menor: p.lado.menor || 0; maior: p.lado.maior || 0; novo: p.novo; onMudou: function (n) { p.novo = n; p.guardar() } }
                TamanhoLivre {
                    visible: !!p.lado.pode && !!p.lado.vazio
                    width: parent.width
                    total: p.lado.espaco || 0
                    valor: p.livre
                    en: p.en
                    onMudou: function (n) { p.livre = n; p.guardar() }
                }
                Row {
                    width: parent.width
                    spacing: 16
                    Icone { nome: "triangle-alert"; width: 20; cor: Cores.aviso }
                    Texto { width: parent.width - 36; wrapMode: Text.WordWrap; font.pixelSize: 13; lineHeight: 1.3
                        text: p.d && p.d.windows ? p.t("Antes: faça uma cópia do que importa e desligue o Windows por completo.", "First: back up what matters and shut Windows down completely.") : p.t("Antes: faça uma cópia do que importa.", "First: back up what matters.") }
                }
            }
        }
        Opcao {
            id: escolha
            visible: !!p.d && p.d.lugares.length > 0
            pode: !!p.d && p.d.lugares.some(function (x) { return x.pode })
            icone: "mouse-pointer-click"
            escolhido: p.modo === "lugar"
            titulo: p.t("Escolher onde instalar", "Choose where to install")
            texto: pode ? p.t("Em uma partição ou em um espaço livre. O resto do disco fica como está.", "In one partition or in free space. The rest of the disk stays as it is.")
                : p.t("Nenhuma partição ou espaço livre deste disco tem os 25 GB necessários, ou o Windows não foi desligado por completo.", "No partition or free space on this disk has the 25 GB needed, or Windows was not fully shut down.")
            onEscolher: if (p.modo !== "lugar") { p.escolher("lugar"); rolo.mostrar(escolha) }
            Column {
                width: parent.width
                spacing: 12
                Mapa {
                    width: parent.width
                    todos: p.d ? p.d.lugares : []
                    nome: p.chamar
                    cor: function (x) { return p.pintar(x.tipo) }
                    escolhido: p.lugar ? p.lugar.inicio : -1
                    onPegar: function (x) { p.pegar(x) }
                }
                Column {
                    width: parent.width
                    spacing: 6
                    Repeater {
                        // As que não servem por serem pequenas ficam só no mapa e na linha de baixo.
                        model: p.d ? p.d.lugares.filter(function (x) { return x.motivo !== "pequena" && x.tamanho >= 25e9 }) : []
                        Rectangle {
                            id: linha
                            required property var modelData
                            readonly property bool meu: !!p.lugar && p.lugar.inicio === modelData.inicio
                            width: parent.width
                            height: cabeca.height + (corpo.visible ? corpo.height + 16 : 0)
                            radius: 14
                            color: Cores.alto
                            opacity: modelData.pode ? 1 : 0.55
                            Linha {
                                id: cabeca
                                enabled: linha.modelData.pode
                                um: true
                                marcavel: linha.modelData.pode
                                marcado: linha.meu
                                icone: linha.modelData.tipo === "vazio" ? "plus" : linha.modelData.tipo === "trancada" ? "lock" : linha.modelData.tipo === "arquivos" ? "folder" : "hard-drive"
                                titulo: p.chamar(linha.modelData)
                                detalhe: p.gb(linha.modelData.tamanho) + (!linha.modelData.ocupado ? "" : linha.modelData.ocupado < 1e9 ? p.t(", menos de 1 GB em uso", ", under 1 GB used") : p.t(", " + p.gb(linha.modelData.ocupado) + " em uso", ", " + p.gb(linha.modelData.ocupado) + " used")) + (linha.modelData.dev ? ", " + p.curto(linha.modelData) : "")
                                    + (linha.modelData.motivo === "hibernado" ? p.t(". Desligue o Windows por completo antes", ". Shut Windows down completely first") : linha.modelData.motivo === "presa" ? p.t(". Não pode ser usada", ". Cannot be used") : "")
                                onClicado: if (!linha.meu) { p.pegar(linha.modelData); rolo.mostrar(linha) }
                            }
                            Column {
                                id: corpo
                                visible: linha.meu
                                x: 16
                                y: cabeca.height
                                width: parent.width - 32
                                spacing: 12
                                Row {
                                    visible: !!linha.modelData.encolhe
                                    spacing: 8
                                    Botao { fundo: Cores.botao; implicitHeight: 34; leftPadding: 16; rightPadding: 16; text: p.t("Dividir", "Share it"); principal: p.divide; onClicked: { p.divide = true; p.guardar() } }
                                    Botao { fundo: Cores.botao; implicitHeight: 34; leftPadding: 16; rightPadding: 16; text: p.t("Apagar e usar tudo", "Erase it and use it all"); principal: !p.divide; onClicked: { p.divide = false; p.guardar() } }
                                }
                                Divisor { visible: p.divide && !!linha.modelData.encolhe; width: parent.width; dono: p.chamar(linha.modelData); cor: p.pintar(linha.modelData.tipo); espaco: linha.modelData.tamanho; menor: linha.modelData.encolhe ? linha.modelData.encolhe.menor : 0; maior: linha.modelData.encolhe ? linha.modelData.encolhe.maior : 0; novo: p.novo; onMudou: function (n) { p.novo = n; p.guardar() } }
                                TamanhoLivre {
                                    visible: !linha.modelData.dev
                                    width: parent.width
                                    total: linha.modelData.tamanho
                                    valor: p.livre
                                    en: p.en
                                    onMudou: function (n) { p.livre = n; p.guardar() }
                                }
                                Row {
                                    width: parent.width
                                    spacing: 12
                                    readonly property bool apaga: !!linha.modelData.dev && !p.divide
                                    Icone { nome: parent.apaga ? "triangle-alert" : "shield-check"; width: 18; cor: parent.apaga ? Cores.aviso : Cores.apagado }
                                    Texto { width: parent.width - 30; wrapMode: Text.WordWrap; elide: Text.ElideNone; font.pixelSize: 13; lineHeight: 1.3; color: parent.apaga ? Cores.texto : Cores.apagado
                                        text: !linha.modelData.dev ? p.t("Nada é apagado.", "Nothing is erased.")
                                            : p.divide ? p.t("Nada é apagado. Faça uma cópia do que importa antes: mexer no tamanho sempre tem um risco.", "Nothing is erased. Back up what matters first: resizing always carries some risk.")
                                            : p.t("Apaga ", "Erases ") + p.chamar(linha.modelData) + p.t(" e todos os arquivos desta partição.", " and every file in this partition.") }
                                }
                            }
                        }
                    }
                }
                Texto {
                    width: parent.width
                    readonly property int pequenas: p.d ? p.d.lugares.filter(function (x) { return x.tipo !== "vazio" && x.tamanho < 25e9 }).length : 0
                    visible: pequenas > 0 || !!p.d && p.d.bitlocker
                    wrapMode: Text.WordWrap; elide: Text.ElideNone; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Light; lineHeight: 1.3
                    text: (pequenas > 1 ? p.t("Outras " + pequenas + " partições são pequenas e ficam como estão. ", pequenas + " other partitions are small and stay as they are. ") : pequenas ? p.t("Outra partição é pequena e fica como está. ", "One other partition is small and stays as it is. ") : "")
                        + (p.d && p.d.bitlocker ? p.t("Tenha à mão a chave de recuperação do BitLocker: o Windows pode pedir por ela.", "Keep the BitLocker recovery key at hand: Windows may ask for it.") : "")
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
                : p.d.vazio ? p.t("Nenhuma partição reconhecida. Apaga todo o conteúdo deste disco.", "No recognized partition. Erases all contents of this disk.")
                : p.d.windows ? p.t("Apaga o Windows e todos os arquivos deste disco.", "Erases Windows and every file on this disk.") : p.t("Apaga todos os arquivos deste disco.", "Erases every file on this disk.")
            onEscolher: p.escolher("apagar")
            Row {
                visible: !!p.d && p.d.cabe
                width: parent.width
                spacing: 16
                Icone { nome: "triangle-alert"; width: 20; cor: Cores.aviso }
                Texto { width: parent.width - 36; wrapMode: Text.WordWrap; font.pixelSize: 13; lineHeight: 1.3
                    text: p.t("O Trazer arquivos só funciona com o disco antigo intacto. Depois de apagar, só dá para recuperar de uma cópia sua em outro lugar.", "Bring files over only works with the old disk intact. After erasing, you can only recover from a copy you kept somewhere else.") }
            }
        }
        Opcao {
            id: mao
            visible: !p.lendo
            icone: "sliders-horizontal"
            escolhido: p.modo === "montar" || p.modo === "manual"
            titulo: p.t("Particionar à mão", "Partition by hand")
            texto: p.t("Para quem quer criar e definir cada partição.", "For people who want to create and set every partition.")
            onEscolher: if (!escolhido) { p.escolher("montar"); rolo.mostrar(mao) }
            Column {
                width: parent.width
                spacing: 14
                Montagem {
                    id: montagem
                    visible: p.modo === "montar"
                    width: parent.width
                    tela: p
                    d: p.d
                    en: p.en
                    onMudou: p.guardar()
                    onAbriu: function (item) { rolo.mostrar(item) }
                }
                Linha {
                    width: parent.width
                    visible: !!p.d && p.d.uefi
                    icone: "wrench"
                    titulo: p.t("Usar o particionador completo", "Use the full partition tool")
                    detalhe: p.t("Para LVM, RAID e outros formatos. Ele abre ao continuar.", "For LVM, RAID and other formats. It opens when you continue.")
                    marcado: p.modo === "manual"
                    onClicado: p.escolher(p.modo === "manual" ? "montar" : "manual")
                }
                Column {
                    visible: p.modo === "manual"
                    width: parent.width
                    spacing: 8
                    Texto {
                        width: parent.width
                        text: p.t("Arquivo de swap (opcional)", "Swap file (optional)")
                        forte: true
                    }
                    Row {
                        spacing: 6
                        Repeater {
                            model: [0, 2, 4, 8, 16, 32]
                            Botao {
                                required property int modelData
                                implicitHeight: 34
                                leftPadding: 12; rightPadding: 12
                                text: modelData ? modelData + " GB" : p.t("Nenhum", "None")
                                principal: p.swapManual === modelData
                                onClicked: { p.swapManual = modelData; p.guardar() }
                            }
                        }
                    }
                    Texto {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        font.pixelSize: 13
                        color: Cores.apagado
                        text: p.t("O arquivo só será criado se houver espaço suficiente na partição raiz escolhida a seguir.", "The file will only be created if the root partition chosen next has enough space.")
                    }
                }
            }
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
}
