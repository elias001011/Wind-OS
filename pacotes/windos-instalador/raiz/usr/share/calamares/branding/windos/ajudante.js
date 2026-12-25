// Conversa com o windos-instalador-ajudante, que só atende este computador e só quem tem a chave.
.import "file:///run/windos-instalador/porta.js" as Porta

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
