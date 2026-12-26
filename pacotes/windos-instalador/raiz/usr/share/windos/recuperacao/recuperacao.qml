import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic
import "file:///usr/share/calamares/branding/windos"
import "file:///usr/share/calamares/branding/windos/ajudante.js" as Ajudante

// A Recuperação do Wind OS: a mesma no menu de ligar e no pendrive. Quem faz as coisas é o ajudante; aqui só as telas.
Window {
    id: j
    readonly property bool en: !Qt.locale().name.startsWith("pt")
    function t(pt, ingles) { return en ? ingles : pt }
    width: 860
    height: 640
    visible: false
    color: Cores.fundo
    title: t("Recuperação do Wind OS", "Wind OS recovery")

    property string tela: "procurando"   // procurando, nenhum, senha, inicio, copias, kernels, espaco, consertar, reinstalar, fazendo, fim
    property var sistemas: []
    property string sistema: ""
    property var dados: ({})
    property var tarefa: ({})
    property string aviso: ""
    property var volta: ({})

    function gb(n) { return (n >= 1e9 ? (n / 1e9).toFixed(1) + " GB" : Math.round(n / 1e6) + " MB").replace(".", en ? "." : ",") }
    function quando(id) { var p = id.split("_"), d = p[0].split("-"), h = p[1].split("-"); return en ? "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split(" ")[d[1] - 1] + " " + +d[2] + ", " + d[0] + ", " + h[0] + ":" + h[1] : d[2] + "/" + d[1] + "/" + d[0] + ", " + h[0] + ":" + h[1] }
    function procurar() { Ajudante.pedir("/rec/sistemas", null, function (r) { sistemas = r || []; sistema = sistemas.length ? sistemas[0].uuid : ""; tela = sistemas.length ? "senha" : "nenhum" }) }
    function olhar(depois) { Ajudante.pedir("/rec/olhar", null, function (r) { if (r) dados = r; tela = depois }) }
    readonly property string modo: dados.outro_modo === "uefi" ? t("O pendrive ligou no modo antigo, e este sistema usa o UEFI. Reinicie e, no menu da placa-mãe, escolha o pendrive com UEFI no nome.", "The USB drive started in legacy mode, and this system uses UEFI. Restart and, in the boot menu, choose the USB drive with UEFI in its name.")
        : t("O pendrive ligou em UEFI, e este sistema usa o modo antigo. Reinicie e, no menu da placa-mãe, escolha o pendrive sem UEFI no nome.", "The USB drive started in UEFI, and this system uses legacy mode. Restart and, in the boot menu, choose the USB drive without UEFI in its name.")
    function verReinstalar() { Ajudante.pedir("/rec/reinstalar-ver", null, function (r) { if (r) { volta = r; tela = "reinstalar" } }) }
    function fazer(caminho, d) {
        tarefa = ({})
        Ajudante.pedir(caminho, d, function (r) { if (r && r.certo) { tela = "fazendo"; relogio.start() } })
    }
    Component.onCompleted: {
        // O nome da janela para a barra achar o ícone; tem de vir antes de ela aparecer.
        Qt.application.domain = "recuperacao.windos"
        visibility = Qt.application.arguments.indexOf("--tela-cheia") >= 0 ? Window.FullScreen : Window.Windowed
        procurar()
    }
    Timer {
        id: relogio
        interval: 700
        repeat: true
        onTriggered: Ajudante.pedir("/rec/andamento", null, function (r) { if (!r) return; j.tarefa = r; if (!r.andando) { stop(); j.tela = "fim" } })
    }

    component Pilula: Botao { height: 42 }
    component Caminho: Cartao {
        id: c
        property string icone
        property string nome
        property string explica
        property bool alerta: false
        signal clicado
        width: (corpo.width - 12) / 2
        height: 96
        activeFocusOnTab: true
        Keys.onSpacePressed: clicado()
        Keys.onReturnPressed: clicado()
        border.width: activeFocus ? 2 : 0
        border.color: Cores.claro
        Rectangle { x: 20; anchors.verticalCenter: parent.verticalCenter; width: 44; height: 44; radius: 22; color: Cores.alto; Icone { anchors.centerIn: parent; width: 21; nome: c.icone; cor: c.alerta ? Cores.aviso : Cores.texto } }
        Column {
            x: 80
            width: parent.width - 100
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4
            Texto { text: c.nome; width: parent.width; forte: true }
            Texto { text: c.explica; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; color: c.alerta ? Cores.aviso : Cores.apagado; font.pixelSize: 13; font.weight: Font.Normal; lineHeight: 1.2 }
        }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { c.forceActiveFocus(); c.clicado() } }
    }
    component Fica: Item {
        property string icone
        property string nome
        property string explica
        width: parent.width
        height: 62
        Icone { x: 20; anchors.verticalCenter: parent.verticalCenter; width: 20; nome: parent.icone; cor: Cores.apagado }
        Column {
            x: 56; width: parent.width - 76; anchors.verticalCenter: parent.verticalCenter; spacing: 3
            Texto { text: nome; width: parent.width }
            Texto { text: explica; width: parent.width; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Normal }
        }
    }
    component Lista: Cartao {
        default property alias itens: col.data
        width: parent.width
        height: Math.min(col.height + 8, corpo.height - 150)
        Flickable { anchors { fill: parent; topMargin: 4; bottomMargin: 4 } contentHeight: col.height; clip: true; boundsBehavior: Flickable.StopAtBounds; ScrollBar.vertical: ScrollBar {} Column { id: col; width: parent.width } }
    }

    Item {
        id: corpo
        width: Math.min(parent.width - 80, 720)
        anchors { top: parent.top; topMargin: 44; bottom: rodape.top; bottomMargin: 20; horizontalCenter: parent.horizontalCenter }

        Column {
            width: parent.width
            spacing: 8
            Texto { width: parent.width; forte: true; font.pixelSize: 23
                text: ({ senha: j.t("Recuperação do Wind OS", "Wind OS recovery"), procurando: j.t("Recuperação do Wind OS", "Wind OS recovery"), nenhum: j.t("Nenhum Wind OS neste computador", "No Wind OS on this computer"),
                    inicio: j.t("O que você quer fazer?", "What would you like to do?"), copias: j.t("Voltar a uma cópia do sistema", "Go back to a copy of the system"), kernels: j.t("Escolher o kernel", "Choose the kernel"),
                    espaco: j.t("Liberar espaço", "Free up space"), consertar: j.t("Consertar o sistema", "Repair the system"), reinstalar: j.t("Reinstalar só o sistema", "Reinstall only the system"), fazendo: j.t("Um momento", "One moment"),
                    fim: j.tarefa.erro ? j.t("Não deu certo", "That did not work") : j.t("Pronto", "Done") })[j.tela] || "" }
            Texto { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; color: Cores.apagado; font.pixelSize: 14; font.weight: Font.Normal; lineHeight: 1.3
                text: ({ senha: j.t("Digite a senha de administrador do sistema instalado. Sem ela, nada é lido nem muda.", "Type the administrator password of the installed system. Without it, nothing is read or changed."),
                    procurando: j.t("Procurando o sistema instalado…", "Looking for the installed system…"),
                    nenhum: j.t("Não encontrei um Wind OS instalado nos discos deste computador.", "There is no installed Wind OS on the disks of this computer."),
                    inicio: j.t("Seus arquivos não são apagados por nenhuma destas opções.", "None of these options delete your files."),
                    copias: j.t("O sistema e os programas voltam ao que eram. Seus arquivos ficam como estão, e o sistema de agora vira uma cópia também.", "The system and apps go back to how they were. Your files stay as they are, and today's system becomes a copy too."),
                    kernels: j.t("O kernel é a peça que faz o computador ligar. O escolhido vale até chegar um mais novo.", "The kernel is the part that starts the computer. Your choice stays until a newer one arrives."),
                    espaco: j.t(j.gb(j.dados.livre || 0) + " livres de " + j.gb(j.dados.total || 0) + ". Marque o que pode sair.", j.gb(j.dados.livre || 0) + " free of " + j.gb(j.dados.total || 0) + ". Tick what can go."),
                    consertar: j.dados.outro_modo ? j.modo : j.t("Termina instalações que pararam no meio e refaz o que liga o computador. Pode levar alguns minutos.", "Finishes installs that stopped halfway and rebuilds what starts the computer. It may take a few minutes."),
                    reinstalar: !j.volta.motivo ? j.t("Um sistema novo entra no lugar deste, que fica guardado como cópia por 30 dias.", "A fresh system replaces this one, which is kept as a copy for 30 days.")
                        : j.volta.motivo === "espaco" ? j.t("Precisa de " + j.gb(j.volta.precisa) + " livres. Libere espaço antes.", "It needs " + j.gb(j.volta.precisa) + " free. Free up space first.")
                        : j.volta.motivo === "modo" ? j.modo
                        : j.volta.motivo === "separado" ? j.t("Este sistema foi instalado com as partições escolhidas à mão, e daqui não dá para reinstalar só ele.", "This system was installed with hand-picked partitions, so it cannot be reinstalled from here.")
                        : j.t("A imagem do sistema não está aqui. Ligue pelo pendrive do Wind OS.", "The system image is not here. Start from the Wind OS USB drive."),
                    fazendo: ({ copiar: j.t("Copiando o sistema novo. É a parte mais demorada.", "Copying the fresh system. This is the longest part."), levar: j.t("Levando contas, redes e aplicativos.", "Bringing accounts, networks and apps."), trocar: j.t("Pondo o sistema novo no lugar.", "Putting the fresh system in place."), voltar: j.t("Trocando o sistema pela cópia.", "Switching to the copy."), baixar: j.t("Baixando.", "Downloading."), kernel: j.t("Instalando o kernel.", "Installing the kernel."), limpar: j.t("Liberando espaço.", "Freeing up space."),
                        kernels: j.t("Tirando kernels antigos.", "Removing old kernels."), pacotes: j.t("Terminando as instalações.", "Finishing the installs."), initrd: j.t("Refazendo os arquivos de ligar.", "Rebuilding the startup files."), menu: j.t("Refazendo o menu de ligar.", "Rebuilding the start menu.") })[j.tarefa.passo] || "",
                    fim: j.tarefa.erro ? (j.tarefa.oque === "consertar" ? j.t("Se faltou algum pacote, ligue a internet e conserte de novo. Se não resolver, reinstale só o sistema: seus arquivos e aplicativos ficam.", "If a package was missing, connect to the internet and repair again. If that does not help, reinstall only the system: your files and apps stay.") : j.t("O que apareceu:", "What it said:")) : j.tarefa.pronto === "reinstalado" ? j.t("Reinicie para ligar com o sistema novo." + ((j.volta.voltam || []).length ? " Os aplicativos que faltam voltam sozinhos quando houver internet." : ""), "Restart to use the fresh system." + ((j.volta.voltam || []).length ? " The remaining apps come back by themselves once there is internet." : "")) : j.tarefa.pronto === "reiniciar" ? j.t("Reinicie para ligar com o sistema consertado.", "Restart to use the repaired system.") : j.t(j.gb(j.dados.livre || 0) + " livres agora.", j.gb(j.dados.livre || 0) + " free now.") })[j.tela] || "" }
            Item { width: 1; height: 14 }

            // A senha.
            Column {
                visible: j.tela === "senha"
                width: parent.width
                spacing: 14
                onVisibleChanged: if (visible) senha.forceActiveFocus()
                Lista {
                    visible: j.sistemas.length > 1
                    Repeater { model: j.sistemas; Linha { required property var modelData; um: true; icone: "hard-drive"; titulo: modelData.disco || "Wind OS"; detalhe: j.gb(modelData.tamanho); marcado: j.sistema === modelData.uuid; onClicado: j.sistema = modelData.uuid } }
                }
                Row {
                    spacing: 12
                    Campo { id: senha; width: 340; senha: true; placeholderText: j.t("Senha", "Password"); enabled: !entrar.esperando; onAccepted: entrar.clicked() }
                    Pilula {
                        id: entrar
                        property bool esperando: false
                        principal: true
                        height: 44
                        enabled: senha.text && !esperando
                        text: esperando ? j.t("Conferindo", "Checking") : j.t("Entrar", "Enter")
                        onClicked: {
                            esperando = true
                            Ajudante.pedir("/rec/entrar", { sistema: j.sistema, senha: senha.text }, function (r) {
                                entrar.esperando = false
                                senha.clear()
                                if (r && r.certo) { j.aviso = ""; j.olhar("inicio") }
                                else { j.aviso = r && r.espera ? j.t("Muitas senhas erradas. Tente de novo em " + r.espera + " segundos.", "Too many wrong passwords. Try again in " + r.espera + " seconds.") : j.t("Senha errada.", "Wrong password."); senha.forceActiveFocus() }
                            })
                        }
                    }
                }
                Texto { text: j.aviso; visible: !!text; color: Cores.aviso; font.pixelSize: 13 }
            }

            // O começo.
            Grid {
                visible: j.tela === "inicio"
                width: parent.width
                columns: 2
                spacing: 12
                Caminho { icone: "history"; nome: j.t("Voltar a uma cópia", "Go back to a copy"); explica: !j.dados.copias || !j.dados.copias.length ? j.t("Ainda não há cópias", "No copies yet") : j.t("De antes de uma atualização", "From before an update"); onClicado: j.tela = "copias" }
                Caminho { icone: "cpu"; nome: j.t("Trocar o kernel", "Change the kernel"); explica: j.t("Se o computador parou de ligar", "If the computer stopped starting"); onClicado: j.tela = "kernels" }
                Caminho { icone: "brush-cleaning"; alerta: !!j.dados.cheio; nome: j.t("Liberar espaço", "Free up space"); explica: j.dados.cheio ? j.t("O disco está quase cheio: " + j.gb(j.dados.livre), "The disk is almost full: " + j.gb(j.dados.livre)) : j.t(j.gb(j.dados.livre || 0) + " livres", j.gb(j.dados.livre || 0) + " free"); onClicado: j.tela = "espaco" }
                Caminho { icone: "wrench"; alerta: !!j.dados.pela_metade; nome: j.t("Consertar o sistema", "Repair the system"); explica: j.dados.pela_metade ? j.t("Uma instalação parou no meio", "An install stopped halfway") : j.t("Pacotes quebrados e menu de ligar", "Broken packages and start menu"); onClicado: j.tela = "consertar" }
                Caminho { icone: "terminal"; nome: j.t("Terminal", "Terminal"); explica: j.t("Para quem sabe o que vai digitar", "If you know what to type"); onClicado: Ajudante.pedir("/rec/terminal", {}, function () {}) }
                Caminho { icone: "refresh-cw"; nome: j.t("Reinstalar só o sistema", "Reinstall only the system"); explica: j.t("Mantém arquivos, contas e aplicativos", "Keeps files, accounts and apps"); onClicado: j.verReinstalar() }
            }

            // As cópias.
            Texto { visible: j.tela === "copias" && !(j.dados.copias || []).length; text: j.t("O sistema guarda uma cópia antes de cada atualização. Ainda não houve nenhuma.", "The system keeps a copy before each update. There has not been one yet."); color: Cores.apagado }
            Lista {
                id: copias
                property string escolha: ""
                visible: j.tela === "copias" && (j.dados.copias || []).length > 0
                onVisibleChanged: escolha = visible ? j.dados.copias[0].id : ""
                Repeater { model: j.dados.copias || []; Linha { required property var modelData; um: true; icone: "history"; titulo: j.quando(modelData.id); detalhe: j.en ? ({ atualizar: "Before an update", voltar: "Before going back", reinstalar: "Before reinstalling the system" })[modelData.tipo] || modelData.comentario : modelData.comentario; marcado: copias.escolha === modelData.id; onClicado: copias.escolha = modelData.id } }
            }

            // Os kernels.
            Lista {
                id: kernels
                property string escolha: ""
                visible: j.tela === "kernels"
                onVisibleChanged: escolha = visible ? j.dados.escolhido || j.dados.kernels[0] || "" : ""
                Repeater { model: j.dados.kernels || []; Linha { required property var modelData; required property int index; um: true; icone: "cpu"; titulo: modelData.split("+")[0]; detalhe: (index === 0 ? j.t("O mais novo", "The newest") : j.t("Anterior", "Previous")) + ((j.dados.bons || []).indexOf(modelData) >= 0 ? j.t(", já ligou este computador", ", has started this computer") : j.t(", ainda não ligou bem", ", has not started well yet")); marcado: kernels.escolha === modelData; onClicado: kernels.escolha = modelData } }
            }
            Item { visible: j.tela === "kernels"; width: 1; height: 1 }
            Pilula { visible: j.tela === "kernels"; text: j.t("Baixar de novo o mais novo (precisa de internet)", "Download the newest again (needs internet)"); onClicked: j.fazer("/rec/kernel-novo", {}) }

            // O espaço.
            Texto { visible: j.tela === "espaco" && !espaco.itens_.length; text: j.t("Não há nada sobrando para tirar daqui.", "There is nothing left over to remove here."); color: Cores.apagado }
            Lista {
                id: espaco
                property var marcados: []
                readonly property var itens_: (j.dados.limpar || []).filter(function (i) { return i.ocupa > 0 || i.quantas > 0 })
                visible: j.tela === "espaco" && itens_.length > 0
                onVisibleChanged: marcados = visible ? ["pacotes", "registros", "miniaturas"].filter(function (i) { return j.dados.limpar.some(function (l) { return l.id === i && l.ocupa > 0 }) }) : []
                Repeater {
                    model: espaco.itens_
                    Linha {
                        required property var modelData
                        icone: ({ pacotes: "package", registros: "file-text", copias: "history", kernels: "cpu", lixeira: "trash-2", miniaturas: "image" })[modelData.id]
                        titulo: ({ pacotes: j.t("Pacotes já instalados", "Packages already installed"), registros: j.t("Registros antigos do sistema", "Old system logs"), copias: j.t("Cópias antigas do sistema", "Old copies of the system"), kernels: j.t("Kernels antigos", "Old kernels"), lixeira: j.t("Lixeira", "Trash"), miniaturas: j.t("Miniaturas de fotos", "Photo thumbnails") })[modelData.id]
                        detalhe: ({ copias: j.t("Fica só a mais nova. Saem " + modelData.quantas, "Only the newest stays. " + modelData.quantas + " will go"), lixeira: j.t("Apaga de vez, " + j.gb(modelData.ocupa), "Deleted for good, " + j.gb(modelData.ocupa)) })[modelData.id] || j.gb(modelData.ocupa)
                        marcado: espaco.marcados.indexOf(modelData.id) >= 0
                        onClicado: { var m = espaco.marcados.slice(), i = m.indexOf(modelData.id); if (i < 0) m.push(modelData.id); else m.splice(i, 1); espaco.marcados = m }
                    }
                }
            }

            // Reinstalar.
            Cartao {
                visible: j.tela === "reinstalar" && !j.volta.motivo
                width: parent.width
                height: ficam.height + 12
                Column {
                    id: ficam
                    y: 6
                    width: parent.width
                    Fica { icone: "check"; nome: j.t("Seus arquivos ficam onde estão", "Your files stay where they are"); explica: j.t("A pasta pessoal nem é aberta", "Your home folder is not even opened") }
                    Fica { icone: "check"; nome: j.t("Contas, senhas, Wi-Fi e idioma continuam", "Accounts, passwords, Wi-Fi and language stay"); explica: j.volta.loja ? j.t("E os " + j.volta.loja + " aplicativos do Flathub", "And the " + j.volta.loja + " Flathub apps") : j.t("Tudo como antes", "All as before") }
                    Fica { visible: (j.volta.voltam || []).length > 0; icone: "download"; nome: j.t((j.volta.voltam || []).length + " voltam com internet", (j.volta.voltam || []).length + " come back with internet"); explica: (j.volta.voltam || []).join(", ") }
                    Fica { icone: "triangle-alert"; nome: j.t("Mudanças feitas à mão no sistema saem", "Changes made by hand to the system are dropped"); explica: j.t("Elas ficam na cópia, junto com o sistema de antes", "They stay in the copy, with the previous system") }
                }
            }

            // Fazendo, e o fim.
            Rectangle {
                visible: j.tela === "fazendo"
                width: parent.width; height: 6; radius: 3; color: Cores.alto; clip: true
                Rectangle { visible: j.tarefa.feito > 0; width: parent.width * (j.tarefa.feito || 0) / 100; height: 6; radius: 3; color: Cores.claro }
                Rectangle { visible: !(j.tarefa.feito > 0); width: parent.width / 4; height: 6; radius: 3; color: Cores.claro; SequentialAnimation on x { running: j.tela === "fazendo"; loops: Animation.Infinite; NumberAnimation { from: -180; to: 720; duration: 1600; easing.type: Easing.InOutQuad } } }
            }
            Cartao {
                visible: j.tela === "fim" && !!j.tarefa.erro
                width: parent.width
                height: 220
                Flickable { anchors.fill: parent; anchors.margins: 20; contentHeight: erro.height; clip: true; Text { id: erro; width: parent.width; text: j.tarefa.erro || ""; textFormat: Text.PlainText; wrapMode: Text.WrapAnywhere; color: Cores.apagado; font.family: "monospace"; font.pixelSize: 12 } }
            }
        }
    }

    Row {
        id: rodape
        anchors { bottom: parent.bottom; bottomMargin: 28; right: corpo.right }
        spacing: 12
        Pilula { visible: ["copias", "kernels", "espaco", "consertar", "reinstalar"].indexOf(j.tela) >= 0; text: j.t("Voltar", "Back"); onClicked: j.tela = "inicio" }
        Pilula { visible: j.tela === "fim" && !!j.tarefa.erro && j.tarefa.oque === "consertar"; text: j.t("Reinstalar só o sistema", "Reinstall only the system"); onClicked: j.verReinstalar() }
        Pilula { visible: j.tela === "fim"; text: j.t("Fazer outra coisa", "Do something else"); onClicked: j.olhar("inicio") }
        Pilula { visible: j.tela === "senha" || j.tela === "nenhum"; text: j.t("Desligar", "Turn off"); onClicked: Ajudante.pedir("/rec/reiniciar", { desligar: true }, function () {}) }
        Pilula { visible: j.tela === "senha" || j.tela === "nenhum" || (j.tela === "fim" && !j.tarefa.erro); principal: j.tela === "fim"; text: j.t("Reiniciar", "Restart"); onClicked: Ajudante.pedir("/rec/reiniciar", {}, function () {}) }
        Pilula { visible: j.tela === "copias"; principal: true; enabled: !!copias.escolha; text: j.t("Voltar a esta cópia", "Go back to this copy"); onClicked: j.fazer("/rec/voltar", { copia: copias.escolha }) }
        Pilula { visible: j.tela === "kernels"; principal: true; enabled: !!kernels.escolha; text: j.t("Usar este kernel", "Use this kernel"); onClicked: j.fazer("/rec/kernel", { versao: kernels.escolha === j.dados.kernels[0] ? "" : kernels.escolha }) }
        Pilula { visible: j.tela === "espaco"; principal: true; enabled: espaco.marcados.length > 0; text: j.t("Liberar", "Free up"); onClicked: j.fazer("/rec/limpar", { itens: espaco.marcados }) }
        Pilula { visible: j.tela === "reinstalar" && j.volta.pode; principal: true; text: j.t("Reinstalar", "Reinstall"); onClicked: j.fazer("/rec/reinstalar", {}) }
        Pilula { visible: j.tela === "inicio"; text: j.t("Reiniciar", "Restart"); onClicked: Ajudante.pedir("/rec/reiniciar", {}, function () {}) }
        Pilula { visible: j.tela === "consertar" && !j.dados.outro_modo; principal: true; text: j.t("Consertar", "Repair"); onClicked: j.fazer("/rec/consertar", {}) }
    }
    onTelaChanged: if (tela === "fim" && !tarefa.erro) Ajudante.pedir("/rec/olhar", null, function (r) { if (r) dados = r })
}
