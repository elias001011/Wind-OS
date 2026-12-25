import io.calamares.core 1.0
import QtQuick
import "."

Pagina {
    id: p
    titulo: t("Sua conta", "Your account")
    detalhe: t("Fica só neste computador. A senha serve para entrar e para confirmar mudanças no sistema.", "It stays on this computer only. The password signs you in and confirms system changes.")
    // Para o Calamares, senha vazia é só uma "senha fraca". Aqui ela não passa.
    readonly property bool semSenha: !config.userPassword
    function trancar() { Global.insert("windos_trava", semSenha ? "senha" : "") }
    onAberta: trancar()
    onSemSenhaChanged: trancar()
    property bool contaPropria: false
    // "Elias Nunes" vira "elias": sem acento, só o primeiro nome, até a pessoa escrever outro.
    function nome(n) {
        config.setFullName(n)
        if (!contaPropria) config.setLoginName(n.trim().split(/\s+/)[0].normalize("NFD").replace(/[^a-zA-Z0-9_-]/g, "").toLowerCase().replace(/^[^a-z_]+/, "").slice(0, 31))
    }
    component Rotulo: Texto { color: Cores.apagado; forte: true; font.pixelSize: 13; leftPadding: 4 }
    component Erro: Texto { visible: text; color: Cores.aviso; font.pixelSize: 13; leftPadding: 4; wrapMode: Text.WordWrap }
    Column {
        width: parent.width
        spacing: 8
        Rotulo { text: p.t("Seu nome", "Your name") }
        Campo { width: parent.width; focus: true; text: config.fullName; onTextEdited: p.nome(text); placeholderText: p.t("Como você quer ser chamado", "What should we call you") }
        Item { width: 1; height: 4 }
        Row {
            width: parent.width
            spacing: 14
            Column { width: (parent.width - 14) / 2; spacing: 8; Rotulo { text: p.t("Nome da conta", "Account name") } Campo { width: parent.width; text: config.loginName; onTextEdited: { p.contaPropria = text !== ""; config.setLoginName(text) } } Erro { width: parent.width; text: config.loginNameStatus } }
            Column { width: (parent.width - 14) / 2; spacing: 8; Rotulo { text: p.t("Nome do computador", "Computer name") } Campo { width: parent.width; text: config.hostname; onTextEdited: config.setHostName(text) } Erro { width: parent.width; text: config.hostnameStatus } }
        }
        Item { width: 1; height: 4 }
        Row {
            width: parent.width
            spacing: 14
            Column { width: (parent.width - 14) / 2; spacing: 8; Rotulo { text: p.t("Senha", "Password") } Campo { senha: true; width: parent.width; text: config.userPassword; onTextEdited: config.setUserPassword(text) } }
            Column { width: (parent.width - 14) / 2; spacing: 8; Rotulo { text: p.t("Repita a senha", "Repeat the password") } Campo { senha: true; width: parent.width; text: config.userPasswordSecondary; onTextEdited: config.setUserPasswordSecondary(text) } }
        }
        Erro { width: parent.width; text: (config.userPassword || config.userPasswordSecondary) && config.userPasswordValidity !== 0 ? config.userPasswordMessage : "" }
        Item { width: 1; height: 6 }
        Cartao { width: parent.width; height: 62; Linha { height: 62; icone: "user"; titulo: p.t("Entrar direto, sem pedir a senha ao ligar", "Sign in automatically when the computer starts"); marcado: config.doAutoLogin; onClicado: config.setAutoLogin(!config.doAutoLogin) } }
    }
}
