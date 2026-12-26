// O Plasma põe na barra o atalho da loja dele, que não vem no Wind OS e ficaria como um ícone vazio. Fica a que existe.
// Roda uma vez por conta, logo depois de o Plasma montar a barra.
var loja = applicationExists("org.kde.discover") ? "org.kde.discover" : applicationExists("org.gnome.Software") ? "org.gnome.Software" : ""
panels().forEach(function (barra) {
    barra.widgets("org.kde.plasma.icontasks").forEach(function (tarefas) {
        tarefas.currentConfigGroup = ["General"]
        tarefas.writeConfig("launchers", ["applications:systemsettings.desktop"].concat(loja ? ["applications:" + loja + ".desktop"] : [], ["preferred://filemanager", "preferred://browser"]))
    })
})
