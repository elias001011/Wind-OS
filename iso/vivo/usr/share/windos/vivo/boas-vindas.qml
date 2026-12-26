import QtQuick
import QtQuick.Window
import "file:///usr/share/calamares/branding/windos"

// A primeira janela do pendrive: testar ou instalar. O código de saída diz ao "boas-vindas" o que a pessoa escolheu.
Window {
    id: j
    readonly property bool en: !Qt.locale().name.startsWith("pt")
    function t(pt, ingles) { return en ? ingles : pt }
    width: 660
    height: 412
    minimumWidth: width; maximumWidth: width
    minimumHeight: height; maximumHeight: height
    visible: false
    // O nome da janela para a barra achar o ícone; tem de vir antes de ela aparecer.
    Component.onCompleted: { Qt.application.domain = "boasvindas.windos"; visible = true }
    color: Cores.fundo
    title: "Wind OS"

    component Escolha: Cartao {
        id: c
        property string icone
        property string nome
        property string explica
        signal clicado
        width: 298
        height: 176
        escolhido: activeFocus
        activeFocusOnTab: true
        Keys.onSpacePressed: clicado()
        Keys.onReturnPressed: clicado()
        Keys.onEnterPressed: clicado()
        Rectangle { x: 20; y: 20; width: 48; height: 48; radius: 24; color: Cores.alto; Icone { anchors.centerIn: parent; width: 22; nome: c.icone; cor: Cores.texto } }
        Texto { x: 20; y: 86; text: c.nome; forte: true; font.pixelSize: 16 }
        Texto { x: 20; y: 112; width: parent.width - 40; text: c.explica; wrapMode: Text.WordWrap; elide: Text.ElideNone; color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Normal; lineHeight: 1.3 }
        MouseArea { anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onEntered: c.forceActiveFocus(); onClicked: c.clicado() }
    }
    Texto { x: 28; y: 30; text: j.t("Bem-vindo ao Wind OS", "Welcome to Wind OS"); forte: true; font.pixelSize: 23 }
    Texto { x: 28; y: 68; width: 604; text: j.t("Você está usando o sistema direto do pendrive. Nada foi gravado no computador.", "You are running the system from the drive. Nothing was written to the computer."); color: Cores.apagado; font.pixelSize: 13; font.weight: Font.Normal }
    Row {
        x: 28
        y: 124
        spacing: 8
        focus: true
        Escolha { id: testar; icone: "play"; nome: j.t("Testar", "Try it"); explica: j.t("Use à vontade. O atalho de instalar fica na barra.", "Look around. The install shortcut stays on the dock."); onClicado: Qt.exit(0); KeyNavigation.right: instalar; KeyNavigation.tab: instalar }
        Escolha { id: instalar; icone: "download"; nome: j.t("Instalar", "Install"); explica: j.t("Você escolhe tudo antes, e o disco só muda depois do seu sim no final.", "You choose everything first, and the disk only changes after your yes at the end."); onClicado: Qt.exit(10); KeyNavigation.left: testar; KeyNavigation.tab: consertar; focus: true; Component.onCompleted: forceActiveFocus() }
    }
    Cartao {
        x: 28; y: 316; width: 604; height: 62
        Linha { id: consertar; height: 62; marcavel: false; icone: "life-buoy"; titulo: j.t("Consertar um Wind OS já instalado", "Repair an installed Wind OS"); onClicado: Qt.exit(11); Keys.onReturnPressed: Qt.exit(11) }
        Icone { nome: "chevron-down"; rotation: -90; width: 16; cor: Cores.apagado; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } }
    }
}
