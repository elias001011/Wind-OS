import io.calamares.core 1.0
import QtQuick
import QtQuick.Controls.Basic
import "."
import "ajudante.js" as Ajudante

// Um ponto de partida, "Essencial" ou "Completa", e depois cada aplicativo se marca e desmarca à mão.
Pagina {
    id: p
    titulo: t("Aplicativos", "Apps")
    detalhe: t("Escolha um ponto de partida e marque ou desmarque o que quiser. O ponto colorido diz de onde cada um vem.", "Pick a starting point, then tick or untick anything. The dot shows where each app comes from.")
    property var apps: []
    property var marcados: ({})
    property bool comRede: false
    onAberta: { comRede = Global.value("windos_rede") === "sim"; if (apps.length) guardar(marcados) }
    readonly property var basicos: apps.filter(function (a) { return !a.offline && !a.rede })
    readonly property var mais: apps.filter(function (a) { return a.offline })
    readonly property var daRede: comRede ? apps.filter(function (a) { return a.rede }) : []
    readonly property var programacao: daRede.filter(function (a) { return a.grupo === "programacao" })
    readonly property var outrosDaRede: daRede.filter(function (a) { return a.grupo !== "programacao" })
    readonly property var todos: basicos.concat(mais, daRede)
    // Quem vem da página do próprio projeto não passa pela página Atualizações.
    readonly property string sozinhos: {
        var n = todos.filter(function (a) { return marcados[a.id] && a.origem.projeto }).map(function (a) { return deIdioma(a.nome) })
        return !n.length ? "" : n.length === 1 ? t(n[0] + " se atualiza por conta própria. Os outros, em Configurações, Atualizações.", n[0] + " updates itself. The others update in Settings, Updates.")
            : t(n.join(" e ") + " se atualizam por conta própria. Os outros, em Configurações, Atualizações.", n.join(" and ") + " update themselves. The others update in Settings, Updates.")
    }
    readonly property bool tamanhoIncerto: todos.some(function (a) { return marcados[a.id] && a.origem.ocupa == null })
    readonly property string perfil: igual(false) ? "essencial" : igual(true) ? "completa" : ""
    function deIdioma(x) { return typeof x === "string" ? x : en ? x.en : x.pt }
    function tamanho(n) { return (n >= 1e9 ? (n / 1e9).toFixed(1) + " GB" : Math.max(1, Math.round(n / 1e6)) + " MB").replace(".", en ? "." : ",") }
    function soma(lista) { return lista.reduce(function (s, a) { return s + (marcados[a.id] ? (a.origem.ocupa || 0) : 0) }, 0) }
    function quantos(lista) { return lista.filter(function (a) { return marcados[a.id] }).length }
    // Os da internet se marcam à parte: o ponto de partida não mexe neles.
    function noPerfil(a, completa) { return a.rede ? !!marcados[a.id] : !a.offline || (completa && a.completa) }
    function igual(completa) { return apps.length > 0 && apps.every(function (a) { return !!marcados[a.id] === noPerfil(a, completa) }) }
    function guardar(m) {
        marcados = m
        // Texto, e não lista: uma lista do QML não chega ao Python nem às outras telas.
        Global.insert("windos_fora", basicos.filter(function (a) { return !m[a.id] }).map(function (a) { return a.id }).join(" "))
        Global.insert("windos_mais", mais.filter(function (a) { return m[a.id] }).map(function (a) { return a.id }).join(" "))
        Global.insert("windos_online", daRede.filter(function (a) { return m[a.id] }).map(function (a) { return a.id + ":" + a.origem.tipo }).join(" "))
        Global.insert("windos_quantos", quantos(basicos) + " " + quantos(mais) + " " + quantos(daRede))
    }
    function usar(completa) { var m = {}; apps.forEach(function (a) { m[a.id] = noPerfil(a, completa) }); guardar(m) }
    function trocar(nome) { var m = Object.assign({}, marcados); m[nome] = !m[nome]; guardar(m) }
    Component.onCompleted: Ajudante.pedir("/aplicativos", null, function (r) {
        if (!r) return
        apps = r
        usar(false)
        Ajudante.pedir("/estado", null, function (e) {
            if (!e || !e.windos_quantos) return
            var fora = (e.windos_fora || "").split(" "), com = (e.windos_mais || "").split(" "), rede = (e.windos_online || "").split(" "), m = {}
            comRede = e.windos_rede === "sim"
            apps.forEach(function (a) { m[a.id] = a.rede ? rede.indexOf(a.id + ":" + a.origem.tipo) >= 0 : a.offline ? com.indexOf(a.id) >= 0 : fora.indexOf(a.id) < 0 })
            guardar(m)
        })
    })

    component Perfil: Cartao {
        id: f
        property string nome
        property string explica
        property bool completa: false
        width: (p.corpo.width - 14) / 2
        height: 62
        escolhido: p.perfil === (completa ? "completa" : "essencial")
        activeFocusOnTab: true
        Keys.onSpacePressed: p.usar(completa)
        Keys.onReturnPressed: p.usar(completa)
        Keys.onEnterPressed: p.usar(completa)
        Column {
            x: 20
            anchors.verticalCenter: parent.verticalCenter
            spacing: 3
            Texto { text: f.nome; forte: true }
            Texto { text: f.explica; width: f.width - 70; color: Cores.apagado; font.pixelSize: 12; font.weight: Font.Light }
        }
        Rectangle { anchors.fill: parent; radius: parent.radius; color: "transparent"; border.width: f.activeFocus && !f.escolhido ? 2 : 0; border.color: Cores.apagado }
        Marca { um: true; marcado: f.escolhido; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: p.usar(f.completa) }
    }
    component Aplicativo: Cartao {
        id: a
        required property var modelData
        readonly property bool dentro: !!p.marcados[modelData.id]
        width: (p.corpo.width - 14) / 2
        height: 60
        activeFocusOnTab: true
        Keys.onSpacePressed: p.trocar(modelData.id)
        Keys.onReturnPressed: p.trocar(modelData.id)
        Keys.onEnterPressed: p.trocar(modelData.id)
        onActiveFocusChanged: if (activeFocus) rolo.mostrar(this)
        border.width: activeFocus ? 2 : 0
        border.color: Cores.apagado
        // O ícone de verdade, o mesmo do menu e da barra. Sem ícone, um neutro.
        Image { visible: !!a.modelData.icone; x: 16; anchors.verticalCenter: parent.verticalCenter; width: 38; height: 38; sourceSize: Qt.size(76, 76); smooth: true; mipmap: true; asynchronous: true; opacity: a.dentro ? 1 : 0.45; source: a.modelData.icone ? "file://" + a.modelData.icone : "" }
        Icone { visible: !a.modelData.icone; x: 22; anchors.verticalCenter: parent.verticalCenter; width: 26; nome: "package"; cor: Cores.apagado }
        Column {
            x: 68
            anchors.verticalCenter: parent.verticalCenter
            spacing: 3
            Texto { text: p.deIdioma(a.modelData.nome); width: a.width - 122; opacity: a.dentro ? 1 : 0.6 }
            Row {
                spacing: 6
                Rectangle { width: 8; height: 8; radius: 4; color: Cores.doSelo(a.modelData.origem.tipo); anchors.verticalCenter: parent.verticalCenter }
                Texto { text: p.deIdioma(a.modelData.funcao); width: Math.min(implicitWidth, a.width - 196); color: Cores.apagado; font.pixelSize: 12; font.weight: Font.Light }
                Texto { text: a.modelData.origem.ocupa == null ? (a.modelData.origem.baixa ? p.tamanho(a.modelData.origem.baixa) + p.t(" (baixa)", " (download)") : "") : p.tamanho(a.modelData.origem.ocupa); color: Cores.apagado; opacity: 0.8; font.pixelSize: 12; font.weight: Font.Light }
            }
        }
        Marca { marcado: a.dentro; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: p.trocar(a.modelData.id) }
    }
    component Titulo: Item {
        property string texto
        width: p.corpo.width
        height: 26
        Texto { anchors.bottom: parent.bottom; text: parent.texto; color: Cores.apagado; forte: true; font.pixelSize: 13 }
    }

    Row {
        id: perfis
        spacing: 14
        visible: p.mais.length > 0
        height: visible ? 62 : 0
        Perfil { nome: p.t("Essencial", "Essential"); explica: p.t("O básico para usar o computador", "The basics to use the computer") }
        Perfil { nome: p.t("Completa", "Full"); completa: true; explica: p.t("Com LibreOffice, e-mail, música e ferramentas", "With LibreOffice, mail, music and tools") }
    }
    Flickable {
        id: rolo
        anchors { top: perfis.bottom; topMargin: 8; bottom: rodape.top; bottomMargin: 8; left: parent.left; right: parent.right }
        contentHeight: tudo.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: rolo.contentHeight > rolo.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff; parent: rolo.parent; anchors { top: rolo.top; bottom: rolo.bottom; left: rolo.right; leftMargin: 6 } }
        function mostrar(item) {
            var y = item.mapToItem(tudo, 0, 0).y
            if (y < contentY) contentY = y
            else if (y + item.height > contentY + height) contentY = y + item.height - height
        }
        Column {
            id: tudo
            spacing: 10
            Titulo { texto: p.t("Básicos", "Basics") }
            Grid { columns: 2; columnSpacing: 14; rowSpacing: 10; Repeater { model: p.basicos; Aplicativo {} } }
            Titulo { visible: p.mais.length > 0; texto: p.t("Mais programas, sem precisar de internet", "More apps, no internet needed") }
            Grid { columns: 2; columnSpacing: 14; rowSpacing: 10; Repeater { model: p.mais; Aplicativo {} } }
            Titulo { visible: p.outrosDaRede.length > 0; texto: p.t("Da internet, baixados na instalação", "From the internet, downloaded while installing") }
            Grid { columns: 2; columnSpacing: 14; rowSpacing: 10; Repeater { model: p.outrosDaRede; Aplicativo {} } }
            Titulo { visible: p.programacao.length > 0; texto: p.t("Programação", "Development") }
            Grid { columns: 2; columnSpacing: 14; rowSpacing: 10; Repeater { model: p.programacao; Aplicativo {} } }
            Texto { visible: !!text; text: p.sozinhos; width: p.corpo.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; topPadding: 4; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Light; lineHeight: 1.3 }
            Item { width: 1; height: 2 }
        }
    }
    Row {
        id: rodape
        anchors { bottom: parent.bottom; left: parent.left }
        spacing: 18
        Texto { text: p.t(p.quantos(p.todos) + " de " + p.todos.length + " marcados, " + p.tamanho(p.soma(p.todos)), p.quantos(p.todos) + " of " + p.todos.length + " selected, " + p.tamanho(p.soma(p.todos))) + (p.tamanhoIncerto ? p.t(" + SDK", " + SDK") : ""); font.pixelSize: 13 }
        Repeater {
            model: [["debian", "Debian"], ["site", p.t("Site oficial", "Official site")]].concat(p.comRede ? [["flathub", "Flathub"]] : [])
            Row {
                required property var modelData
                spacing: 6
                Rectangle { width: 8; height: 8; radius: 4; color: Cores.doSelo(parent.modelData[0]); anchors.verticalCenter: parent.verticalCenter }
                Texto { text: parent.modelData[1]; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Light }
            }
        }
    }
}
