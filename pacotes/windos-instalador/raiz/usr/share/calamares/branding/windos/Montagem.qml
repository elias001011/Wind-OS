import QtQuick
import "."

// As partições montadas com botões: o que sai, o que diminui, o que é aproveitado e o que é criado. Aqui só se planeja; quem
// confere tudo de novo e mexe no disco é o disco.py, depois do resumo.
Column {
    id: m
    // A tela do disco, que sabe o nome e a cor de cada partição.
    property var tela
    property var d: null
    property bool en: false
    property bool zerar: false
    property var saem: ({})
    property var menores: ({})
    property var usos: ({})
    property var novas: []
    // O começo do pedaço aberto na lista.
    property real aberto: -1
    readonly property var pecas: montar(d, zerar, saem, menores, usos, novas)
    readonly property real mib: 1048576
    readonly property real minimoSistema: Math.ceil(25e9 / mib) * mib
    readonly property real minimoOutras: Math.ceil(1e9 / mib) * mib
    readonly property var sistema: novas.filter(function (n) { return n.uso === "/" })[0] || null
    readonly property bool pronto: !!sistema
    readonly property bool mexe: zerar || novas.length > 0 || Object.keys(saem).length + Object.keys(menores).length + Object.keys(usos).length > 0
    // Com um sistema suspenso no disco, só vale começar do zero.
    readonly property bool dorme: !!d && !!d.dormindo && !zerar
    // Só uma tabela do tipo de hoje pode ser aproveitada.
    readonly property bool presa: !!d && !!d.impede && !zerar
    signal mudou
    signal abriu(var item)
    // As que só o computador usa aparecem no mapa e na conta do fim, não na lista.
    readonly property var linhas: pecas.filter(function (x) { return x.pode })
    readonly property int fixas: pecas.filter(function (x) { return !x.pode && x.tipo !== "vazio" }).length
    readonly property var nada: ({ tipo: "", dev: "", inicio: -2, tamanho: 0, pode: false })
    function t(a, b) { return en ? b : a }
    function gb(n) { var x = Math.round(n / 1e8); return n < 1e9 ? Math.round(n / mib) + " MB" : (x / 10).toLocaleString(Qt.locale(en ? "en_US" : "pt_BR"), "f", x % 10 ? 1 : 0) + " GB" }
    function limpar() { zerar = false; saem = {}; menores = {}; usos = {}; novas = []; aberto = -1 }
    function avisar() { mudou() }
    function trocar(campo, chave, valor) {
        var novo = {}
        for (var k in m[campo]) novo[k] = m[campo][k]
        if (valor === undefined) delete novo[chave]; else novo[chave] = valor
        m[campo] = novo
    }
    function tem(uso) { return novas.some(function (n) { return n.uso === uso }) || Object.keys(usos).some(function (k) { return usos[k] === uso }) }
    function chamar(x) { return x.nova ? nomeUso(x.uso) : tela.chamar(x) }
    function nomeUso(u) { return u === "/" ? "Wind OS" : u === "/home" ? t("Pasta pessoal", "Home folder") : "Swap" }
    function pintar(x) { return x.uso ? "#5b8f6a" : tela.pintar(x.tipo) }

    // O disco como vai ficar, na ordem: o que continua, o que é novo e o espaço livre, já juntando os que se encostam.
    function montar(d, zerar, saem, menores, usos, novas) {
        if (!d) return []
        var livres = [], lista = []
        if (zerar) livres.push([mib, (Math.floor(d.tamanho / mib) - 1) * mib])
        else d.lugares.forEach(function (x) {
            var fim = x.inicio + x.tamanho
            if (x.tipo === "vazio" || saem[x.dev]) livres.push([x.inicio, fim])
            else {
                var fica = menores[x.dev]
                var y = Object.assign({}, x, { tamanho: fica || x.tamanho, antes: x.tamanho, uso: usos[x.dev] || "", pode: !presaMesmo(x) })
                lista.push(y)
                if (fica) livres.push([x.inicio + fica, fim])
            }
        })
        livres.sort(function (a, b) { return a[0] - b[0] })
        var juntos = []
        livres.forEach(function (l) {
            var u = juntos[juntos.length - 1]
            if (u && l[0] - u[1] < mib) u[1] = Math.max(u[1], l[1]); else juntos.push([l[0], l[1]])
        })
        juntos.forEach(function (l) {
            var aqui = Math.ceil(l[0] / mib) * mib, fim = Math.floor(l[1] / mib) * mib
            novas.filter(function (n) { return n.inicio >= aqui && n.inicio < fim }).sort(function (a, b) { return a.inicio - b.inicio }).forEach(function (n) {
                if (n.inicio - aqui >= 100 * mib) lista.push(vazio(aqui, n.inicio - aqui))
                lista.push({ nova: true, inicio: n.inicio, tamanho: n.tamanho, uso: n.uso, fs: n.fs, tipo: "nova", pode: true, dev: "" })
                aqui = n.inicio + n.tamanho
            })
            if (fim - aqui >= 100 * mib) lista.push(vazio(aqui, fim - aqui))
        })
        return lista.sort(function (a, b) { return a.inicio - b.inicio })
    }
    function vazio(inicio, tamanho) { return { tipo: "vazio", dev: "", inicio: inicio, tamanho: tamanho, pode: tamanho >= minimoOutras } }
    function presaMesmo(x) { return ["efi", "reservada", "recuperacao", "conjunto"].indexOf(x.tipo) >= 0 }
    function casa(x) { return ["ext4", "ext3", "btrfs", "xfs", "f2fs"].indexOf(x.fs) >= 0 }
    function depois(x) {
        var i = pecas.findIndex(function (y) { return y.inicio === x.inicio }), y = pecas[i + 1]
        return y && y.tipo === "vazio" && y.inicio - (x.inicio + x.tamanho) < mib ? y.tamanho : 0
    }
    function criar(x, uso) {
        var tamanho = uso === "swap" ? Math.min(x.tamanho, Math.round(8e9 / mib) * mib) : x.tamanho
        novas = novas.concat([{ inicio: x.inicio, tamanho: tamanho, uso: uso, fs: uso === "swap" ? "swap" : "btrfs" }])
        aberto = x.inicio
        avisar()
    }
    function mudar(x, campo, valor) {
        novas = novas.map(function (n) { if (n.inicio !== x.inicio) return n; var y = Object.assign({}, n); y[campo] = valor; return y })
        avisar()
    }
    function tirar(x) { novas = novas.filter(function (n) { return n.inicio !== x.inicio }); aberto = x.inicio; avisar() }
    // Mudar de ideia sobre uma partição derruba o que foi criado no lugar dela.
    function largar(x) { novas = novas.filter(function (n) { return n.inicio + n.tamanho <= x.inicio || n.inicio >= x.inicio + (x.antes || x.tamanho) }) }
    function fazer(x, oque) {
        largar(x)
        trocar("saem", x.dev, oque === "apagar" ? true : undefined)
        trocar("menores", x.dev, oque === "diminuir" ? Math.round((x.encolhe.menor + x.encolhe.maior) / 2 / mib) * mib : undefined)
        trocar("usos", x.dev, oque === "/home" || oque === "swap" ? oque : undefined)
        var aqui = pecas.filter(function (y) { return y.inicio <= x.inicio && x.inicio < y.inicio + y.tamanho })[0]
        aberto = aqui ? aqui.inicio : -1
        avisar()
    }
    function voltar(dev) {
        var x = d.lugares.filter(function (y) { return y.dev === dev })[0]
        fazer(x, "")
    }
    // O plano que o disco.py lê, e as linhas que o resumo mostra.
    function plano() {
        var apagadas = Object.keys(saem), de = function (dev) { return d.lugares.filter(function (x) { return x.dev === dev })[0] }
        var dito = function (x) { return tela.chamar(x) + ", " + gb(x.tamanho) + " (" + tela.curto(x) + ")" }
        var efi = zerar ? "" : apagadas.map(function (k) { return de(k).efi_sai }).filter(function (x) { return x })[0] || d.efi
        var linhas = []
        Object.keys(menores).forEach(function (k) { linhas.push({ icone: "minimize-2", rotulo: tela.chamar(de(k)) + t(" fica menor", " gets smaller"), valor: t("De ", "From ") + gb(de(k).tamanho) + t(" para ", " to ") + gb(menores[k]) }) })
        novas.slice().sort(function (a, b) { return a.inicio - b.inicio }).forEach(function (n) { linhas.push({ icone: "plus", rotulo: n.uso === "/" ? t("Espaço do Wind OS", "Room for Wind OS") : nomeUso(n.uso), valor: gb(n.tamanho) + (n.uso === "swap" ? "" : ", " + formato(n.fs)) }) })
        Object.keys(usos).forEach(function (k) { linhas.push({ icone: "shield-check", rotulo: nomeUso(usos[k]), valor: dito(de(k)) + (usos[k] === "/home" ? t(", com os arquivos dela", ", with its files") : "") }) })
        var sobra = pecas.filter(function (x) { return x.tipo === "vazio" }).reduce(function (a, x) { return a + x.tamanho }, 0)
        return {
            zerar: zerar, efi: efi, fica: sistema ? sistema.tamanho : 0, sobra: sobra > 1e9 ? sobra : 0, linhas: linhas,
            apaga: zerar ? (d.vazio ? "" : d.windows ? t("O Windows e todos os arquivos deste disco", "Windows and every file on this disk") : t("Tudo o que está neste disco", "Everything on this disk")) : apagadas.map(function (k) { return dito(de(k)) }).join(", "),
            diminuir: Object.keys(menores).map(function (k) { return { dev: k, novo: menores[k] } }),
            apagar: apagadas,
            usar: Object.keys(usos).map(function (k) { return { dev: k, uso: usos[k] } }),
            criar: novas.map(function (n) { return { inicio: n.inicio, tamanho: n.tamanho, uso: n.uso, fs: n.fs } })
        }
    }
    function formato(fs) { return fs === "btrfs" ? "Btrfs" : fs }
    spacing: 12

    component Curto: Botao { fundo: Cores.botao; implicitHeight: 34; leftPadding: 14; rightPadding: 14 }
    component Nota: Row {
        property string icone: "shield-check"
        property string texto
        property bool alerta: false
        width: parent ? parent.width : 0
        spacing: 12
        Icone { nome: parent.icone; width: 18; cor: parent.alerta ? Cores.aviso : Cores.apagado }
        Texto { width: parent.width - 30; wrapMode: Text.WordWrap; elide: Text.ElideNone; font.pixelSize: 13; lineHeight: 1.3; color: parent.alerta ? Cores.texto : Cores.apagado; text: parent.texto }
    }

    Mapa {
        visible: !m.presa
        width: parent.width
        todos: m.pecas
        nome: m.chamar
        cor: m.pintar
        escolhido: m.aberto
        onPegar: function (x) { m.aberto = x.inicio }
    }
    Nota {
        visible: m.dorme
        alerta: true
        icone: "triangle-alert"
        texto: m.t("Há um sistema que não foi desligado por completo neste disco. Entre nele, segure Shift ao desligar e volte, ou comece do zero.", "A system on this disk was not fully shut down. Start it, hold Shift while shutting down and come back, or start over.")
    }
    Nota {
        visible: m.presa && !!m.d && !m.d.vazio
        alerta: true
        icone: "triangle-alert"
        texto: m.t("As partições deste disco não podem ser aproveitadas aqui. Comece do zero ou use o particionador completo.", "The partitions on this disk cannot be reused here. Start over or use the full partition tool.")
    }
    Nota {
        visible: !m.pronto && !m.dorme && !m.presa
        icone: "info"
        texto: m.t("Abra um espaço livre e crie a partição do Wind OS. Para abrir espaço, diminua ou apague uma partição.", "Open a free space and create the Wind OS partition. To make room, shrink or delete a partition.")
    }
    Column {
        visible: !m.dorme && !m.presa
        width: parent.width
        spacing: 6
        Repeater {
            // Um número fixo de linhas: trocar a lista no meio do arraste de um tamanho soltaria a barra da mão da pessoa.
            model: m.d ? m.d.lugares.length * 2 + 6 : 0
            Rectangle {
                id: linha
                required property int index
                readonly property var x_: m.linhas[index] || m.nada
                visible: index < m.linhas.length
                readonly property bool aqui: m.aberto === x_.inicio
                width: parent ? parent.width : 0
                height: cabeca.height + (corpo.visible ? corpo.height + 16 : 0)
                radius: 14
                color: Cores.alto
                Linha {
                    id: cabeca
                    um: true
                    marcavel: false
                    icone: linha.x_.nova ? (linha.x_.uso === "/" ? "hard-drive" : linha.x_.uso === "swap" ? "memory-stick" : "folder") : linha.x_.tipo === "vazio" ? "plus" : linha.x_.tipo === "trancada" ? "lock" : linha.x_.tipo === "arquivos" ? "folder" : "hard-drive"
                    titulo: linha.x_.nova ? m.chamar(linha.x_) + m.t(" (nova)", " (new)") : linha.x_.uso ? m.nomeUso(linha.x_.uso) : m.chamar(linha.x_)
                    detalhe: m.gb(linha.x_.tamanho) + (linha.x_.nova ? (linha.x_.uso === "swap" ? "" : ", " + m.formato(linha.x_.fs))
                        : linha.x_.tipo === "vazio" ? m.t(". Crie uma partição aqui", ". Create a partition here")
                        : (linha.x_.ocupado > 1e9 && !linha.x_.uso ? m.t(", " + m.gb(linha.x_.ocupado) + " em uso", ", " + m.gb(linha.x_.ocupado) + " used") : "") + (linha.x_.dev ? ", " + m.tela.curto(linha.x_) : "") + (m.menores[linha.x_.dev] ? m.t(", antes ", ", was ") + m.gb(linha.x_.antes) : "") + (linha.x_.uso ? m.t(", com o que já está nela", ", with what is already in it") : ""))
                    onClicado: { m.aberto = linha.aqui ? -1 : linha.x_.inicio; if (linha.aqui) m.abriu(linha) }
                }
                Icone { nome: "chevron-down"; rotation: linha.aqui ? 180 : 0; width: 18; cor: Cores.apagado; anchors { right: parent.right; rightMargin: 20 } y: (cabeca.height - height) / 2 }
                Column {
                    id: corpo
                    visible: linha.aqui
                    x: 16
                    y: cabeca.height
                    width: parent.width - 32
                    spacing: 12
                    // Um espaço livre: o que criar nele.
                    Row {
                        visible: linha.x_.tipo === "vazio"
                        spacing: 8
                        Curto { visible: !m.tem("/"); enabled: linha.x_.tamanho >= m.minimoSistema; principal: enabled; text: "Wind OS"; onClicked: m.criar(linha.x_, "/") }
                        Curto { visible: !m.tem("/home"); text: m.t("Pasta pessoal", "Home folder"); onClicked: m.criar(linha.x_, "/home") }
                        Curto { visible: !m.tem("swap"); text: "Swap"; onClicked: m.criar(linha.x_, "swap") }
                    }
                    Nota {
                        visible: linha.x_.tipo === "vazio" && !m.tem("/") && linha.x_.tamanho < m.minimoSistema
                        icone: "info"
                        texto: m.t("O Wind OS precisa de 25 GB seguidos.", "Wind OS needs 25 GB in one piece.")
                    }
                    // Uma partição nova: tamanho e formato.
                    TamanhoLivre {
                        visible: !!linha.x_.nova
                        width: parent.width
                        rotulo: m.t("Tamanho: ", "Size: ")
                        sobra: m.t("Livre depois dela: ", "Free after it: ")
                        minimo: linha.x_.uso === "/" ? m.minimoSistema : m.minimoOutras
                        total: linha.x_.nova ? Math.min(linha.x_.tamanho + m.depois(linha.x_), linha.x_.uso === "swap" ? 131072 * m.mib : Infinity) : 0
                        valor: linha.x_.nova ? linha.x_.tamanho : 0
                        en: m.en
                        onMudou: function (n) { m.mudar(linha.x_, "tamanho", n) }
                    }
                    Row {
                        visible: !!linha.x_.nova
                        spacing: 8
                        Curto { visible: linha.x_.uso !== "swap"; text: "Btrfs"; principal: linha.x_.fs === "btrfs"; onClicked: m.mudar(linha.x_, "fs", "btrfs") }
                        Curto { visible: linha.x_.uso !== "swap"; text: "ext4"; principal: linha.x_.fs === "ext4"; onClicked: m.mudar(linha.x_, "fs", "ext4") }
                        Curto { text: m.t("Tirar", "Remove"); onClicked: m.tirar(linha.x_) }
                    }
                    Nota {
                        visible: !!linha.x_.nova && linha.x_.uso === "/" && linha.x_.fs === "ext4"
                        icone: "info"
                        texto: m.t("As cópias do sistema para voltar atrás só existem em Btrfs.", "System copies to go back to only exist on Btrfs.")
                    }
                    // Uma partição que já existe: o que fazer com ela.
                    Flow {
                        visible: !linha.x_.nova && linha.x_.tipo !== "vazio"
                        width: parent.width
                        spacing: 8
                        Curto { text: m.t("Manter", "Keep"); principal: !m.menores[linha.x_.dev] && !linha.x_.uso; onClicked: m.fazer(linha.x_, "") }
                        Curto { visible: !!linha.x_.encolhe; text: m.t("Diminuir", "Make smaller"); principal: !!m.menores[linha.x_.dev]; onClicked: m.fazer(linha.x_, "diminuir") }
                        Curto { visible: m.casa(linha.x_) && linha.x_.tipo !== "linux" && (linha.x_.uso === "/home" || !m.tem("/home")); text: m.t("Usar como pasta pessoal", "Use as home folder"); principal: linha.x_.uso === "/home"; onClicked: m.fazer(linha.x_, "/home") }
                        Curto { visible: linha.x_.tipo === "swap" && (linha.x_.uso === "swap" || !m.tem("swap")); text: m.t("Usar como swap", "Use as swap"); principal: linha.x_.uso === "swap"; onClicked: m.fazer(linha.x_, "swap") }
                        Curto { text: m.t("Apagar", "Delete"); onClicked: m.fazer(linha.x_, "apagar") }
                    }
                    Divisor {
                        visible: !!m.menores[linha.x_.dev] && !!linha.x_.encolhe
                        width: parent.width
                        dono: m.chamar(linha.x_)
                        outro: m.t("Livre", "Free")
                        cor: m.tela.pintar(linha.x_.tipo)
                        espaco: linha.x_.antes || 1
                        menor: linha.x_.encolhe ? linha.x_.encolhe.menor : 0
                        maior: linha.x_.encolhe ? linha.x_.encolhe.maior : 0
                        novo: m.menores[linha.x_.dev] || 0
                        onMudou: function (n) { m.largar(linha.x_); m.trocar("menores", linha.x_.dev, Math.round(n / m.mib) * m.mib); m.avisar() }
                    }
                }
            }
        }
    }
    Texto {
        visible: m.fixas > 0 && !m.dorme
        width: parent.width
        wrapMode: Text.WordWrap; elide: Text.ElideNone; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Light; lineHeight: 1.3
        text: m.fixas > 1 ? m.t("Outras " + m.fixas + " partições são do próprio computador e ficam como estão.", m.fixas + " other partitions belong to the computer itself and stay as they are.") : m.t("Outra partição é do próprio computador e fica como está.", "One other partition belongs to the computer itself and stays as it is.")
    }
    // O que já saiu da lista ainda pode voltar.
    Repeater {
        model: m.zerar ? [] : Object.keys(m.saem)
        Row {
            required property string modelData
            width: m.width
            spacing: 12
            Icone { nome: "trash-2"; width: 18; cor: Cores.aviso; anchors.verticalCenter: parent.verticalCenter }
            Texto { width: parent.width - 30 - volta.width - 12; anchors.verticalCenter: parent.verticalCenter; font.pixelSize: 13
                text: { var x = m.d.lugares.filter(function (y) { return y.dev === parent.modelData })[0]; return x ? m.t("Será apagada: ", "Will be erased: ") + m.tela.chamar(x) + ", " + m.gb(x.tamanho) + " (" + m.tela.curto(x) + ")" : "" } }
            Curto { id: volta; text: m.t("Desfazer", "Undo"); onClicked: m.voltar(parent.modelData) }
        }
    }
    Nota {
        visible: m.zerar && !!m.d && !m.d.vazio
        alerta: true
        icone: "triangle-alert"
        texto: m.t("Tudo o que está neste disco será apagado.", "Everything on this disk will be erased.")
    }
    Nota {
        visible: m.pronto
        texto: !m.pronto || m.zerar || !m.plano().efi ? m.t("O Wind OS separa 512 MB do lugar dele para a partida (EFI). Nada muda até você confirmar no resumo.", "Wind OS sets aside 512 MB of its room for startup (EFI). Nothing changes until you confirm in the summary.") : m.t("A partida usa a partição EFI que já existe. Nada muda até você confirmar no resumo.", "Startup uses the EFI partition that already exists. Nothing changes until you confirm in the summary.")
    }
    Row {
        spacing: 8
        Curto { visible: !m.zerar && !!m.d && !m.d.vazio; text: m.t("Apagar todas e começar do zero", "Delete them all and start over"); onClicked: { m.limpar(); m.zerar = true; m.aberto = m.mib; m.avisar() } }
        Curto { visible: m.mexe && !(m.d && m.d.vazio); text: m.t("Desfazer tudo", "Undo everything"); onClicked: { m.limpar(); m.avisar() } }
    }
}
