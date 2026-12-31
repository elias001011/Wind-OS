// Conversa com o windos-instalador-ajudante, que só atende este computador e só quem tem a chave.
.import "file:///run/windos-instalador/porta.js" as Porta

// O que a pessoa já respondeu, para o instalador fechar, abrir de novo em outra tela e continuar de onde estava.
var respostas = ["windos_swap_manual", "windos_idioma", "windos_teclado", "windos_teclado_qual", "windos_fuso", "windos_fora", "windos_mais", "windos_quantos", "windos_rede", "windos_atualizar", "windos_nvidia", "windos_ambiente", "windos_online"]

function reabrir(global, tela) {
    var e = { tela: tela }
    respostas.forEach(function (k) { e[k] = global.value(k) })
    pedir("/reabrir", e, function () {})
}

function pedir(caminho, dados, pronto) {
    var x = new XMLHttpRequest()
    x.onreadystatechange = function () {
        if (x.readyState !== XMLHttpRequest.DONE)
            return
        var r = null
        try { r = JSON.parse(x.responseText) } catch (e) {}
        pronto(x.status === 200 ? r : null)
    }
    x.open(dados ? "POST" : "GET", "http://127.0.0.1:" + Porta.porta + caminho)
    x.setRequestHeader("X-Chave", Porta.chave)
    x.send(dados ? JSON.stringify(dados) : undefined)
}
